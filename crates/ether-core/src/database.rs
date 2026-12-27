use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use regex::{NoExpand, Regex};
use rusqlite::{Connection, OpenFlags, functions::FunctionFlags, params_from_iter, types::Value as SqlValue};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

use crate::converter::normalize_text;
use crate::glossary::GlossaryService;
use crate::paths::{exe_dir, has_whole_word_ci, read_text_strip_bom, resolve_project_root};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameRecord {
    pub game_id: String,
    pub full_name: String,
    pub vi_data_path: String,
    pub en_data_path: String,
    pub merged_data_path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameDataRecord {
    pub game_id: String,
    pub item_id: String,
    pub name_en: String,
    pub name_vi: String,
    pub description_en: String,
    pub description_vi: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaginatedSearchResult {
    pub total_count: i32,
    pub items: Vec<GameDataRecord>,
}

pub struct DatabaseService {
    project_root: PathBuf,
    db_path: PathBuf,
    lock: Mutex<()>,
    read_conn: Mutex<Option<Connection>>,
}

impl DatabaseService {
    pub fn new(project_root: &Path) -> Self {
        let resolved_root = resolve_project_root(Some(project_root));
        let db_path = resolve_db_path(&resolved_root);
        Self {
            project_root: resolved_root,
            db_path,
            lock: Mutex::new(()),
            read_conn: Mutex::new(None),
        }
    }

    /// Explicit DB path constructor (primarily for isolated tests).
    pub fn with_db_path(project_root: &Path, db_path: PathBuf) -> Self {
        Self {
            project_root: project_root.to_path_buf(),
            db_path,
            lock: Mutex::new(()),
            read_conn: Mutex::new(None),
        }
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn is_database_available(&self) -> bool {
        self.db_path.is_file()
    }

    pub fn close_read_connection(&self) {
        if let Ok(mut guard) = self.read_conn.lock() {
            if let Some(conn) = guard.take() {
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            }
        }
    }

    fn open_connection(&self, read_only: bool) -> rusqlite::Result<Connection> {
        if !read_only {
            if let Some(parent) = self.db_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let flags = if read_only {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE
        };
        let conn = Connection::open_with_flags(&self.db_path, flags)?;
        apply_pragmas(&conn);
        register_udfs(&conn)?;
        Ok(conn)
    }

    fn with_read_conn<T, F>(&self, f: F) -> rusqlite::Result<T>
    where
        F: FnOnce(&Connection) -> rusqlite::Result<T>,
    {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut conn_slot = self.read_conn.lock().unwrap_or_else(|e| e.into_inner());
        if conn_slot.is_none() {
            *conn_slot = Some(self.open_connection(true)?);
        }
        let conn = conn_slot.as_ref().expect("connection initialized");
        f(conn)
    }

    fn checkpoint_and_close(&self, conn: Connection) {
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        drop(conn);
        // Reset cached RO connection so WAL changes are immediately visible
        if let Ok(mut slot) = self.read_conn.lock() {
            *slot = None;
        }
    }

    pub fn create_tables(&self) -> rusqlite::Result<()> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.open_connection(false)?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS games (
                game_id TEXT PRIMARY KEY,
                full_name TEXT NOT NULL UNIQUE,
                vi_data_path TEXT,
                en_data_path TEXT,
                merged_data_path TEXT
            );
            CREATE TABLE IF NOT EXISTS game_data (
                game_id TEXT NOT NULL,
                item_id TEXT NOT NULL,
                name_en TEXT,
                name_vi TEXT,
                description_en TEXT,
                description_vi TEXT,
                PRIMARY KEY (game_id, item_id)
            );
            CREATE INDEX IF NOT EXISTS idx_game_data_name_en ON game_data(game_id, name_en);
            CREATE INDEX IF NOT EXISTS idx_game_data_desc_en ON game_data(game_id, description_en);
            CREATE INDEX IF NOT EXISTS idx_game_data_name_vi ON game_data(game_id, name_vi);
            CREATE INDEX IF NOT EXISTS idx_game_data_desc_vi ON game_data(game_id, description_vi);
            ",
        )?;
        self.checkpoint_and_close(conn);
        Ok(())
    }

    pub fn has_game_data(&self, game_id: &str) -> bool {
        if !self.is_database_available() {
            return false;
        }
        let g = game_id.trim().to_lowercase();
        self.with_read_conn(|conn| {
            let mut stmt = conn.prepare("SELECT 1 FROM game_data WHERE game_id = ? LIMIT 1")?;
            let mut rows = stmt.query([g])?;
            Ok(rows.next()?.is_some())
        })
        .unwrap_or(false)
    }

    /// Returns row counts per `game_id` in `game_data` (used to estimate each game's share of `bot_data.db`).
    pub fn game_row_counts(&self) -> HashMap<String, u64> {
        let mut counts = HashMap::new();
        if !self.is_database_available() {
            return counts;
        }
        let _ = self.with_read_conn(|conn| {
            let mut stmt = conn.prepare("SELECT game_id, COUNT(*) FROM game_data GROUP BY game_id")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                let gid: String = row.get(0)?;
                let cnt: i64 = row.get(1)?;
                if cnt > 0 {
                    counts.insert(gid.trim().to_lowercase(), cnt as u64);
                }
            }
            Ok(())
        });
        counts
    }

    pub fn get_exact_match_game_data(
        &self,
        game_id: Option<&str>,
        term: &str,
        allow_fallback: bool,
    ) -> Option<GameDataRecord> {
        if !self.is_database_available() || term.trim().is_empty() {
            return None;
        }
        let sub_ids = game_id.map(get_sub_game_ids).unwrap_or_default();
        let candidates = get_term_search_variants(term);
        if candidates.is_empty() {
            return None;
        }

        let found = self
            .with_read_conn(|conn| query_exact_match_batch(conn, &sub_ids, &candidates, Some(1)))
            .ok()
            .and_then(|mut v| v.pop());

        if found.is_some() {
            return found;
        }

        if allow_fallback && !sub_ids.is_empty() {
            return self.get_exact_match_game_data(None, term, false);
        }
        None
    }

    pub fn get_translation_by_source_text(
        &self,
        game_id: Option<&str>,
        source_text: &str,
        direction: &str,
    ) -> Option<String> {
        let rec = self.get_exact_match_game_data(game_id, source_text, true)?;
        if direction == "en_to_vi" {
            if !rec.name_vi.is_empty() {
                Some(rec.name_vi)
            } else if !rec.description_vi.is_empty() {
                Some(rec.description_vi)
            } else {
                None
            }
        } else if !rec.name_en.is_empty() {
            Some(rec.name_en)
        } else if !rec.description_en.is_empty() {
            Some(rec.description_en)
        } else {
            None
        }
    }

    pub fn get_distinct_translations(
        &self,
        game_id: Option<&str>,
        term: &str,
        limit: usize,
    ) -> Vec<String> {
        if !self.is_database_available() || term.trim().is_empty() {
            return Vec::new();
        }
        let sub_ids = game_id.map(get_sub_game_ids).unwrap_or_default();
        let mut lowered = Vec::new();
        let mut seen = HashSet::new();
        for v in get_term_search_variants(term) {
            let l = v.trim().to_lowercase();
            if !l.is_empty() && seen.insert(l.clone()) {
                lowered.push(l);
            }
        }
        if lowered.is_empty() {
            return Vec::new();
        }

        self.with_read_conn(|conn| {
            let mut params: Vec<SqlValue> = Vec::new();
            let mut sql = String::from("SELECT DISTINCT name_vi FROM game_data WHERE ");
            if !sub_ids.is_empty() {
                sql.push_str("game_id IN (");
                push_placeholders(&mut sql, sub_ids.len());
                sql.push_str(") AND ");
                for id in &sub_ids {
                    params.push(SqlValue::Text(id.clone()));
                }
            }
            sql.push_str("LOWER(name_en) IN (");
            push_placeholders(&mut sql, lowered.len());
            sql.push_str(") AND name_vi != '' AND name_vi IS NOT NULL LIMIT ?");
            for c in &lowered {
                params.push(SqlValue::Text(c.clone()));
            }
            params.push(SqlValue::Integer(limit as i64));

            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query(params_from_iter(params))?;
            let mut out = Vec::new();
            let mut seen_res = HashSet::new();
            while let Some(r) = rows.next()? {
                let val: String = r.get(0)?;
                let trimmed = val.trim().to_string();
                if !trimmed.is_empty() && seen_res.insert(trimmed.to_lowercase()) {
                    out.push(trimmed);
                }
            }
            Ok(out)
        })
        .unwrap_or_default()
    }

    pub fn batch_get_exact_matches(
        &self,
        game_id: Option<&str>,
        terms: &[String],
    ) -> HashMap<String, GameDataRecord> {
        let mut result: HashMap<String, GameDataRecord> = HashMap::new();
        if !self.is_database_available() || terms.is_empty() {
            return result;
        }
        let sub_ids = game_id.map(get_sub_game_ids).unwrap_or_default();

        // variant_lower -> Vec<original_term>
        let mut cand_to_orig: HashMap<String, Vec<String>> = HashMap::new();
        let mut unique_cands: Vec<String> = Vec::new();
        let mut seen_cands: HashSet<String> = HashSet::new();

        for orig in terms {
            if orig.trim().is_empty() {
                continue;
            }
            for var in get_term_search_variants(orig) {
                let key_l = var.to_lowercase();
                cand_to_orig.entry(key_l.clone()).or_default().push(orig.clone());
                if seen_cands.insert(key_l) {
                    unique_cands.push(var);
                }
            }
        }
        if unique_cands.is_empty() {
            return result;
        }

        let mut matched_lower: HashSet<String> = HashSet::new();
        let _ = self.with_read_conn(|conn| {
            for chunk in unique_cands.chunks(100) {
                let rows = query_exact_match_batch(conn, &sub_ids, chunk, None)?;
                for rec in rows {
                    for field in [&rec.name_en, &rec.name_vi, &rec.description_en, &rec.description_vi] {
                        if field.is_empty() {
                            continue;
                        }
                        if let Some(origs) = cand_to_orig.get(&field.to_lowercase()) {
                            for orig in origs {
                                let ol = orig.to_lowercase();
                                if matched_lower.insert(ol) {
                                    result.insert(orig.clone(), rec.clone());
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        });

        result
    }

    pub fn get_bulk_translations(
        &self,
        game_id: Option<&str>,
        terms: &[String],
        direction: &str,
    ) -> HashMap<String, String> {
        let matches = self.batch_get_exact_matches(game_id, terms);
        let mut out: HashMap<String, String> = HashMap::new();
        let mut seen_lower: HashSet<String> = HashSet::new();

        for (key, rec) in matches {
            let val = if direction == "en_to_vi" {
                let matched_desc = !rec.description_en.is_empty()
                    && (rec.description_en.eq_ignore_ascii_case(&key)
                        || (!rec.name_en.is_empty() && !rec.name_en.eq_ignore_ascii_case(&key)));
                let raw = if matched_desc && !rec.description_vi.is_empty() {
                    &rec.description_vi
                } else if !rec.name_vi.is_empty() {
                    &rec.name_vi
                } else {
                    &rec.description_vi
                };
                if raw.is_empty() {
                    String::new()
                } else {
                    let mut vi = reattach_extra_effect_suffixes(&key, raw);
                    let (tokens, _) = extract_numeric_color_tokens(&key);
                    if !tokens.is_empty() {
                        vi = restore_color_placeholders(&vi, &tokens);
                    }
                    if let Some(tag) = leading_non_numeric_color_tag(&key) {
                        if !vi
                            .trim_start()
                            .to_lowercase()
                            .starts_with(&tag.to_lowercase())
                        {
                            vi = format!("{} {}", tag, vi.trim_start());
                        }
                    }
                    reattach_trailing_ref_tags(&key, &vi)
                }
            } else {
                let matched_desc = !rec.description_vi.is_empty()
                    && (rec.description_vi.eq_ignore_ascii_case(&key)
                        || (!rec.name_vi.is_empty() && !rec.name_vi.eq_ignore_ascii_case(&key)));
                if matched_desc && !rec.description_en.is_empty() {
                    rec.description_en.clone()
                } else if !rec.name_en.is_empty() {
                    rec.name_en.clone()
                } else {
                    rec.description_en.clone()
                }
            };

            if !val.is_empty() {
                seen_lower.insert(key.to_lowercase());
                out.insert(key, val);
            }
        }

        // Placeholder template fallback (en_to_vi only)
        if direction == "en_to_vi" && self.is_database_available() {
            let norm_game = match game_id.unwrap_or("hsr").trim().to_lowercase().as_str() {
                "gi" => "genshin".to_string(),
                other => other.split('_').next().unwrap_or(other).to_string(),
            };
            let _ = self.with_read_conn(|conn| {
                for term in terms {
                    if seen_lower.contains(&term.to_lowercase()) {
                        continue;
                    }
                    if let Some(mapped) = try_match_placeholder_template(conn, &norm_game, term) {
                        seen_lower.insert(term.to_lowercase());
                        out.insert(term.clone(), mapped);
                    }
                }
                Ok(())
            });
        }

        out
    }

    pub fn get_glossary_by_game(&self, game_id: Option<&str>) -> HashMap<String, String> {
        let mut dict = HashMap::new();
        if !self.is_database_available() {
            return dict;
        }
        let sub_ids = game_id.map(get_sub_game_ids).unwrap_or_default();
        let _ = self.with_read_conn(|conn| {
            let mut sql = String::from("SELECT name_en, name_vi FROM game_data WHERE ");
            let mut params: Vec<SqlValue> = Vec::new();
            if !sub_ids.is_empty() {
                sql.push_str("game_id IN (");
                push_placeholders(&mut sql, sub_ids.len());
                sql.push_str(") AND ");
                for id in &sub_ids {
                    params.push(SqlValue::Text(id.clone()));
                }
            }
            sql.push_str("name_en != '' AND name_vi != '' AND name_en IS NOT NULL AND name_vi IS NOT NULL");

            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query(params_from_iter(params))?;
            let mut seen = HashSet::new();
            while let Some(r) = rows.next()? {
                let en: String = r.get(0)?;
                let vi: String = r.get(1)?;
                let en_t = en.trim();
                let vi_t = vi.trim();
                if !en_t.is_empty() && !vi_t.is_empty() && seen.insert(en_t.to_lowercase()) {
                    dict.insert(en_t.to_string(), vi_t.to_string());
                }
            }
            Ok(())
        });
        dict
    }

    pub fn search_terms(&self, game_id: Option<&str>, query: &str, limit: usize) -> Vec<GameDataRecord> {
        if !self.is_database_available() {
            return Vec::new();
        }
        let sub_ids = game_id.map(get_sub_game_ids).unwrap_or_default();
        let like = format!("%{}%", query.trim().to_lowercase());
        self.with_read_conn(|conn| {
            let mut sql = String::from(
                "SELECT item_id, name_en, name_vi, description_en, description_vi, game_id FROM game_data WHERE ",
            );
            let mut params: Vec<SqlValue> = Vec::new();
            if !sub_ids.is_empty() {
                sql.push_str("game_id IN (");
                push_placeholders(&mut sql, sub_ids.len());
                sql.push_str(") AND ");
                for id in &sub_ids {
                    params.push(SqlValue::Text(id.clone()));
                }
            }
            sql.push_str("(name_en LIKE ? OR name_vi LIKE ?) LIMIT ?");
            params.push(SqlValue::Text(like.clone()));
            params.push(SqlValue::Text(like));
            params.push(SqlValue::Integer(limit as i64));

            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query(params_from_iter(params))?;
            let mut out = Vec::new();
            while let Some(r) = rows.next()? {
                out.push(row_to_record(r)?);
            }
            Ok(out)
        })
        .unwrap_or_default()
    }

    pub fn search_game_data_paginated(
        &self,
        game_id: Option<&str>,
        query: &str,
        search_in: &str,
        case_sensitive: bool,
        page: usize,
        page_size: usize,
    ) -> PaginatedSearchResult {
        if !self.is_database_available() {
            return PaginatedSearchResult::default();
        }
        let page = page.max(1);
        let page_size = page_size.max(1);
        let offset = (page - 1) * page_size;

        let q = preprocess_search_query(query);
        let search_pat = if case_sensitive {
            q.clone()
        } else {
            q.to_lowercase()
        };
        let like_pat = format!("%{search_pat}%");
        let alt_pat = if search_pat.contains("?!") {
            Some(format!("%{}%", search_pat.replace("?!", "!?")))
        } else if search_pat.contains("!?") {
            Some(format!("%{}%", search_pat.replace("!?", "?!")))
        } else {
            None
        };

        let is_all_games = match game_id {
            None => true,
            Some(g) => {
                let t = g.trim();
                t.is_empty()
                    || t.eq_ignore_ascii_case("all")
                    || t.to_lowercase().starts_with("tất cả")
            }
        };
        let sub_ids = if is_all_games {
            Vec::new()
        } else {
            game_id.map(get_sub_game_ids).unwrap_or_default()
        };

        let mut where_parts: Vec<String> = Vec::new();
        let mut where_params: Vec<SqlValue> = Vec::new();

        if !sub_ids.is_empty() {
            let mut s = String::from("game_id IN (");
            push_placeholders(&mut s, sub_ids.len());
            s.push(')');
            where_parts.push(s);
            for id in &sub_ids {
                where_params.push(SqlValue::Text(id.clone()));
            }
        }

        if !q.is_empty() {
            let si = search_in.to_lowercase();
            if si.contains("id") {
                where_parts.push("item_id LIKE ?".to_string());
                where_params.push(SqlValue::Text(like_pat.clone()));
            } else if si.contains("anh") || si == "en" {
                if let Some(ref alt) = alt_pat {
                    where_parts.push("(name_en LIKE ? OR description_en LIKE ? OR name_en LIKE ? OR description_en LIKE ?)".to_string());
                    where_params.push(SqlValue::Text(like_pat.clone()));
                    where_params.push(SqlValue::Text(like_pat.clone()));
                    where_params.push(SqlValue::Text(alt.clone()));
                    where_params.push(SqlValue::Text(alt.clone()));
                } else {
                    where_parts.push("(name_en LIKE ? OR description_en LIKE ?)".to_string());
                    where_params.push(SqlValue::Text(like_pat.clone()));
                    where_params.push(SqlValue::Text(like_pat.clone()));
                }
            } else if si.contains("việt") || si == "vi" {
                if let Some(ref alt) = alt_pat {
                    where_parts.push("(name_vi LIKE ? OR description_vi LIKE ? OR name_vi LIKE ? OR description_vi LIKE ?)".to_string());
                    where_params.push(SqlValue::Text(like_pat.clone()));
                    where_params.push(SqlValue::Text(like_pat.clone()));
                    where_params.push(SqlValue::Text(alt.clone()));
                    where_params.push(SqlValue::Text(alt.clone()));
                } else {
                    where_parts.push("(name_vi LIKE ? OR description_vi LIKE ?)".to_string());
                    where_params.push(SqlValue::Text(like_pat.clone()));
                    where_params.push(SqlValue::Text(like_pat.clone()));
                }
            } else if let Some(ref alt) = alt_pat {
                where_parts.push(
                    "(item_id LIKE ? OR name_en LIKE ? OR name_vi LIKE ? OR description_en LIKE ? OR description_vi LIKE ? OR name_en LIKE ? OR name_vi LIKE ? OR description_en LIKE ? OR description_vi LIKE ?)".to_string(),
                );
                for _ in 0..5 {
                    where_params.push(SqlValue::Text(like_pat.clone()));
                }
                for _ in 0..4 {
                    where_params.push(SqlValue::Text(alt.clone()));
                }
            } else {
                where_parts.push(
                    "(item_id LIKE ? OR name_en LIKE ? OR name_vi LIKE ? OR description_en LIKE ? OR description_vi LIKE ?)".to_string(),
                );
                for _ in 0..5 {
                    where_params.push(SqlValue::Text(like_pat.clone()));
                }
            }
        }

        let where_sql = if where_parts.is_empty() {
            "1=1".to_string()
        } else {
            where_parts.join(" AND ")
        };

        let mut order_sql = String::new();
        let mut order_params: Vec<SqlValue> = Vec::new();
        if !q.is_empty() && !q.contains('%') {
            order_sql = " ORDER BY CASE \
                WHEN LOWER(name_en) = ? OR LOWER(name_vi) = ? THEN 0 \
                WHEN LOWER(name_en) LIKE ? OR LOWER(name_vi) LIKE ? THEN 1 \
                WHEN name_en LIKE ? OR name_vi LIKE ? THEN 2 \
                ELSE 3 END ASC, \
                LENGTH(COALESCE(NULLIF(name_en, ''), description_en, '')) ASC"
                .to_string();
            let prefix_pat = format!("{search_pat}%");
            order_params.push(SqlValue::Text(search_pat.clone()));
            order_params.push(SqlValue::Text(search_pat));
            order_params.push(SqlValue::Text(prefix_pat.clone()));
            order_params.push(SqlValue::Text(prefix_pat));
            order_params.push(SqlValue::Text(like_pat.clone()));
            order_params.push(SqlValue::Text(like_pat));
        } else if q.len() >= 3 {
            order_sql = " ORDER BY LENGTH(COALESCE(NULLIF(name_en, ''), description_en, '')) ASC".to_string();
        }

        self.with_read_conn(|conn| {
            let data_sql = format!(
                "SELECT item_id, name_en, name_vi, description_en, description_vi, game_id \
                 FROM game_data WHERE {where_sql}{order_sql} LIMIT ? OFFSET ?"
            );
            let mut full_params = where_params.clone();
            full_params.extend(order_params);
            full_params.push(SqlValue::Integer(page_size as i64));
            full_params.push(SqlValue::Integer(offset as i64));

            let mut stmt = conn.prepare(&data_sql)?;
            let mut rows = stmt.query(params_from_iter(full_params))?;
            let mut items = Vec::new();
            while let Some(r) = rows.next()? {
                items.push(row_to_record(r)?);
            }

            let total_count = if page == 1 && items.len() < page_size {
                items.len() as i32
            } else {
                let count_sql = format!("SELECT COUNT(*) FROM game_data WHERE {where_sql}");
                let mut cstmt = conn.prepare(&count_sql)?;
                cstmt.query_row(params_from_iter(where_params), |r| r.get::<_, i32>(0))?
            };

            Ok(PaginatedSearchResult { total_count, items })
        })
        .unwrap_or_default()
    }

    pub fn get_installed_games(&self) -> Vec<GameRecord> {
        if !self.is_database_available() {
            return Vec::new();
        }
        let mut games = self
            .with_read_conn(|conn| {
                let mut stmt = conn.prepare(
                    "SELECT g.game_id, g.full_name FROM games g \
                     WHERE EXISTS (SELECT 1 FROM game_data d WHERE d.game_id = g.game_id LIMIT 1)",
                )?;
                let mut rows = stmt.query([])?;
                let mut out = Vec::new();
                while let Some(r) = rows.next()? {
                    out.push(GameRecord {
                        game_id: r.get(0)?,
                        full_name: r.get(1)?,
                        ..Default::default()
                    });
                }

                if out.is_empty() {
                    for (gid, name) in [
                        ("genshin", "Genshin Impact"),
                        ("hsr", "Honkai: Star Rail"),
                        ("zzz", "Zenless Zone Zero"),
                    ] {
                        let mut p =
                            conn.prepare("SELECT 1 FROM game_data WHERE game_id = ? LIMIT 1")?;
                        if p.query([gid])?.next()?.is_some() {
                            out.push(GameRecord {
                                game_id: gid.to_string(),
                                full_name: name.to_string(),
                                ..Default::default()
                            });
                        }
                    }
                }
                Ok(out)
            })
            .unwrap_or_default();

        games.sort_by_key(|g| game_sort_order(&g.game_id));
        games
    }

    pub fn populate_games_table(&self) -> rusqlite::Result<i32> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.open_connection(false)?;
        let gd = self.project_root.join("gamedata");
        conn.execute("DELETE FROM games", [])?;
        let entries = [
            ("genshin", "Genshin Impact", gd.join("genshin.json")),
            ("hsr", "Honkai: Star Rail", gd.join("hsr.json")),
            ("zzz", "Zenless Zone Zero", gd.join("zzz.json")),
        ];
        for (id, name, merged) in entries {
            conn.execute(
                "INSERT INTO games (game_id, full_name, vi_data_path, en_data_path, merged_data_path) VALUES (?1, ?2, '', '', ?3)",
                (id, name, merged.to_string_lossy().as_ref()),
            )?;
        }
        self.checkpoint_and_close(conn);
        Ok(3)
    }

    pub fn delete_game_data(&self, game_id: &str) -> rusqlite::Result<bool> {
        self.delete_game_data_with_progress(game_id, false, |_, _| {})
    }

    /// Deletes all SQLite rows for `game_id` in chunks while reporting progress (`0..=100`),
    /// optionally running `VACUUM` to reclaim disk space in `bot_data.db`.
    pub fn delete_game_data_with_progress<F>(
        &self,
        game_id: &str,
        run_vacuum: bool,
        mut on_progress: F,
    ) -> rusqlite::Result<bool>
    where
        F: FnMut(&str, i32),
    {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let conn = self.open_connection(false)?;

        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM game_data WHERE game_id = ?1",
                [game_id],
                |r| r.get(0),
            )
            .unwrap_or(0);

        on_progress(crate::strings::confirm::DELETE_GAME_PROGRESS_DB, 5);

        const BATCH_SIZE: i64 = 15_000;
        let mut removed: i64 = 0;
        let max_db_pct = if run_vacuum { 70 } else { 90 };

        loop {
            let n = conn.execute(
                "DELETE FROM game_data WHERE rowid IN (SELECT rowid FROM game_data WHERE game_id = ?1 LIMIT ?2)",
                rusqlite::params![game_id, BATCH_SIZE],
            )? as i64;
            if n == 0 {
                break;
            }
            removed += n;
            let pct = if total > 0 {
                5 + ((removed.min(total) * (max_db_pct - 5) as i64) / total) as i32
            } else {
                max_db_pct
            };
            on_progress(
                crate::strings::confirm::DELETE_GAME_PROGRESS_DB,
                pct.clamp(5, max_db_pct),
            );
        }

        conn.execute("DELETE FROM games WHERE game_id = ?1", [game_id])?;

        if run_vacuum {
            on_progress(crate::strings::confirm::DELETE_GAME_PROGRESS_VACUUM, 82);
            let _ = conn.execute_batch("VACUUM;");
        }

        self.checkpoint_and_close(conn);
        on_progress(crate::strings::confirm::DELETE_GAME_PROGRESS_VACUUM, 100);
        Ok(true)
    }

    pub fn populate_game_data_from_json<F>(
        &self,
        target_game_id: Option<&str>,
        mut on_progress: F,
    ) -> rusqlite::Result<usize>
    where
        F: FnMut(&str, i32),
    {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = self.open_connection(false)?;

        let targets: Vec<(String, String)> = {
            let mut sql = String::from("SELECT game_id, merged_data_path FROM games");
            if target_game_id.is_some() {
                sql.push_str(" WHERE game_id = ?");
            }
            let mut stmt = conn.prepare(&sql)?;
            let mut out = Vec::new();
            if let Some(tg) = target_game_id {
                let mut rows = stmt.query([tg])?;
                while let Some(r) = rows.next()? {
                    out.push((r.get(0)?, r.get(1)?));
                }
            } else {
                let mut rows = stmt.query([])?;
                while let Some(r) = rows.next()? {
                    out.push((r.get(0)?, r.get(1)?));
                }
            }
            out
        };

        let mut total_inserted = 0usize;
        for (gid, merged_path) in targets {
            let p = Path::new(&merged_path);
            if !p.is_file() {
                continue;
            }
            on_progress(&format!("Loading {gid}..."), 10);
            let Ok(raw) = read_text_strip_bom(p) else {
                continue;
            };
            let Ok(JsonValue::Object(map)) = serde_json::from_str::<JsonValue>(&raw) else {
                continue;
            };

            let tx = conn.transaction()?;
            tx.execute("DELETE FROM game_data WHERE game_id = ?", [&gid])?;
            {
                let mut ins = tx.prepare(
                    "INSERT OR REPLACE INTO game_data \
                     (game_id, item_id, name_en, name_vi, description_en, description_vi) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )?;
                let total = map.len().max(1);
                for (idx, (item_id, val)) in map.into_iter().enumerate() {
                    let Some(obj) = val.as_object() else {
                        continue;
                    };
                    let get_f = |k: &str| {
                        obj.get(k)
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                    };
                    let name_en = normalize_text(get_f("name_en"), "en", &gid);
                    let name_vi = normalize_text(get_f("name_vi"), "vi", &gid);
                    let desc_en = normalize_text(get_f("description_en"), "en", &gid);
                    let desc_vi = normalize_text(get_f("description_vi"), "vi", &gid);
                    ins.execute((&gid, &item_id, &name_en, &name_vi, &desc_en, &desc_vi))?;
                    total_inserted += 1;
                    if idx % 10_000 == 0 {
                        let pct = 10 + ((idx * 85) / total) as i32;
                        on_progress(&format!("Importing {gid}: {idx}/{total}"), pct);
                    }
                }
            }
            tx.commit()?;
            on_progress(&format!("Imported {gid}"), 98);
        }

        self.checkpoint_and_close(conn);
        Ok(total_inserted)
    }

    pub fn import_single_game<F>(&self, game_id: &str, on_progress: F) -> String
    where
        F: FnMut(&str, i32),
    {
        match (|| -> rusqlite::Result<usize> {
            self.create_tables()?;
            self.populate_games_table()?;
            self.populate_game_data_from_json(Some(game_id), on_progress)
        })() {
            Ok(count) => format!("Imported {count} items for {game_id}."),
            Err(e) => format!("Error: {e}"),
        }
    }

    pub fn normalize_database_in_place(&self) -> rusqlite::Result<usize> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut conn = self.open_connection(false)?;

        let dirty_patterns = [
            "%<unbreak>%",
            "%<color=%",
            "%<size=%",
            "%<i>%",
            "%<b>%",
            "%</i>%",
            "%</b>%",
            "%<u>%",
            "%—%",
            "%\\n%",
            "%\\\"%",
            "%{NICKNAME}%",
            "%{M#%",
            "%{F#%",
            "%{RUBY_B#%",
            "%(Traveler)%",
            "%(Nhà Lữ Hành)%",
        ];

        let mut conds = Vec::new();
        for col in ["name_en", "name_vi", "description_en", "description_vi"] {
            for pat in dirty_patterns {
                conds.push(format!("{col} LIKE '{pat}'"));
            }
            conds.push(format!("{col} LIKE '%' || char(10) || '%'"));
        }
        let sql = format!(
            "SELECT game_id, item_id, name_en, name_vi, description_en, description_vi \
             FROM game_data WHERE {}",
            conds.join(" OR ")
        );

        let rows: Vec<GameDataRecord> = {
            let mut stmt = conn.prepare(&sql)?;
            let mut q = stmt.query([])?;
            let mut list = Vec::new();
            while let Some(r) = q.next()? {
                list.push(GameDataRecord {
                    game_id: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    item_id: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    name_en: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    name_vi: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    description_en: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    description_vi: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                });
            }
            list
        };

        let mut updated = 0usize;
        let tx = conn.transaction()?;
        {
            let mut upd = tx.prepare(
                "UPDATE game_data SET name_en = ?1, name_vi = ?2, description_en = ?3, description_vi = ?4 \
                 WHERE item_id = ?5 AND game_id = ?6",
            )?;
            for row in rows {
                let ne = normalize_text(&row.name_en, "en", &row.game_id);
                let nv = normalize_text(&row.name_vi, "vi", &row.game_id);
                let de = normalize_text(&row.description_en, "en", &row.game_id);
                let dv = normalize_text(&row.description_vi, "vi", &row.game_id);
                if ne != row.name_en
                    || nv != row.name_vi
                    || de != row.description_en
                    || dv != row.description_vi
                {
                    upd.execute((&ne, &nv, &de, &dv, &row.item_id, &row.game_id))?;
                    updated += 1;
                }
            }
        }
        tx.commit()?;
        self.checkpoint_and_close(conn);
        Ok(updated)
    }

    pub fn reload_db_data<F>(&self, on_progress: F) -> String
    where
        F: FnMut(&str, i32),
    {
        match (|| -> rusqlite::Result<(i32, usize)> {
            self.create_tables()?;
            {
                let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
                let conn = self.open_connection(false)?;
                conn.execute_batch("DELETE FROM game_data; DELETE FROM games;")?;
                self.checkpoint_and_close(conn);
            }
            let g = self.populate_games_table()?;
            let d = self.populate_game_data_from_json(None, on_progress)?;
            Ok((g, d))
        })() {
            Ok((g, d)) => format!("Reloaded {g} games, {d} items."),
            Err(e) => format!("Error: {e}"),
        }
    }

    /// Translates `(''...'')` parenthetical stat notes in EN text using Glossary + DB.
    pub fn extract_translated_parenthetical_notes(
        &self,
        game_id: &str,
        source_text: &str,
        glossary: Option<&GlossaryService>,
    ) -> Vec<(String, String)> {
        if !source_text.contains("(''") {
            return Vec::new();
        }
        let cleaned = rx_ref_tags().replace_all(source_text, "");
        let mut results = Vec::new();
        let mut seen = HashSet::new();

        for m in rx_italic_paren().find_iter(&cleaned) {
            let raw_paren = m.as_str();
            let inner = raw_paren.trim_start_matches('(').trim_end_matches(')').trim();
            let quotes = if inner.starts_with("'''") { "'''" } else { "''" };
            let stripped = inner.trim_matches('\'').trim();
            let parts: Vec<String> = stripped
                .split(',')
                .map(|seg| translate_parenthetical_segment(self, game_id, seg.trim(), glossary))
                .collect();
            let translated = format!("({quotes}{}{quotes})", parts.join(", "));
            if seen.insert(translated.clone()) {
                results.push((translated.clone(), translated));
            }
        }
        results
    }
}

impl Drop for DatabaseService {
    fn drop(&mut self) {
        self.close_read_connection();
    }
}

fn resolve_db_path(project_root: &Path) -> PathBuf {
    let ex = exe_dir();
    let candidates = [
        project_root.join("db").join("bot_data.db"),
        project_root.join("bot_data.db"),
        ex.join("db").join("bot_data.db"),
        ex.join("bot_data.db"),
    ];

    let mut best: Option<(u64, PathBuf)> = None;
    for c in candidates {
        if let Ok(meta) = fs::metadata(&c) {
            if meta.is_file() {
                let len = meta.len();
                if best.as_ref().is_none_or(|(best_len, _)| len > *best_len) {
                    best = Some((len, c));
                }
            }
        }
    }
    best.map(|(_, p)| p)
        .unwrap_or_else(|| project_root.join("db").join("bot_data.db"))
}

fn apply_pragmas(conn: &Connection) {
    let _ = conn.execute_batch(
        "
        PRAGMA journal_mode=WAL;
        PRAGMA synchronous=NORMAL;
        PRAGMA mmap_size=300000000;
        PRAGMA cache_size=-64000;
        PRAGMA temp_store=MEMORY;
        ",
    );
}

fn register_udfs(conn: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("has_word", 2, flags, |ctx| {
        let text: Option<String> = ctx.get(0)?;
        let query: Option<String> = ctx.get(1)?;
        let hit = match (text, query) {
            (Some(t), Some(q)) => has_whole_word_ci(&t, &q),
            _ => false,
        };
        Ok(if hit { 1i32 } else { 0i32 })
    })?;

    conn.create_scalar_function("clean_exact", 1, flags, |ctx| {
        let text: Option<String> = ctx.get(0)?;
        Ok(clean_string_for_exact_match(text.as_deref().unwrap_or("")))
    })?;

    Ok(())
}

pub fn clean_string_for_exact_match(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let cleaned: String = s
        .chars()
        .filter_map(|c| match c {
            '\u{00A0}' => Some(' '),
            '\u{200B}'..='\u{200F}' | '\u{FEFF}' => None,
            other => Some(other),
        })
        .collect();
    cleaned.trim().to_lowercase()
}

pub fn get_sub_game_ids(game_id: &str) -> Vec<String> {
    let trimmed = game_id.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let clean = trimmed
        .split('_')
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_lowercase();
    match clean.as_str() {
        "gi" | "genshin" => vec!["genshin".into(), "gi".into()],
        "hsr" | "starrail" => vec!["hsr".into(), "starrail".into()],
        "zzz" | "zenless" => vec!["zzz".into(), "zenless".into()],
        _ => vec![clean],
    }
}

fn game_sort_order(game_id: &str) -> u8 {
    match game_id.trim().to_lowercase().as_str() {
        "genshin" | "gi" => 0,
        "hsr" | "starrail" => 1,
        "zzz" | "zenless" => 2,
        _ => 99,
    }
}

fn push_placeholders(sql: &mut String, count: usize) {
    for i in 0..count {
        if i > 0 {
            sql.push(',');
        }
        sql.push('?');
    }
}

fn row_to_record(r: &rusqlite::Row<'_>) -> rusqlite::Result<GameDataRecord> {
    Ok(GameDataRecord {
        item_id: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
        name_en: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
        name_vi: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
        description_en: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
        description_vi: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
        game_id: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
    })
}

fn query_exact_match_batch(
    conn: &Connection,
    sub_ids: &[String],
    candidates: &[String],
    limit: Option<usize>,
) -> rusqlite::Result<Vec<GameDataRecord>> {
    let mut sql = String::from(
        "SELECT item_id, name_en, name_vi, description_en, description_vi, game_id FROM game_data WHERE ",
    );
    let mut params: Vec<SqlValue> = Vec::new();
    let cols = ["name_en", "name_vi", "description_en", "description_vi"];

    for (idx, col) in cols.iter().enumerate() {
        if idx > 0 {
            sql.push_str(" OR ");
        }
        if !sub_ids.is_empty() {
            sql.push_str("(game_id IN (");
            push_placeholders(&mut sql, sub_ids.len());
            sql.push_str(") AND ");
            sql.push_str(col);
            sql.push_str(" IN (");
            push_placeholders(&mut sql, candidates.len());
            sql.push_str("))");
            for id in sub_ids {
                params.push(SqlValue::Text(id.clone()));
            }
        } else {
            sql.push_str(col);
            sql.push_str(" IN (");
            push_placeholders(&mut sql, candidates.len());
            sql.push(')');
        }
        for c in candidates {
            params.push(SqlValue::Text(c.clone()));
        }
    }

    if let Some(lim) = limit {
        sql.push_str(" LIMIT ?");
        params.push(SqlValue::Integer(lim as i64));
    }

    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params_from_iter(params))?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        out.push(row_to_record(r)?);
    }
    Ok(out)
}

// ---------- Static Regex Helpers ----------

fn rx_color_tag() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{\{Color\|([^}]+)\}\}").unwrap())
}
fn rx_leading_color() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?is)^(\{\{Color\|[^}]+\}\})\s+(.+)$").unwrap())
}
fn rx_ref_tags() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)<ref\b[^>]*>[\s\S]*?</ref>|<ref\b[^>]*/>").unwrap())
}
fn rx_italic_paren() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"\(\s*'{2,3}[^()]+?'{2,3}[^()]*\)").unwrap())
}
fn rx_wikilink_display() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"\[\[(?:[^|\]\r\n]+\|)?([^\]\r\n]+)\]\]").unwrap())
}
fn rx_wikilink_target() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"\[\[([^|\]\r\n]+)(?:\|[^\]\r\n]+)?\]\]").unwrap())
}
fn rx_extra_effect_src() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{\{Extra\s+Effect\|[^|{}]+(\|[^{}]+)?\}\}").unwrap())
}
fn rx_extra_effect_dst() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{\{(Extra\s+Effect\|[^|{}]+)(\|[^{}]+)?\}\}").unwrap())
}
fn rx_extra_effect_strip() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)(\{\{Extra\s+Effect\|[^|{}]+)\|[^{}]+\}\}").unwrap())
}
fn rx_wiki_quotes() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r#"'{2,5}["“”]|["“”]'{2,5}"#).unwrap())
}
fn rx_wiki_marks() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"'{2,}").unwrap())
}
fn rx_lang_prefix() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"^[a-zA-Z]{2,3}:").unwrap())
}
fn rx_br() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)<br\s*/?>").unwrap())
}
fn rx_double_br() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)<br\s*/?>\s*<br\s*/?>").unwrap())
}
fn rx_tt_layout() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| {
        Regex::new(r"(?i)\(\{\{tt\|([^|]+)\|on mobile\}\}/\{\{tt\|([^|]+)\|on controller\}\}/\{\{tt\|([^|]+)\|on keyboard\}\}\)").unwrap()
    })
}
fn rx_tt_simple() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{\{tt\|([^|]+)\|[^}]+\}\}").unwrap())
}
fn rx_layout_mobile() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| {
        Regex::new(r"(?i)\{LAYOUT_MOBILE#([^}]+)\}\{LAYOUT_CONTROLLER#([^}]+)\}\{LAYOUT_KEYBOARD#([^}]+)\}").unwrap()
    })
}
fn rx_color_h() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| {
        Regex::new(r"(?i)\{\{Color\|(?:h|highlight)\|(?:nobold=[01]\|)?([^{}|]+?)(?:\|nobold=[01])?\}\}").unwrap()
    })
}
fn rx_color_unwrap() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{\{Color\|[^|]+\|(?:nobold=[01]\|)?([^{}|]+)\}\}").unwrap())
}
fn rx_numeric_paren() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| {
        Regex::new(r"\s*\(\s*(?:'{2,5})?\s*(?:\d+[%]?(?:\s+[A-Za-z]+)?|\d+)(?:'{2,5})?(?:\s*,\s*(?:'{2,5})?[^()]*(?:'{2,5})?)*\s*\)").unwrap()
    })
}
fn rx_placeholder_like() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{\{Color\|[^}]*\d[^}]*\}\}|\d+(?:[.,]\d+)?%?").unwrap())
}
fn rx_db_placeholder() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| {
        Regex::new(r"(?i)\{\{Color\|(?:h|highlight)\|(?:nobold=[01]\|)?(#\d+(?:\[[^\]]+\])?%?)(?:\|nobold=[01])?\}\}|(#\d+(?:\[[^\]]+\])?%?)").unwrap()
    })
}

pub fn strip_wikilinks_for_search(text: &str) -> String {
    rx_wikilink_display().replace_all(text, "$1").into_owned()
}

pub fn extract_numeric_color_tokens(text: &str) -> (Vec<String>, Vec<String>) {
    if text.is_empty() || !text.to_lowercase().contains("{{color|") {
        return (Vec::new(), Vec::new());
    }
    let mut tokens = Vec::new();
    let mut numeric_matches: Vec<(usize, usize, bool)> = Vec::new();

    for caps in rx_color_tag().captures_iter(text) {
        let full = caps.get(0).unwrap();
        let inner = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let mut has_num = false;
        let mut has_pct = false;
        for part in inner.split('|').skip(1) {
            if part.trim().to_lowercase().starts_with("nobold=") {
                continue;
            }
            if part.chars().any(|c| c.is_ascii_digit()) {
                has_num = true;
                has_pct = part.contains('%');
                break;
            }
        }
        if has_num {
            tokens.push(full.as_str().to_string());
            numeric_matches.push((full.start(), full.end(), has_pct));
        }
    }

    if numeric_matches.is_empty() {
        return (Vec::new(), Vec::new());
    }

    let mut variants = Vec::with_capacity(3);
    for fmt in ["i", "f1", "f2"] {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for (idx, &(start, end, has_pct)) in numeric_matches.iter().enumerate() {
            out.push_str(&text[last..start]);
            let pct = if has_pct { "%" } else { "" };
            out.push_str(&format!(
                "{{{{Color|highlight|nobold=1|#{}[{}]{}}}}}",
                idx + 1,
                fmt,
                pct
            ));
            last = end;
        }
        out.push_str(&text[last..]);
        variants.push(out);
    }

    (tokens, variants)
}

pub fn restore_color_placeholders(text: &str, tokens: &[String]) -> String {
    let mut result = text.to_string();
    for (idx, token) in tokens.iter().enumerate() {
        if token.is_empty() {
            continue;
        }
        let n = idx + 1;
        let pat = format!(
            r"(?i)\{{\{{Color\|(?:h|highlight)\|(?:nobold=[01]\|)?#{n}(?:\[[^\]]+\])?%?(?:\|nobold=[01])?\}}\}}|#{n}(?:\[[^\]]+\])?%?"
        );
        if let Ok(rx) = Regex::new(&pat) {
            result = rx.replace_all(&result, NoExpand(token.as_str())).into_owned();
        }
    }
    result
}

pub fn split_trailing_ref_tags(text: &str) -> (String, String) {
    let matches: Vec<_> = rx_ref_tags().find_iter(text).collect();
    if matches.is_empty() {
        return (text.to_string(), String::new());
    }
    let mut end_pos = text.trim_end().len();
    let mut trailing_start: Option<usize> = None;
    for m in matches.into_iter().rev() {
        if m.end() <= end_pos && text[m.end()..end_pos].trim().is_empty() {
            trailing_start = Some(m.start());
            end_pos = m.start();
        } else {
            break;
        }
    }
    if let Some(ts) = trailing_start {
        (text[..ts].trim_end().to_string(), text[ts..].trim().to_string())
    } else {
        (text.to_string(), String::new())
    }
}

pub fn reattach_trailing_ref_tags(source_text: &str, translated_text: &str) -> String {
    let (_, trailing_refs) = split_trailing_ref_tags(source_text);
    if !trailing_refs.is_empty() && !translated_text.contains(&trailing_refs) {
        format!("{}{}", translated_text.trim_end(), trailing_refs)
    } else {
        translated_text.to_string()
    }
}

fn reattach_extra_effect_suffixes(source_text: &str, translated_text: &str) -> String {
    if !source_text.to_lowercase().contains("{{extra")
        || !translated_text.to_lowercase().contains("{{extra")
    {
        return translated_text.to_string();
    }
    let suffixes: Vec<String> = rx_extra_effect_src()
        .captures_iter(source_text)
        .map(|c| c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default())
        .collect();
    if !suffixes.iter().any(|s| !s.is_empty()) {
        return translated_text.to_string();
    }
    let mut i = 0usize;
    rx_extra_effect_dst()
        .replace_all(translated_text, |caps: &regex::Captures<'_>| {
            let sfx = suffixes.get(i).map(String::as_str).unwrap_or("");
            i += 1;
            if caps.get(2).is_none() && !sfx.is_empty() {
                format!("{{{{{}{sfx}}}}}", &caps[1])
            } else {
                caps[0].to_string()
            }
        })
        .into_owned()
}

fn leading_non_numeric_color_tag(text: &str) -> Option<String> {
    let caps = rx_leading_color().captures(text)?;
    let tag = caps.get(1)?.as_str();
    if tag.chars().any(|c| c.is_ascii_digit()) {
        None
    } else {
        Some(tag.to_string())
    }
}

fn push_variant(variants: &mut Vec<String>, seen: &mut HashSet<String>, s: String) {
    let trimmed = s.trim();
    if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
        variants.push(trimmed.to_string());
    }
}

pub fn get_term_search_variants(raw_term: &str) -> Vec<String> {
    let mut variants: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let t = raw_term.trim();
    if t.is_empty() {
        return variants;
    }
    push_variant(&mut variants, &mut seen, t.to_string());

    // 0a: {{Color|...}} numeric placeholders & leading non-numeric color
    if t.to_lowercase().contains("{{color|") {
        let (_, pvars) = extract_numeric_color_tokens(t);
        for v in pvars {
            push_variant(&mut variants, &mut seen, v);
        }
        if let Some(caps) = rx_leading_color().captures(t) {
            let tag = &caps[1];
            if !tag.chars().any(|c| c.is_ascii_digit()) {
                let rest = caps[2].trim();
                push_variant(&mut variants, &mut seen, rest.to_string());
                let (_, rv) = extract_numeric_color_tokens(rest);
                for v in rv {
                    push_variant(&mut variants, &mut seen, v);
                }
            }
        }
    }

    // 0b: strip <ref> and (''...'') (and generate numeric color placeholders on the stripped text too)
    if t.to_lowercase().contains("<ref") || t.contains("(''") {
        let s1 = rx_ref_tags().replace_all(t, "");
        let s2 = rx_italic_paren().replace_all(&s1, "");
        let s3 = Regex::new(r"\s+([.,;:!?])").unwrap().replace_all(&s2, "$1");
        let s4 = Regex::new(r"\s{2,}").unwrap().replace_all(&s3, " ").into_owned();
        if s4.to_lowercase().contains("{{color|") {
            let (_, pvars) = extract_numeric_color_tokens(&s4);
            for v in pvars {
                push_variant(&mut variants, &mut seen, v);
            }
        }
        push_variant(&mut variants, &mut seen, s4);
    }

    // 1: [[wikilinks]]
    if t.contains("[[") {
        push_variant(
            &mut variants,
            &mut seen,
            rx_wikilink_display().replace_all(t, "$1").into_owned(),
        );
        push_variant(
            &mut variants,
            &mut seen,
            rx_wikilink_target().replace_all(t, "$1").into_owned(),
        );
    }
    if t.starts_with("[[") && t.ends_with("]]") && t.len() > 4 {
        let inner = &t[2..t.len() - 2];
        if let Some((a, b)) = inner.split_once('|') {
            push_variant(&mut variants, &mut seen, a.to_string());
            push_variant(&mut variants, &mut seen, b.to_string());
        } else {
            push_variant(&mut variants, &mut seen, inner.to_string());
        }
    }

    // Snapshot for wiki quote/mark stripping
    let snap1 = variants.clone();
    for item in snap1 {
        let no_wiki_quotes = rx_wiki_quotes().replace_all(&item, "\"").into_owned();
        let no_wiki_marks = rx_wiki_marks().replace_all(&item, "").into_owned();
        let no_quotes_marks = rx_wiki_marks().replace_all(&no_wiki_quotes, "").into_owned();
        push_variant(&mut variants, &mut seen, no_wiki_quotes.clone());
        push_variant(&mut variants, &mut seen, no_wiki_marks);
        push_variant(&mut variants, &mut seen, no_quotes_marks.clone());
        if item.contains("\"\"") {
            push_variant(&mut variants, &mut seen, item.replace("\"\"", "\""));
        }
        if no_wiki_quotes.contains("\"\"") {
            push_variant(
                &mut variants,
                &mut seen,
                no_wiki_quotes.replace("\"\"", "\""),
            );
        }
        if no_quotes_marks.contains("\"\"") {
            push_variant(
                &mut variants,
                &mut seen,
                no_quotes_marks.replace("\"\"", "\""),
            );
        }
        if rx_lang_prefix().is_match(&item) {
            let stripped = rx_lang_prefix().replace(&item, "").trim().to_string();
            push_variant(&mut variants, &mut seen, stripped.clone());
            push_variant(
                &mut variants,
                &mut seen,
                rx_wiki_marks().replace_all(&stripped, "").into_owned(),
            );
        }
    }

    // 2: straight <-> curly quotes
    let snap2 = variants.clone();
    for item in snap2 {
        let straight_double = item.replace(['“', '”', '„', '«', '»'], "\"");
        push_variant(&mut variants, &mut seen, straight_double.clone());
        if straight_double.contains('"') {
            let mut alt = String::with_capacity(straight_double.len() + 8);
            let mut open = true;
            for ch in straight_double.chars() {
                if ch == '"' {
                    alt.push(if open { '“' } else { '”' });
                    open = !open;
                } else {
                    alt.push(ch);
                }
            }
            push_variant(&mut variants, &mut seen, alt);
            push_variant(&mut variants, &mut seen, straight_double.replace('"', "“"));
            push_variant(&mut variants, &mut seen, straight_double.replace('"', "”"));
        }
        let straight_single = item.replace(['’', '‘', 'ʼ'], "'");
        push_variant(&mut variants, &mut seen, straight_single.clone());
        if straight_single.contains('\'') {
            push_variant(&mut variants, &mut seen, straight_single.replace('\'', "’"));
            push_variant(&mut variants, &mut seen, straight_single.replace('\'', "‘"));
        }
        let straight_both = straight_double.replace(['’', '‘', 'ʼ'], "'");
        push_variant(&mut variants, &mut seen, straight_both.clone());
        push_variant(
            &mut variants,
            &mut seen,
            straight_both.replace('"', "“").replace('\'', "’"),
        );
    }

    // 3a: {{Extra Effect|name|suffix}} -> {{Extra Effect|name}}
    let snap3a = variants.clone();
    for item in snap3a {
        if item.to_lowercase().contains("{{extra") {
            push_variant(
                &mut variants,
                &mut seen,
                rx_extra_effect_strip().replace_all(&item, "$1}}").into_owned(),
            );
        }
    }

    // 3b: underscores, <br>, {{tt|}}, {LAYOUT_MOBILE#}, {{Color|}}, entities, interrobang, numeric parens
    let snap3b = variants.clone();
    for item in snap3b {
        if item.contains('_') {
            push_variant(&mut variants, &mut seen, item.replace('_', " "));
        }
        let lower = item.to_lowercase();
        if lower.contains("<br") {
            push_variant(
                &mut variants,
                &mut seen,
                rx_br().replace_all(&item, "<br />").into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_br().replace_all(&item, "<br/>").into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_br().replace_all(&item, "<br>").into_owned(),
            );
            if rx_double_br().is_match(&item) {
                push_variant(
                    &mut variants,
                    &mut seen,
                    rx_double_br().replace_all(&item, "<br /><br />").into_owned(),
                );
                push_variant(
                    &mut variants,
                    &mut seen,
                    rx_double_br().replace_all(&item, "<br /> <br />").into_owned(),
                );
                push_variant(
                    &mut variants,
                    &mut seen,
                    rx_double_br().replace_all(&item, "<br />\n<br />").into_owned(),
                );
                push_variant(
                    &mut variants,
                    &mut seen,
                    rx_double_br().replace_all(&item, "<br />\r\n<br />").into_owned(),
                );
            }
        }
        if lower.contains("{{tt|") {
            push_variant(
                &mut variants,
                &mut seen,
                rx_tt_layout()
                    .replace_all(&item, "{LAYOUT_MOBILE#$1}{LAYOUT_CONTROLLER#$2}{LAYOUT_KEYBOARD#$3}")
                    .into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_tt_layout().replace_all(&item, "$1").into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_tt_layout().replace_all(&item, "$2").into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_tt_layout().replace_all(&item, "$3").into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_tt_simple().replace_all(&item, "$1").into_owned(),
            );
        }
        if item.contains("{LAYOUT_MOBILE#") {
            push_variant(
                &mut variants,
                &mut seen,
                rx_layout_mobile()
                    .replace_all(&item, "({{tt|$1|on mobile}}/{{tt|$2|on controller}}/{{tt|$3|on keyboard}})")
                    .into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_layout_mobile().replace_all(&item, "$1").into_owned(),
            );
        }
        if lower.contains("{{color|") {
            push_variant(
                &mut variants,
                &mut seen,
                rx_color_h().replace_all(&item, "{{Color|highlight|nobold=1|$1}}").into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_color_h().replace_all(&item, "{{Color|h|$1}}").into_owned(),
            );
            push_variant(
                &mut variants,
                &mut seen,
                item.replace("{{Color|k|", "{{Color|keyword|"),
            );
            push_variant(
                &mut variants,
                &mut seen,
                item.replace("{{Color|keyword|", "{{Color|k|"),
            );
            push_variant(
                &mut variants,
                &mut seen,
                rx_color_unwrap().replace_all(&item, "$1").into_owned(),
            );
        }
        if item.contains("&mdash;") {
            push_variant(&mut variants, &mut seen, item.replace("&mdash;", "—"));
        }
        if item.contains('—') {
            push_variant(&mut variants, &mut seen, item.replace('—', "&mdash;"));
        }
        if item.contains("&hellip;") {
            push_variant(&mut variants, &mut seen, item.replace("&hellip;", "..."));
        }
        if item.contains('…') {
            push_variant(&mut variants, &mut seen, item.replace('…', "..."));
        }
        if item.contains("...") {
            push_variant(&mut variants, &mut seen, item.replace("...", "&hellip;"));
            push_variant(&mut variants, &mut seen, item.replace("...", "…"));
        }
        if item.contains("?!") {
            push_variant(&mut variants, &mut seen, item.replace("?!", "!?"));
        }
        if item.contains("!?") {
            push_variant(&mut variants, &mut seen, item.replace("!?", "?!"));
        }
        if item.contains('(') && item.contains(')') {
            let stripped = rx_numeric_paren().replace_all(&item, "");
            let collapsed = Regex::new(r"[ \t]+").unwrap().replace_all(&stripped, " ");
            let dot_fix = Regex::new(r"\s+\.").unwrap().replace_all(&collapsed, ".");
            push_variant(&mut variants, &mut seen, dot_fix.into_owned());
        }
    }

    variants
}

pub fn adapt_translation_style(source_text: &str, trans_text: &str) -> String {
    if source_text.is_empty() || trans_text.is_empty() {
        return trans_text.to_string();
    }
    if rx_wiki_quotes().is_match(source_text) {
        let qm = if source_text.contains("'''\"") || source_text.contains("'''“") {
            "'''"
        } else {
            "''"
        };
        if !trans_text.contains("''") {
            if trans_text.contains('“') || trans_text.contains('”') {
                return trans_text
                    .replace('“', &format!("{qm}\""))
                    .replace('”', &format!("\"{qm}"));
            }
            if trans_text.contains('"') {
                let mut out = String::with_capacity(trans_text.len() + 12);
                let mut open = true;
                for ch in trans_text.chars() {
                    if ch == '"' {
                        if open {
                            out.push_str(qm);
                            out.push('"');
                        } else {
                            out.push('"');
                            out.push_str(qm);
                        }
                        open = !open;
                    } else {
                        out.push(ch);
                    }
                }
                return out;
            }
        }
    } else if source_text.starts_with("'''")
        && source_text.ends_with("'''")
        && !trans_text.starts_with("'''")
    {
        return format!("'''{}'''", trans_text.trim());
    } else if source_text.starts_with("''")
        && source_text.ends_with("''")
        && !trans_text.starts_with("''")
    {
        return format!("''{}''", trans_text.trim());
    }

    trans_text.to_string()
}

fn preprocess_search_query(query: &str) -> String {
    let mut q = strip_wikilinks_for_search(query.trim());
    q = rx_lang_prefix().replace(&q, "").trim().to_string();
    q = rx_wiki_quotes().replace_all(&q, "\"").into_owned();
    q = rx_wiki_marks().replace_all(&q, "").into_owned();
    q = q.replace(['“', '”'], "\"");

    let rx_pct_range = Regex::new(r"\d+(?:\.\d+)?%\s*[-–—~]\s*\d+(?:\.\d+)?%").unwrap();
    if q.contains("{{") || rx_pct_range.is_match(&q) {
        let s1 = Regex::new(r"\{\{[^}]*\}\}").unwrap().replace_all(&q, "%");
        let s2 = rx_pct_range.replace_all(&s1, "%");
        let s3 = Regex::new(r"%+").unwrap().replace_all(&s2, "%");
        let trimmed = s3.trim_matches(|c| c == '%' || c == ' ');
        if trimmed.len() > 3 {
            q = s3.into_owned();
        }
    }
    q
}

fn try_match_placeholder_template(conn: &Connection, game_id: &str, raw_term: &str) -> Option<String> {
    if raw_term.len() < 15 || !raw_term.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let norm = {
        let s1 = Regex::new(r"(?i)\{\{sic\}\}").unwrap().replace_all(raw_term.trim(), "");
        let s2 = rx_extra_effect_strip().replace_all(&s1, "$1}}");
        rx_br().replace_all(&s2, "<br />").into_owned()
    };
    let like_raw = rx_placeholder_like().replace_all(&norm, "%");
    let like_pat = Regex::new(r"%{2,}").unwrap().replace_all(&like_raw, "%").into_owned();
    if like_pat.find('%').unwrap_or(0) < 12 {
        return None;
    }

    let mut stmt = conn
        .prepare(
            "SELECT name_en, name_vi, description_en, description_vi FROM game_data \
             WHERE game_id = ?1 AND ((name_en LIKE ?2 AND name_vi != '') OR (description_en LIKE ?2 AND description_vi != '')) \
             LIMIT 5",
        )
        .ok()?;
    let mut rows = stmt.query((game_id, &like_pat)).ok()?;
    while let Ok(Some(r)) = rows.next() {
        let n_en: String = r.get::<_, Option<String>>(0).ok().flatten().unwrap_or_default();
        let n_vi: String = r.get::<_, Option<String>>(1).ok().flatten().unwrap_or_default();
        let d_en: String = r.get::<_, Option<String>>(2).ok().flatten().unwrap_or_default();
        let d_vi: String = r.get::<_, Option<String>>(3).ok().flatten().unwrap_or_default();

        if let Some(mapped) = try_substitute_placeholders(&norm, &n_en, &n_vi)
            .or_else(|| try_substitute_placeholders(&norm, &d_en, &d_vi))
        {
            return Some(reattach_extra_effect_suffixes(raw_term, &mapped));
        }
    }
    None
}

fn try_substitute_placeholders(norm_en: &str, db_en: &str, db_vi: &str) -> Option<String> {
    if db_en.is_empty() || db_vi.is_empty() || !db_en.contains('#') {
        return None;
    }

    let mut pattern = String::from("(?is)^");
    let mut keys: Vec<(String, bool)> = Vec::new();
    let mut last = 0usize;

    for caps in rx_db_placeholder().captures_iter(db_en) {
        let m = caps.get(0).unwrap();
        pattern.push_str(&regex::escape(&db_en[last..m.start()]));
        if let Some(col_key) = caps.get(1) {
            pattern.push_str(r"(\{\{Color\|[^}]+\}\}|\d+(?:[.,]\d+)?%?)");
            keys.push((col_key.as_str().to_string(), true));
        } else if let Some(bare_key) = caps.get(2) {
            pattern.push_str(r"(\d+(?:[.,]\d+)?%?)");
            keys.push((bare_key.as_str().to_string(), false));
        }
        last = m.end();
    }
    if keys.is_empty() {
        return None;
    }
    pattern.push_str(&regex::escape(&db_en[last..]));
    pattern.push('$');

    let rx = Regex::new(&pattern).ok()?;
    let caps = rx.captures(norm_en)?;

    let mut res = db_vi.to_string();
    for (idx, (key, _is_color)) in keys.iter().enumerate() {
        let val = caps.get(idx + 1).map(|m| m.as_str()).unwrap_or("");
        if val.starts_with("{{") {
            let pat = format!(
                r"(?i)\{{\{{Color\|(?:h|highlight)\|(?:nobold=[01]\|)?{}(?:\|nobold=[01])?\}}\}}|{}",
                regex::escape(key),
                regex::escape(key)
            );
            if let Ok(krx) = Regex::new(&pat) {
                res = krx.replace_all(&res, NoExpand(val)).into_owned();
            }
        } else {
            res = res.replace(key, val);
        }
    }
    Some(res)
}

fn translate_parenthetical_segment(
    db: &DatabaseService,
    game_id: &str,
    seg: &str,
    glossary: Option<&GlossaryService>,
) -> String {
    if Regex::new(r"^\d+(?:[.,]\d+)?%?$").unwrap().is_match(seg) {
        return seg.to_string();
    }
    if let Some(c) =
        Regex::new(r"(?i)^(Max)\s+(\d+(?:[.,]\d+)?%?)\s+([A-Za-z]+(?:\s+[A-Za-z]+)*)$")
            .unwrap()
            .captures(seg)
    {
        let stat = translate_stat_name(db, game_id, &c[3], glossary);
        return format!("Tối đa {} {stat}", &c[2]);
    }
    if let Some(c) =
        Regex::new(r"^([A-Za-z]+(?:\s+[A-Za-z]+)*)\s*([+-]\s*\d+(?:[.,]\d+)?%?)$")
            .unwrap()
            .captures(seg)
    {
        let stat = translate_stat_name(db, game_id, &c[1], glossary);
        return format!("{stat} {}", &c[2]);
    }
    if let Some(c) =
        Regex::new(r"^(\d+(?:[.,]\d+)?%?)\s+([A-Za-z]+(?:\s+[A-Za-z]+)*)$")
            .unwrap()
            .captures(seg)
    {
        let stat = translate_stat_name(db, game_id, &c[2], glossary);
        return format!("{} {stat}", &c[1]);
    }
    translate_stat_name(db, game_id, seg, glossary)
}

fn translate_stat_name(
    db: &DatabaseService,
    game_id: &str,
    key: &str,
    glossary: Option<&GlossaryService>,
) -> String {
    if let Some(g) = glossary {
        if let Some(v) = g.lookup_ci(key) {
            return v.replace("{SPACE}", "").trim().to_string();
        }
    }
    if key.eq_ignore_ascii_case("Stack") || key.eq_ignore_ascii_case("Stacks") {
        return "Tầng".to_string();
    }
    if let Some(v) = db.get_translation_by_source_text(Some(game_id), key, "en_to_vi") {
        return v.replace("{SPACE}", "").trim().to_string();
    }
    if key.len() > 2 && key.ends_with(['s', 'S']) {
        let singular = &key[..key.len() - 1];
        if let Some(v) = db.get_translation_by_source_text(Some(game_id), singular, "en_to_vi") {
            return v.replace("{SPACE}", "").trim().to_string();
        }
    }
    key.to_string()
}
