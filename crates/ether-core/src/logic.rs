use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use regex::{NoExpand, Regex};

use crate::database::{DatabaseService, adapt_translation_style, strip_wikilinks_for_search};
use crate::glossary::GlossaryService;
use crate::paths::replace_whole_word_ci;

pub const KNOWN_INTERWIKI_CODES: &[&str] = &[
    "de", "en", "es", "fr", "id", "it", "ja", "ko", "pl", "pt", "ru", "th", "tr", "zh", "zhs",
    "zht", "zh-cn", "zh-tw", "vi", "uk", "ar", "he", "nl", "sv", "no", "fi", "da", "cs", "hu",
    "ro", "bg", "el", "fa", "hi", "ms", "tl",
];

#[derive(Debug, Clone, Default)]
pub struct TranslationResult {
    pub translated_text: String,
    pub terms_replaced_count: usize,
    pub replacements_used: HashMap<String, String>,
}

pub struct LogicService<'a> {
    project_root: PathBuf,
    db: &'a DatabaseService,
    glossary: &'a GlossaryService,
    speaker_cache: Mutex<HashMap<String, String>>,
    dialogue_cache: Mutex<HashMap<String, String>>,
}

impl<'a> LogicService<'a> {
    pub fn new(
        project_root: &Path,
        db: &'a DatabaseService,
        glossary: &'a GlossaryService,
    ) -> Self {
        Self {
            project_root: project_root.to_path_buf(),
            db,
            glossary,
            speaker_cache: Mutex::new(HashMap::new()),
            dialogue_cache: Mutex::new(HashMap::new()),
        }
    }

    pub fn base_path(&self) -> &Path {
        &self.project_root
    }

    pub fn lookup_in_priority_glossary(&self, text: &str) -> String {
        let search = strip_wikilinks_for_search(text.trim());
        self.glossary.apply_glossary_replacement(&search)
    }

    pub fn lookup_with_fts(
        &self,
        text: &str,
        game_id: &str,
        direction: &str,
        allow_fuzzy: bool,
    ) -> Option<String> {
        let clean_game = game_id
            .split('_')
            .next()
            .unwrap_or(game_id)
            .to_ascii_lowercase();
        let pick = |rec: &crate::database::GameDataRecord| -> Option<String> {
            let raw = if direction == "en_to_vi" {
                if !rec.name_vi.is_empty() {
                    &rec.name_vi
                } else {
                    &rec.description_vi
                }
            } else if !rec.name_en.is_empty() {
                &rec.name_en
            } else {
                &rec.description_en
            };
            if raw.is_empty() {
                None
            } else {
                Some(normalize_traveler_result(raw, &clean_game))
            }
        };

        let search = strip_wikilinks_for_search(text.trim());
        let raw_trimmed = text.trim();
        let complex = strip_complex_wikitext_for_search(text);

        if let Some(rec) = self.db.get_exact_match_game_data(Some(game_id), &search, false) {
            if let Some(v) = pick(&rec) {
                return Some(v);
            }
        }
        if raw_trimmed != search {
            if let Some(rec) =
                self.db
                    .get_exact_match_game_data(Some(game_id), raw_trimmed, false)
            {
                if let Some(v) = pick(&rec) {
                    return Some(v);
                }
            }
        }
        if !complex.is_empty() && complex != search && complex != raw_trimmed {
            if let Some(rec) = self
                .db
                .get_exact_match_game_data(Some(game_id), &complex, false)
            {
                if let Some(v) = pick(&rec) {
                    return Some(v);
                }
            }
        }

        // Genshin Traveler alias variants
        if clean_game == "genshin" || clean_game == "gi" {
            let low = search.to_lowercase();
            if low.contains("{{traveler}}") || low.contains("(traveler)") || low.contains("{nickname}")
            {
                let v_nick = rx_traveler_alias()
                    .replace_all(&search, "{NICKNAME}")
                    .into_owned();
                let v_trav = rx_traveler_alias()
                    .replace_all(&search, "(Traveler)")
                    .into_owned();
                let v_tmpl = rx_traveler_alias()
                    .replace_all(&search, "{{Traveler}}")
                    .into_owned();
                for cand in [v_nick, v_trav, v_tmpl] {
                    if !cand.eq_ignore_ascii_case(&search) {
                        if let Some(rec) =
                            self.db
                                .get_exact_match_game_data(Some(game_id), &cand, false)
                        {
                            if let Some(v) = pick(&rec) {
                                return Some(v);
                            }
                        }
                    }
                }
            }
        }

        if !allow_fuzzy {
            return None;
        }

        let query_for_search = if !complex.is_empty() {
            complex.as_str()
        } else {
            search.as_str()
        };
        if query_for_search.len() < 30 {
            return None;
        }
        let search_col = if direction == "en_to_vi" { "En" } else { "Vi" };

        let page = self
            .db
            .search_game_data_paginated(Some(game_id), query_for_search, search_col, false, 1, 5);
        if let Some(first) = page.items.first() {
            let src_field = if direction == "en_to_vi" {
                if !first.description_en.is_empty() {
                    &first.description_en
                } else {
                    &first.name_en
                }
            } else if !first.description_vi.is_empty() {
                &first.description_vi
            } else {
                &first.name_vi
            };
            let diff = src_field.len().abs_diff(query_for_search.len());
            if diff <= query_for_search.len() / 2 + 30 {
                let res = if direction == "en_to_vi" {
                    if !first.description_vi.is_empty() {
                        &first.description_vi
                    } else {
                        &first.name_vi
                    }
                } else if !first.description_en.is_empty() {
                    &first.description_en
                } else {
                    &first.name_en
                };
                if !res.is_empty() {
                    return Some(normalize_traveler_result(res, &clean_game));
                }
            }
        }

        let core = extract_core_search_phrase(text);
        if core.len() >= 15 && core != query_for_search {
            let page2 = self
                .db
                .search_game_data_paginated(Some(game_id), &core, search_col, false, 1, 10);
            let core_l = core.to_lowercase();
            for item in &page2.items {
                let src = if direction == "en_to_vi" {
                    if !item.description_en.is_empty() {
                        &item.description_en
                    } else {
                        &item.name_en
                    }
                } else if !item.description_vi.is_empty() {
                    &item.description_vi
                } else {
                    &item.name_vi
                };
                if src.to_lowercase().contains(&core_l)
                    && src.len().abs_diff(text.len()) <= text.len() / 2 + 30
                {
                    let res = if direction == "en_to_vi" {
                        if !item.description_vi.is_empty() {
                            &item.description_vi
                        } else {
                            &item.name_vi
                        }
                    } else if !item.description_en.is_empty() {
                        &item.description_en
                    } else {
                        &item.name_en
                    };
                    if !res.is_empty() {
                        return Some(normalize_traveler_result(res, &clean_game));
                    }
                }
            }
        }

        None
    }

    pub fn translate_wikilinks_in_string(
        &self,
        text: &str,
        game_id: &str,
        direction: &str,
    ) -> String {
        let terms = extract_terms_from_markup(text);
        if terms.is_empty() {
            return text.to_string();
        }
        let db_map = self.db.get_bulk_translations(Some(game_id), &terms, direction);
        let mut out = text.to_string();
        for (k, v) in db_map {
            if !k.is_empty() && !v.is_empty() {
                let (next, _) = replace_whole_word_ci(&out, &k, &v);
                out = next;
            }
        }
        out
    }

    pub fn process_infobox_block(
        &self,
        block_lines: &[String],
        game_id: &str,
        direction: &str,
    ) -> String {
        block_lines
            .iter()
            .map(|l| self.translate_wikilinks_in_string(l, game_id, direction))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn translate_prefix_speaker(
        &self,
        speaker: &str,
        game_id: &str,
        direction: &str,
    ) -> String {
        let clean = strip_wikilinks_for_search(speaker.trim().trim_end_matches(':'));
        if clean.is_empty() {
            return speaker.to_string();
        }
        let cache_key = format!("{}|{}|{}", game_id.to_lowercase(), direction, clean.to_lowercase());
        if let Some(cached) = self
            .speaker_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&cache_key)
            .cloned()
        {
            return cached;
        }

        let res = self.translate_prefix_speaker_uncached(speaker, &clean, game_id, direction);
        self.speaker_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(cache_key, res.clone());
        res
    }

    fn translate_prefix_speaker_uncached(
        &self,
        speaker: &str,
        clean: &str,
        game_id: &str,
        direction: &str,
    ) -> String {
        let low = clean.to_lowercase();
        if matches!(
            low.as_str(),
            "traveler" | "(traveler)" | "{{traveler}}" | "nhà lữ hành" | "(nhà lữ hành)"
        ) {
            return "{{Traveler}}".to_string();
        }

        // Step 1: Glossary
        let gloss_rep = self.glossary.apply_glossary_replacement(clean);
        if !gloss_rep.eq_ignore_ascii_case(clean) && gloss_rep.to_lowercase() != low {
            return gloss_rep;
        }
        let spaced = Regex::new(r"([a-zA-Z]+)(\d+)")
            .unwrap()
            .replace_all(clean, "$1 $2")
            .into_owned();
        if let Some(v) = self.glossary.lookup_ci(clean).or_else(|| self.glossary.lookup_ci(&spaced)) {
            return v.to_string();
        }

        // Step 2: DB exact match (< 100 chars)
        for cand in [clean, spaced.as_str()] {
            if let Some(rec) = self.db.get_exact_match_game_data(Some(game_id), cand, true) {
                let picked = if direction == "en_to_vi" {
                    if !rec.name_vi.is_empty() {
                        &rec.name_vi
                    } else {
                        &rec.description_vi
                    }
                } else if !rec.name_en.is_empty() {
                    &rec.name_en
                } else {
                    &rec.description_en
                };
                if !picked.is_empty() && picked.len() < 100 {
                    return picked.to_string();
                }
            }
        }

        // Step 3: Combat/Wave label regex
        static RX_COMBAT: OnceLock<Regex> = OnceLock::new();
        let rx_combat = RX_COMBAT.get_or_init(|| {
            Regex::new(r"(?i)^(Battle|Wave|Round|Phase|Stage|Turn|Level|Challenge)\s*(\d+)$")
                .unwrap()
        });
        if let Some(caps) = rx_combat.captures(clean) {
            let word = &caps[1];
            let num = &caps[2];
            let default_vi = match word.to_ascii_lowercase().as_str() {
                "battle" => "Trận chiến",
                "wave" => "Đợt",
                "round" => "Hiệp",
                "phase" => "Giai đoạn",
                "stage" => "Tầng",
                "turn" => "Lượt",
                "level" => "Cấp",
                "challenge" => "Thử thách",
                _ => word,
            };
            let vi_word = self.glossary.lookup_ci(word).unwrap_or(default_vi);
            return format!("{vi_word} {num}");
        }

        speaker.to_string()
    }

    pub fn translate_single_item_name(
        &self,
        name: &str,
        game_id: &str,
        direction: &str,
    ) -> Option<String> {
        let clean = name.trim();
        if clean.is_empty() {
            return None;
        }
        if clean.starts_with("[[") && clean.ends_with("]]") && clean.len() > 4 {
            let inner = &clean[2..clean.len() - 2];
            if let Some((t, l)) = inner.split_once('|') {
                let nt = self
                    .translate_single_item_name(t, game_id, direction)
                    .unwrap_or_else(|| t.to_string());
                let nl = self
                    .translate_single_item_name(l, game_id, direction)
                    .unwrap_or_else(|| l.to_string());
                return Some(format!("[[{nt}|{nl}]]"));
            } else {
                let nt = self.translate_single_item_name(inner, game_id, direction)?;
                return Some(format!("[[{nt}]]"));
            }
        }
        if clean.starts_with("{{") && clean.ends_with("}}") && clean.len() > 4 {
            let inner = &clean[2..clean.len() - 2];
            let mut parts: Vec<String> = inner.split('|').map(String::from).collect();
            if parts.len() >= 2 {
                if let Some(nt) = self.translate_single_item_name(parts[1].trim(), game_id, direction) {
                    parts[1] = nt;
                    return Some(format!("{{{{{}}}}}", parts.join("|")));
                }
            }
            return None;
        }

        let gloss_rep = self.glossary.apply_glossary_replacement(clean);
        if !gloss_rep.eq_ignore_ascii_case(clean) && gloss_rep.to_lowercase() != clean.to_lowercase() {
            return Some(gloss_rep);
        }
        if let Some(v) = self.glossary.lookup_ci(clean) {
            return Some(v.to_string());
        }

        if let Some(rec) = self.db.get_exact_match_game_data(Some(game_id), clean, true) {
            let picked = if direction == "en_to_vi" {
                if !rec.name_vi.is_empty() {
                    &rec.name_vi
                } else {
                    &rec.description_vi
                }
            } else if !rec.name_en.is_empty() {
                &rec.name_en
            } else {
                &rec.description_en
            };
            if !picked.is_empty() && picked.len() < 100 {
                return Some(picked.to_string());
            }
        }

        if let Some(v) = self.lookup_with_fts(clean, game_id, direction, false) {
            if v.len() < 100 {
                return Some(v);
            }
        }
        None
    }

    pub fn translate_item_quantity_list(
        &self,
        text: &str,
        game_id: &str,
        direction: &str,
    ) -> String {
        if !contains_item_quantity(text) {
            return text.to_string();
        }
        let chunks = split_item_list_preserving_delims(text);
        static RX_ITEM: OnceLock<Regex> = OnceLock::new();
        let rx_item = RX_ITEM.get_or_init(|| {
            Regex::new(r"^(?P<lead>\s*)(?P<name>.+?)(?P<qty>\s*\*\s*[\d,.\s]+)?(?P<trail>\s*)$")
                .unwrap()
        });

        let mut any_translated = false;
        let mut out = String::with_capacity(text.len());
        for (i, chunk) in chunks.iter().enumerate() {
            if i % 2 == 1 {
                out.push_str(chunk);
                continue;
            }
            if let Some(caps) = rx_item.captures(chunk) {
                let name = &caps["name"];
                if let Some(trans) = self.translate_single_item_name(name, game_id, direction) {
                    if !trans.eq_ignore_ascii_case(name) {
                        any_translated = true;
                        out.push_str(&caps["lead"]);
                        out.push_str(&trans);
                        if let Some(q) = caps.name("qty") {
                            out.push_str(q.as_str());
                        }
                        out.push_str(&caps["trail"]);
                        continue;
                    }
                }
            }
            out.push_str(chunk);
        }

        if any_translated { out } else { text.to_string() }
    }

    pub fn process_dialogue_line_optimized(
        &self,
        line: &str,
        game_id: &str,
        direction: &str,
        allow_fuzzy: bool,
    ) -> String {
        // Step 0a: Reward/item quantity list
        if contains_item_quantity(line) {
            let item_res = self.translate_item_quantity_list(line, game_id, direction);
            if !item_res.eq_ignore_ascii_case(line) {
                return item_res;
            }
        }

        // Step 0b: {{Traveler}}: speaker
        static RX_TRAV_SPK: OnceLock<Regex> = OnceLock::new();
        let rx_trav = RX_TRAV_SPK.get_or_init(|| {
            Regex::new(r"(?i)^(?P<structure>[:;*#\s]*(?:(?:\{\{\s*(?:A|VO|Vo|DIcon|dicon|Sound|PlayMusic|Dialogue|Audio)\b[^}]*\}\}\s*|<!--.*?-->\s*)*))\{\{Traveler\}\}:(?P<suffix>\s*)(?P<content>.*)$").unwrap()
        });
        if let Some(caps) = rx_trav.captures(line) {
            let content = self.translate_dialogue_content(&caps["content"], game_id, direction, allow_fuzzy);
            return format!("{}{{{{{}}}}}:{}{}", &caps["structure"], "Traveler", &caps["suffix"], content);
        }

        // Step 1: Quoted/bold speaker
        static RX_SPK: OnceLock<Regex> = OnceLock::new();
        static RX_SKIP_TMPL: OnceLock<Regex> = OnceLock::new();
        let rx_spk = RX_SPK.get_or_init(|| {
            Regex::new(r#"^(?P<structure>[:;*#\s]*(?:(?:\{\{\s*(?:A|VO|Vo|DIcon|dicon|Sound|PlayMusic|Dialogue|Audio)\b[^}]*\}\}\s*|<!--.*?-->\s*)*))(?P<openQuote>'''|''"|'"|'''"|"'|''|"|'|“)(?P<speaker>(?:\[\[.+?\]\]|[^':\n\r"“”]+?))(?P<colon>:?)(?P<closeQuote>'''|"''|"'''|"'|'"|''|"|'|”)(?P<outerColon>:?)(?:(?P<suffix>\s+)(?P<content>.*))?$"#).unwrap()
        });
        let rx_skip_tmpl = RX_SKIP_TMPL.get_or_init(|| {
            Regex::new(r"(?i)^\{\{\s*(?:enemy\s+list|enemies|drop|item\s+list|combat|battle|card|navbox|infobox|character\s+ascension)\b").unwrap()
        });
        if let Some(caps) = rx_spk.captures(line) {
            let open_q = &caps["openQuote"];
            let colon = &caps["colon"];
            let outer_colon = &caps["outerColon"];
            let valid = colon == ":"
                || outer_colon == ":"
                || matches!(open_q, "'''" | "''\"" | "'\"" | "'''\"" | "''" | "\"'" | "\"");
            if valid {
                let spk = self.translate_prefix_speaker(&caps["speaker"], game_id, direction);
                let suffix = caps.name("suffix").map(|m| m.as_str()).unwrap_or("");
                let raw_content = caps.name("content").map(|m| m.as_str()).unwrap_or("");
                let trans_content = if raw_content.is_empty() || rx_skip_tmpl.is_match(raw_content) {
                    raw_content.to_string()
                } else {
                    self.translate_dialogue_content(raw_content, game_id, direction, allow_fuzzy)
                };
                return format!(
                    "{}{}{}{}{}{}{}{}",
                    &caps["structure"],
                    open_q,
                    spk,
                    colon,
                    &caps["closeQuote"],
                    outer_colon,
                    suffix,
                    trans_content
                );
            }
        }

        // Step 2: Quoted dialogue line
        static RX_QUOTED: OnceLock<Regex> = OnceLock::new();
        if let Some(caps) = RX_QUOTED
            .get_or_init(|| {
                Regex::new(r#"^(?P<prefix>[:;*#\s]*)(?P<quote>["“])(?P<inner>[^"”\n\r]+)(?P<endquote>["”])(?P<suffix>.*)$"#).unwrap()
            })
            .captures(line)
        {
            let inner = self.translate_dialogue_content(&caps["inner"], game_id, direction, allow_fuzzy);
            return format!(
                "{}{}{}{}{}",
                &caps["prefix"], &caps["quote"], inner, &caps["endquote"], &caps["suffix"]
            );
        }

        // Step 2b: Parenthetical action/branch line
        static RX_PAREN: OnceLock<Regex> = OnceLock::new();
        if let Some(caps) = RX_PAREN
            .get_or_init(|| Regex::new(r"^(?P<prefix>[:;*#\s]*)\((?P<inner>[^)]{2,})\)(?P<suffix>\s*)$").unwrap())
            .captures(line)
        {
            let inner = self.translate_dialogue_content(&caps["inner"], game_id, direction, allow_fuzzy);
            return format!("{}({}){}", &caps["prefix"], inner, &caps["suffix"]);
        }

        // Step 3: Fallback prefix
        static RX_FALLBACK: OnceLock<Regex> = OnceLock::new();
        if let Some(caps) = RX_FALLBACK
            .get_or_init(|| {
                Regex::new(r#"^(?P<prefix>[:;*#\s]*(?:'''[^:]+?:'''\s*|'"[^:]+?:"'\s*|\{\{.*?\}\}\s*|<!--.*?-->\s*)*)(?P<content>.*)$"#).unwrap()
            })
            .captures(line)
        {
            let prefix = &caps["prefix"];
            let content = &caps["content"];
            if !prefix.is_empty() && !content.is_empty() {
                let trans = self.translate_dialogue_content(content, game_id, direction, allow_fuzzy);
                return format!("{prefix}{trans}");
            }
        }

        // Step 4
        self.translate_dialogue_content(line, game_id, direction, allow_fuzzy)
    }

    pub fn translate_dialogue_content(
        &self,
        content: &str,
        game_id: &str,
        direction: &str,
        allow_fuzzy: bool,
    ) -> String {
        let clean = content.trim();
        if clean.is_empty() {
            return content.to_string();
        }
        let cache_key = format!(
            "{}|{}|{}|{}",
            game_id.to_lowercase(),
            direction,
            allow_fuzzy,
            clean.to_lowercase()
        );
        if let Some(cached) = self
            .dialogue_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&cache_key)
            .cloned()
        {
            return cached;
        }

        let res = self.translate_dialogue_content_internal(content, clean, game_id, direction, allow_fuzzy);
        self.dialogue_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(cache_key, res.clone());
        res
    }

    fn translate_dialogue_content_internal(
        &self,
        content: &str,
        clean: &str,
        game_id: &str,
        direction: &str,
        allow_fuzzy: bool,
    ) -> String {
        if contains_item_quantity(clean) {
            let item_res = self.translate_item_quantity_list(clean, game_id, direction);
            if !item_res.eq_ignore_ascii_case(clean) {
                return item_res;
            }
        }

        let search_clean = strip_wikilinks_for_search(clean);
        if let Some(mut db_match) = self.lookup_with_fts(&search_clean, game_id, direction, allow_fuzzy) {
            if let Some(m) = rx_paren_annotation().find(content) {
                let loc = localize_stat_annotation(m.as_str().trim());
                db_match = insert_annotation_into_translation(content, m.start(), &loc, &db_match);
            }
            return adapt_dialogue_markup(content, &db_match);
        }

        // Step 1b: strip parenthetical stat annotation & retry lookup
        if let Some(m) = rx_paren_annotation().find(content) {
            let mut stripped = format!("{}{}", &content[..m.start()], &content[m.end()..]);
            stripped = Regex::new(r"[ \t]+").unwrap().replace_all(&stripped, " ").trim().to_string();
            stripped = Regex::new(r"\s+\.").unwrap().replace_all(&stripped, ".").into_owned();
            if let Some(db_match) = self.lookup_with_fts(&stripped, game_id, direction, allow_fuzzy) {
                let loc = localize_stat_annotation(m.as_str().trim());
                let with_anno = insert_annotation_into_translation(content, m.start(), &loc, &db_match);
                return adapt_dialogue_markup(content, &with_anno);
            }
        }

        let gloss_rep = self.glossary.apply_glossary_replacement(&search_clean);
        if !gloss_rep.eq_ignore_ascii_case(&search_clean)
            && gloss_rep.to_lowercase() != search_clean.to_lowercase()
        {
            return adapt_dialogue_markup(content, &gloss_rep);
        }

        self.translate_wikilinks_in_string(content, game_id, direction)
    }

    pub fn process_header_line(&self, line: &str, game_id: &str, direction: &str) -> String {
        static RX_HDR: OnceLock<Regex> = OnceLock::new();
        let Some(caps) = RX_HDR
            .get_or_init(|| Regex::new(r"^(={2,}\s*)(.*?)(\s*={2,})$").unwrap())
            .captures(line)
        else {
            return line.to_string();
        };
        let eq_left = &caps[1];
        let header_text = &caps[2];
        let eq_right = &caps[3];
        let clean_header = header_text.trim();
        let search_header = strip_wikilinks_for_search(clean_header);

        // 1. Glossary exact or replacement
        if let Some(v) = self.glossary.lookup_ci(&search_header) {
            return format!("{eq_left}{v}{eq_right}");
        }
        let gloss_rep = self.glossary.apply_glossary_replacement(&search_header);
        if !gloss_rep.eq_ignore_ascii_case(&search_header)
            && gloss_rep.to_lowercase() != search_header.to_lowercase()
        {
            return format!("{eq_left}{gloss_rep}{eq_right}");
        }

        // 2. DB exact match (< 100 chars for description)
        if let Some(rec) = self
            .db
            .get_exact_match_game_data(Some(game_id), &search_header, true)
        {
            let picked = if direction == "en_to_vi" {
                if !rec.name_vi.is_empty() {
                    Some(rec.name_vi)
                } else if !rec.description_vi.is_empty() && rec.description_vi.len() < 100 {
                    Some(rec.description_vi)
                } else {
                    None
                }
            } else if !rec.name_en.is_empty() {
                Some(rec.name_en)
            } else if !rec.description_en.is_empty() && rec.description_en.len() < 100 {
                Some(rec.description_en)
            } else {
                None
            };
            if let Some(p) = picked {
                return format!("{eq_left}{p}{eq_right}");
            }
        }

        // 3. Wikilink replacement
        let wl = self.translate_wikilinks_in_string(header_text, game_id, direction);
        if wl != header_text {
            return format!("{eq_left}{wl}{eq_right}");
        }

        format!("{eq_left}{clean_header}{eq_right}")
    }

    pub fn smart_replace_handler(
        &self,
        text: &str,
        game_id: &str,
        direction: &str,
    ) -> TranslationResult {
        let mut current = self.glossary.apply_glossary_replacement(text);
        let terms = extract_terms_from_markup(&current);
        let db_map = self.db.get_bulk_translations(Some(game_id), &terms, direction);
        let mut replacements_used = HashMap::new();
        let mut count = 0usize;

        for (k, v) in db_map {
            if k.is_empty() || v.is_empty() {
                continue;
            }
            let (next, n) = replace_whole_word_ci(&current, &k, &v);
            if n > 0 {
                current = next;
                replacements_used.insert(k, v);
                count += 1;
            }
        }

        TranslationResult {
            translated_text: current,
            terms_replaced_count: count,
            replacements_used,
        }
    }

    pub fn translate_extract_mode(
        &self,
        text: &str,
        game_id: &str,
        direction: &str,
    ) -> HashMap<String, String> {
        let terms = extract_terms_from_markup(text);
        let db_map = self.db.get_bulk_translations(Some(game_id), &terms, direction);
        let mut out = HashMap::with_capacity(terms.len());
        for t in terms {
            let v = db_map.get(&t).cloned().unwrap_or_default();
            out.insert(t, v);
        }
        out
    }

    pub fn process_ref_tags(&self, text: &str, game_id: &str, direction: &str) -> String {
        static RX_REF: OnceLock<Regex> = OnceLock::new();
        let rx = RX_REF.get_or_init(|| Regex::new(r"(?i)<ref\b[^>]*>(.*?)</ref>").unwrap());
        rx.replace_all(text, |caps: &regex::Captures<'_>| {
            let inner = self.translate_wikilinks_in_string(&caps[1], game_id, direction);
            format!("<ref>{inner}</ref>")
        })
        .into_owned()
    }
}

// ---------- Standalone Pure Functions ----------

pub fn standardize_text(text: &str) -> String {
    let norm = text.replace("\r\n", "\n").replace('\r', "\n");
    Regex::new(r"[ \t]+")
        .unwrap()
        .replace_all(&norm, " ")
        .trim()
        .to_string()
}

pub fn strip_complex_wikitext_for_search(text: &str) -> String {
    let mut s = strip_wikilinks_for_search(text);
    s = Regex::new(r"(?i)\{\{Traveler(?:\|[^}]+)?\}\}")
        .unwrap()
        .replace_all(&s, "{NICKNAME}")
        .into_owned();
    s = Regex::new(r"(?i)\{\{Color\|[^|]+\|(?:nobold=[01]\|)?([^{}|]+)\}\}")
        .unwrap()
        .replace_all(&s, "$1")
        .into_owned();
    s = Regex::new(r"(?i)\(\{\{tt\|([^|]+)\|on mobile\}\}/\{\{tt\|([^|]+)\|on controller\}\}/\{\{tt\|([^|]+)\|on keyboard\}\}\)")
        .unwrap()
        .replace_all(&s, "{LAYOUT_MOBILE#$1}{LAYOUT_CONTROLLER#$2}{LAYOUT_KEYBOARD#$3}")
        .into_owned();
    s = Regex::new(r"(?i)\{\{tt\|([^|]+)\|[^}]+\}\}")
        .unwrap()
        .replace_all(&s, "$1")
        .into_owned();
    s = s
        .replace("&mdash;", "—")
        .replace("&hellip;", "...")
        .replace("&nbsp;", " ");
    s = Regex::new(r#"'{2,5}["“”]|["“”]'{2,5}"#)
        .unwrap()
        .replace_all(&s, "\"")
        .into_owned();
    s = Regex::new(r"'{2,}")
        .unwrap()
        .replace_all(&s, "")
        .into_owned();
    s.trim().to_string()
}

pub fn extract_core_search_phrase(text: &str) -> String {
    let clean = strip_complex_wikitext_for_search(text);
    let no_braces = Regex::new(r"\{[^}]+\}").unwrap().replace_all(&clean, " ");
    let collapsed = Regex::new(r"[ \t]+")
        .unwrap()
        .replace_all(no_braces.trim(), " ")
        .into_owned();

    let mut best = String::new();
    for seg in collapsed.split(['?', '!', '.', ';', '—', '-']) {
        let t = seg.trim();
        if t.len() >= 10 && t.len() <= 80 && t.len() > best.len() {
            best = t.to_string();
        }
    }
    if !best.is_empty() {
        return best;
    }
    if clean.len() >= 6 {
        clean.chars().take(60).collect::<String>().trim().to_string()
    } else {
        String::new()
    }
}

fn normalize_traveler_result(res: &str, clean_game: &str) -> String {
    if clean_game == "genshin" || clean_game == "gi" {
        res.replace("(Traveler)", "{{Traveler}}")
            .replace("(Nhà Lữ Hành)", "{{Traveler}}")
            .replace("{NICKNAME}", "{{Traveler}}")
    } else {
        res.to_string()
    }
}

fn rx_traveler_alias() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{\{Traveler\}\}|\(Traveler\)|\{NICKNAME\}").unwrap())
}

fn rx_paren_annotation() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| {
        Regex::new(r"(?i)\s*\(\s*(?:'{2,5})?\s*(?:\d+[%]?(?:\s+[A-Za-z]+)?|\d+)(?:'{2,5})?(?:\s*,\s*(?:'{2,5})?[^()]*(?:'{2,5})?)*\s*\)").unwrap()
    })
}

pub fn contains_item_quantity(text: &str) -> bool {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"\*\s*\d[\d,.]*").unwrap())
        .is_match(text)
}

/// Splits on `;`, `\r?\n`, or `,` NOT followed by an ASCII digit (equivalent to `(;|\r?\n|,(?!\d))`).
fn split_item_list_preserving_delims(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        let delim_len = if bytes[i] == b';' {
            Some(1)
        } else if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
            Some(2)
        } else if bytes[i] == b'\n' {
            Some(1)
        } else if bytes[i] == b',' && !bytes.get(i + 1).is_some_and(|b| b.is_ascii_digit()) {
            Some(1)
        } else {
            None
        };

        if let Some(dlen) = delim_len {
            out.push(text[start..i].to_string());
            out.push(text[i..i + dlen].to_string());
            i += dlen;
            start = i;
        } else {
            i += 1;
        }
    }
    out.push(text[start..].to_string());
    out
}

pub fn adapt_dialogue_markup(source_text: &str, trans_text: &str) -> String {
    let mut res = trans_text.to_string();
    let src_l = source_text.to_lowercase();

    // 1. Color alias sync
    if src_l.contains("{{color|h|") {
        res = Regex::new(r"(?i)\{\{Color\|highlight\|")
            .unwrap()
            .replace_all(&res, "{{Color|h|")
            .into_owned();
    }
    if src_l.contains("{{color|k|") {
        res = Regex::new(r"(?i)\{\{Color\|keyword\|")
            .unwrap()
            .replace_all(&res, "{{Color|k|")
            .into_owned();
    }

    // 2. Color tag restoration
    let rx_src_color =
        Regex::new(r"(?i)\{\{Color\|(?P<tag>[^|]+)\|(?:(?P<nobold>nobold=[01])\|)?").unwrap();
    if let Some(caps) = rx_src_color.captures(source_text) {
        let tag = &caps["tag"];
        let nobold = caps
            .name("nobold")
            .map(|m| format!("{}|", m.as_str()))
            .unwrap_or_default();
        if res.to_lowercase().contains("<color=") {
            let rx_html_col = Regex::new(r"(?is)<color=#[^>]+>(.*?)</color>").unwrap();
            res = rx_html_col
                .replace_all(&res, |c: &regex::Captures<'_>| {
                    format!("{{{{Color|{tag}|{nobold}{}}}}}", &c[1])
                })
                .into_owned();
        } else if !res.to_lowercase().contains("{{color|")
            && source_text.trim().to_lowercase().starts_with("{{color|")
            && source_text.trim().ends_with("}}")
        {
            res = format!("{{{{Color|{tag}|{nobold}{res}}}}}");
        }
    }

    if let Some(caps) = Regex::new(r"(?i)\{\{Color\|(?P<tag>h|highlight)\|nobold=1\|\{Trailblazer\}\}\}")
        .unwrap()
        .captures(source_text)
    {
        if !res.to_lowercase().contains("{{color|") && res.contains("{Nhà Khai Phá}") {
            let tag = &caps["tag"];
            res = res.replace(
                "{Nhà Khai Phá}",
                &format!("{{{{Color|{tag}|nobold=1|{{Nhà Khai Phá}}}}}}"),
            );
        }
    }

    // 3. Layout template conversion
    if res.contains("{LAYOUT_MOBILE#") {
        let rx_lay = Regex::new(
            r"(?i)\{LAYOUT_MOBILE#([^}]+)\}\{LAYOUT_CONTROLLER#([^}]+)\}\{LAYOUT_KEYBOARD#([^}]+)\}",
        )
        .unwrap();
        let repl = if src_l.contains("on mobile") {
            "({{tt|$1|on mobile}}/{{tt|$2|on controller}}/{{tt|$3|on keyboard}})"
        } else {
            "({{tt|$1|trên thiết bị di động}}/{{tt|$2|trên tay cầm}}/{{tt|$3|trên bàn phím}})"
        };
        res = rx_lay.replace_all(&res, repl).into_owned();
    }

    // 4. Trailing &mdash;
    if source_text.trim_end().ends_with("&mdash;") {
        let rt = res.trim_end();
        if rt.ends_with("...") || rt.ends_with('…') || rt.ends_with('—') {
            let stripped = Regex::new(r"(?:\s*\.{3}|\s*…|\s*—|\s*&mdash;)\s*$")
                .unwrap()
                .replace(rt, "");
            res = format!("{stripped} &mdash;");
        } else if !rt.ends_with("&mdash;") {
            res = format!("{rt} &mdash;");
        }
    }

    // 5. Traveler normalization
    let res_l = res.to_lowercase();
    if src_l.contains("{{traveler}}")
        || src_l.contains("(traveler)")
        || res_l.contains("(traveler)")
        || res_l.contains("(nhà lữ hành)")
    {
        res = res
            .replace("(Traveler)", "{{Traveler}}")
            .replace("(Nhà Lữ Hành)", "{{Traveler}}")
            .replace("{NICKNAME}", "{{Traveler}}");
    }

    // 6. Quotes / Bold / Italic style parity
    adapt_translation_style(source_text, &res)
}

pub fn localize_stat_annotation(annotation: &str) -> String {
    let pairs = [
        (r"(?i)\bMax\s+HP\b", "HP Tối Đa"),
        (r"(?i)\bATK\b", "Tấn Công"),
        (r"(?i)\bDEF\b", "Phòng Thủ"),
        (r"(?i)\bSPD\b", "Tốc Độ"),
        (r"(?i)\bCRIT\s+Rate\b", "Tỷ Lệ Bạo Kích"),
        (r"(?i)\bCRIT\s+DMG\b", "Sát Thương Bạo Kích"),
        (r"(?i)\bBreak\s+Effect\b", "Tấn Công Kích Phá"),
        (r"(?i)\bEffect\s+Hit\s+Rate\b", "Chính Xác Hiệu Ứng"),
        (r"(?i)\bEffect\s+RES\b", "Kháng Hiệu Ứng"),
        (r"(?i)\bEnergy\s+Regeneration\s+Rate\b", "Hiệu Suất Hồi Năng Lượng"),
        (r"(?i)\bTurns?\b", "Hiệp"),
        (r"(?i)\bStacks?\b", "Tầng"),
    ];
    let mut s = annotation.to_string();
    for (pat, rep) in pairs {
        s = Regex::new(pat).unwrap().replace_all(&s, NoExpand(rep)).into_owned();
    }
    s
}

pub fn insert_annotation_into_translation(
    original_en: &str,
    anno_index: usize,
    localized_anno: &str,
    vi_base: &str,
) -> String {
    let before = original_en[..anno_index.min(original_en.len())].trim();
    let before_l = before.to_lowercase();
    if before_l.ends_with("dmg") || before_l.ends_with("damage") {
        if let Some(m) = Regex::new(r"(?i)^Gây\s+(?:Sát\s+Thương|ST)\s+[^\s,.]+")
            .unwrap()
            .find(vi_base)
        {
            return format!(
                "{} {localized_anno}{}",
                &vi_base[..m.end()],
                &vi_base[m.end()..]
            );
        }
    }

    let after = original_en[anno_index.min(original_en.len())..].trim();
    if after.ends_with('.') && !after.chars().any(|c| c.is_ascii_lowercase()) {
        return insert_before_trailing_dot(vi_base, localized_anno);
    }

    if let Some(m) = Regex::new(r"(?i)(tăng|giảm)\s+(Tấn\s+Công|Phòng\s+Thủ|HP|Tốc\s+Độ)")
        .unwrap()
        .find(vi_base)
    {
        return format!(
            "{} {localized_anno}{}",
            &vi_base[..m.end()],
            &vi_base[m.end()..]
        );
    }

    insert_before_trailing_dot(vi_base, localized_anno)
}

fn insert_before_trailing_dot(vi_base: &str, localized_anno: &str) -> String {
    let t = vi_base.trim_end();
    if let Some(prefix) = t.strip_suffix('.') {
        format!("{prefix} {localized_anno}.")
    } else {
        format!("{t} {localized_anno}")
    }
}

pub fn extract_terms_from_markup(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let rx_wl = Regex::new(r"\[\[(?:[^|\]]+\|)?([^\]]+)\]\]").unwrap();
    let rx_bold = Regex::new(r"'''([^']+)'''").unwrap();

    for rx in [&rx_wl, &rx_bold] {
        for caps in rx.captures_iter(text) {
            let t = caps[1].trim();
            if !t.is_empty() && seen.insert(t.to_lowercase()) {
                out.push(t.to_string());
            }
        }
    }
    out
}

pub fn generate_interwiki_links(title: &str) -> String {
    let t = title.trim();
    format!("\n[[en:{t}]]\n[[vi:{t}]]\n")
}

/// Extracts `(lang_code, localized_title)` entries from `{{Other Languages|...}}`.
pub fn extract_interwiki_from_other_languages(wikitext: &str) -> Vec<(String, String)> {
    let rx_block = Regex::new(r"(?is)\{\{\s*(?:Other\s+Languages|Otherlang)\b([\s\S]*?)\}\}").unwrap();
    let rx_param = Regex::new(r"\|\s*([a-zA-Z0-9_-]+)\s*=\s*([^\r\n|}]*)").unwrap();
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for b in rx_block.captures_iter(wikitext) {
        let body = &b[1];
        for p in rx_param.captures_iter(body) {
            let raw_key = p[1].trim().to_lowercase();
            let raw_val = clean_wiki_markup_title(p[2].trim());
            if raw_val.is_empty()
                || raw_key.ends_with("_rm")
                || raw_key.ends_with("_tl")
                || raw_key.ends_with("_lit")
            {
                continue;
            }
            let code = match raw_key.as_str() {
                "zh-cn" | "zh_cn" | "zh" | "chinese" => "zhs",
                "zh-tw" | "zh_tw" => "zht",
                other if KNOWN_INTERWIKI_CODES.contains(&other) => other,
                _ => continue,
            };
            if seen.insert(code.to_string()) {
                out.push((code.to_string(), raw_val));
            }
        }
    }
    out
}

// ---------- Batch Queue Parser & Title Extractors ----------

pub fn extract_title_from_url_or_input(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let low = trimmed.to_lowercase();
    if low.starts_with("http://")
        || low.starts_with("https://")
        || low.contains(".fandom.com/")
        || low.contains("/wiki/")
    {
        if let Some(pos) = low.find("/wiki/") {
            let after = &trimmed[pos + 6..];
            let cut = after.find(['?', '#']).map(|i| &after[..i]).unwrap_or(after);
            let decoded = urlencoding::decode(cut)
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| cut.to_string());
            return decoded.replace('_', " ").trim().to_string();
        }
    }
    trimmed.replace('_', " ").trim().to_string()
}

pub fn parse_queue_input_titles(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |s: String| {
        let t = s.trim();
        if !t.is_empty() && seen.insert(t.to_lowercase()) {
            out.push(t.to_string());
        }
    };

    let rx_md = Regex::new(r"\[([^\]]+)\]\(([^)\s]+(?:\([^)]*\)[^)\s]*)*)\)").unwrap();
    let rx_wl = Regex::new(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]").unwrap();

    for line in raw.lines() {
        let tr = line.trim();
        if tr.is_empty() {
            continue;
        }
        let md_caps: Vec<_> = rx_md.captures_iter(tr).collect();
        if !md_caps.is_empty() {
            for c in md_caps {
                let label = c[1].trim().to_string();
                let url = c[2].replace(r"\(", "(").replace(r"\)", ")");
                if url.to_lowercase().contains("/wiki/") {
                    let extracted = extract_title_from_url_or_input(&url);
                    if !extracted.is_empty() {
                        add(extracted);
                        continue;
                    }
                }
                add(label);
            }
            continue;
        }

        let wl_caps: Vec<_> = rx_wl.captures_iter(tr).collect();
        if !wl_caps.is_empty() {
            for c in wl_caps {
                add(c[1].replace('_', " "));
            }
            continue;
        }

        if tr.contains('•')
            || tr.contains('·')
            || (tr.contains(';') && !tr.to_lowercase().starts_with("http"))
        {
            for part in tr.split(['•', '·', ';']) {
                add(extract_title_from_url_or_input(part.trim()));
            }
            continue;
        }

        add(extract_title_from_url_or_input(tr));
    }

    out
}

pub fn parse_html_clipboard_titles(html: &str) -> Vec<String> {
    let slice = match (html.find("<!--StartFragment-->"), html.find("<!--EndFragment-->")) {
        (Some(s), Some(e)) if e > s => &html[s + 20..e],
        _ => html,
    };
    let rx = Regex::new(
        r#"(?i)href\s*=\s*["'](?:https?:)?//[^"']*/wiki/([^"'#?]+)|href\s*=\s*["']/wiki/([^"'#?]+)"#,
    )
    .unwrap();
    let skip_prefixes = [
        "file:", "special:", "template:", "category:", "help:", "user:", "talk:", "tập tin:",
        "đặc biệt:", "bản mẫu:", "thể loại:",
    ];
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for c in rx.captures_iter(slice) {
        let slug = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str()).unwrap_or("");
        let decoded = urlencoding::decode(slug)
            .map(|v| v.into_owned())
            .unwrap_or_else(|_| slug.to_string());
        let cleaned = decoded
            .replace('_', " ")
            .replace("&amp;", "&")
            .replace("&#39;", "'")
            .replace("&quot;", "\"")
            .trim()
            .to_string();
        let low = cleaned.to_lowercase();
        if cleaned.is_empty() || skip_prefixes.iter().any(|p| low.starts_with(p)) {
            continue;
        }
        if seen.insert(low) {
            out.push(cleaned);
        }
    }
    out
}

pub fn clean_wiki_markup_title(raw: &str) -> String {
    let s1 = Regex::new(r"<!--[\s\S]*?-->").unwrap().replace_all(raw, "");
    let s2 = Regex::new(r"(?i)\{\{\s*(?:tt|rubi|tooltip)\s*\|\s*([^|{}]+)(?:\|[^{}]*)?\}\}")
        .unwrap()
        .replace_all(&s1, "$1");
    let s3 = Regex::new(r"(?i)\{\{\s*lang\s*\|\s*[^|{}]+(?:\|([^|{}]+))?\}\}")
        .unwrap()
        .replace_all(&s2, "$1");
    let s4 = Regex::new(r"\{\{[^{}]*\}\}").unwrap().replace_all(&s3, "");
    let s5 = Regex::new(r"\[\[(?:[^|\]]*\|)?([^\]]+)\]\]")
        .unwrap()
        .replace_all(&s4, "$1");
    let s6 = s5.replace("'''", "").replace("''", "");
    Regex::new(r"[\|}]+$")
        .unwrap()
        .replace(s6.trim(), "")
        .trim()
        .to_string()
}

pub fn extract_vietnamese_title_from_wikitext(wikitext: &str) -> Option<String> {
    let patterns = [
        r"(?i)\|\s*(?:vi|vietnamese|vi_vn)\s*=\s*([^\r\n]+)",
        r"(?i)\{\{\s*(?:Other\s+Languages|Otherlang)/Line\s*\|\s*(?:vi|vietnamese)\s*\|\s*([^|}\r\n]+)",
        r"(?i)\{\{\s*(?:Other\s+Languages|Otherlang)/Line\s*\|\s*1\s*=\s*(?:vi|vietnamese)\s*\|\s*2\s*=\s*([^|}\r\n]+)",
        r"(?i)\[\[\s*vi\s*:\s*([^\]|]+)",
    ];
    for pat in patterns {
        if let Some(caps) = Regex::new(pat).unwrap().captures(wikitext) {
            let cleaned = clean_wiki_markup_title(&caps[1]);
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }
    None
}
