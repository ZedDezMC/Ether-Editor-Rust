use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::paths::{exe_dir, format_bytes, read_text_strip_bom, write_text_atomic};
use crate::session::AssistantState;
use crate::strings;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveFileInfo {
    pub file_name: String,
    pub full_path: PathBuf,
    pub extension: String,
    pub size_bytes: u64,
    pub size_formatted: String,
    pub modified_time: String,
    pub modified_short: String,
    pub icon_color: String,
}

#[derive(Debug, Clone, Default)]
pub struct ProjectFileResult {
    pub ok: bool,
    pub file_type: String, // "project" | "text"
    pub source: String,
    pub target: String,
    pub title_en: String,
    pub title_vi: String,
    pub game: String,
    pub path: PathBuf,
    pub message: String,
    pub assistant_state: Option<AssistantState>,
}

#[derive(Debug, Clone, Default)]
pub struct StorageStats {
    pub db_bytes: u64,
    pub text_map_bytes: u64,
    pub hsr_json_bytes: u64,
    pub gi_json_bytes: u64,
    pub zzz_json_bytes: u64,
    pub cache_bytes: u64,
    pub total_bytes: u64,
}

pub struct ProjectService {
    project_root: PathBuf,
    saves_dir: PathBuf,
}

impl ProjectService {
    pub fn new(project_root: &Path) -> Self {
        let saves_dir = project_root.join("saves");
        let _ = fs::create_dir_all(&saves_dir);
        Self {
            project_root: project_root.to_path_buf(),
            saves_dir,
        }
    }

    pub fn saves_dir(&self) -> &Path {
        &self.saves_dir
    }

    pub fn resolve_path(&self, file_path: &str) -> Option<PathBuf> {
        let trimmed = file_path.trim();
        if trimmed.is_empty() {
            return None;
        }
        let p = Path::new(trimmed);
        if !p.is_absolute() && p.parent().is_none_or(|par| par.as_os_str().is_empty()) {
            Some(self.saves_dir.join(p))
        } else {
            Some(p.to_path_buf())
        }
    }

    pub fn load_file(&self, file_path: &str) -> ProjectFileResult {
        let Some(resolved) = self.resolve_path(file_path) else {
            return ProjectFileResult {
                ok: false,
                message: strings::core_project::EMPTY_FILE_PATH.to_string(),
                ..Default::default()
            };
        };

        if !resolved.exists() {
            let p_str = resolved.display().to_string();
            return ProjectFileResult {
                ok: false,
                path: resolved.clone(),
                message: strings::fmt(strings::core_project::FILE_NOT_FOUND, &[("path", &p_str)]),
                ..Default::default()
            };
        }

        let content = match read_text_strip_bom(&resolved) {
            Ok(c) => c,
            Err(e) => {
                return ProjectFileResult {
                    ok: false,
                    path: resolved,
                    message: e.to_string(),
                    ..Default::default()
                };
            }
        };

        if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&content) {
            let has_project_key = obj.contains_key("source")
                || obj.contains_key("ether_source")
                || obj.contains_key("target")
                || obj.contains_key("ether_target");

            if has_project_key {
                let get_str = |k: &str| {
                    obj.get(k)
                        .and_then(|v| match v {
                            Value::String(s) => Some(s.clone()),
                            Value::Null => None,
                            other => Some(other.to_string()),
                        })
                        .unwrap_or_default()
                };
                let source = if obj.get("source").is_some_and(|v| !v.is_null()) {
                    get_str("source")
                } else {
                    get_str("ether_source")
                };
                let target = if obj.get("target").is_some_and(|v| !v.is_null()) {
                    get_str("target")
                } else {
                    get_str("ether_target")
                };
                let game = {
                    let g = get_str("game");
                    if g.is_empty() { "hsr".to_string() } else { g }
                };
                let assistant_state = obj
                    .get("assistant_state")
                    .filter(|v| v.is_object())
                    .and_then(|v| serde_json::from_value::<AssistantState>(v.clone()).ok());

                return ProjectFileResult {
                    ok: true,
                    file_type: "project".to_string(),
                    source,
                    target,
                    title_en: get_str("title_en"),
                    title_vi: get_str("title_vi"),
                    game,
                    path: resolved,
                    message: String::new(),
                    assistant_state,
                };
            }
        }

        ProjectFileResult {
            ok: true,
            file_type: "text".to_string(),
            source: content,
            target: String::new(),
            path: resolved,
            ..Default::default()
        }
    }

    pub fn save_workspace(
        &self,
        file_path: &str,
        source_text: &str,
        target_text: &str,
        game_id: &str,
        title_en: &str,
        title_vi: &str,
        assistant_state: Option<&AssistantState>,
    ) -> ProjectFileResult {
        let Some(mut resolved) = self.resolve_path(file_path) else {
            return ProjectFileResult {
                ok: false,
                message: strings::core_project::EMPTY_SAVE_PATH.to_string(),
                ..Default::default()
            };
        };

        if resolved.extension().is_none() {
            let mut s = resolved.into_os_string();
            s.push(".json");
            resolved = PathBuf::from(s);
        }

        let mut data = Map::new();
        data.insert("version".into(), Value::from(1));
        data.insert(
            "meta_info".into(),
            Value::from("EtherEditor Project File"),
        );
        data.insert("timestamp".into(), Value::from(Local::now().to_rfc3339()));
        data.insert("game".into(), Value::from(game_id));
        data.insert("title_en".into(), Value::from(title_en));
        data.insert("title_vi".into(), Value::from(title_vi));
        data.insert("source".into(), Value::from(source_text));
        data.insert("target".into(), Value::from(target_text));

        if let Some(state) = assistant_state {
            if let Ok(val) = serde_json::to_value(state) {
                data.insert("assistant_state".into(), val);
            }
        }

        match serde_json::to_string(&Value::Object(data))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
            .and_then(|json| write_text_atomic(&resolved, &json))
        {
            Ok(()) => ProjectFileResult {
                ok: true,
                file_type: "project".to_string(),
                path: resolved,
                ..Default::default()
            },
            Err(e) => ProjectFileResult {
                ok: false,
                path: resolved,
                message: e.to_string(),
                ..Default::default()
            },
        }
    }

    pub fn list_all_save_files(&self) -> Vec<SaveFileInfo> {
        let Ok(entries) = fs::read_dir(&self.saves_dir) else {
            return Vec::new();
        };

        let mut collected: Vec<(std::time::SystemTime, SaveFileInfo)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.to_ascii_lowercase().ends_with(".tmp") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let modified = meta
                .modified()
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            let dt: DateTime<Local> = modified.into();
            let ext = path
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy().to_ascii_lowercase()))
                .unwrap_or_default();
            let icon_color = match ext.as_str() {
                ".json" => "#f59e0b",
                ".mediawiki" | ".wiki" => "#38bdf8",
                ".txt" => "#94a3b8",
                ".md" => "#a855f7",
                _ => "#38bdf8",
            };
            let len = meta.len();
            collected.push((
                modified,
                SaveFileInfo {
                    file_name,
                    full_path: path,
                    extension: ext,
                    size_bytes: len,
                    size_formatted: format_bytes(len),
                    modified_time: dt.format("%d/%m/%Y %H:%M").to_string(),
                    modified_short: dt.format("%d/%m %H:%M").to_string(),
                    icon_color: icon_color.to_string(),
                },
            ));
        }

        collected.sort_by(|a, b| b.0.cmp(&a.0));
        collected.into_iter().map(|(_, info)| info).collect()
    }

    pub fn rename_file(&self, old_path: &Path, new_name: &str) -> io::Result<PathBuf> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                strings::core_project::RENAME_EMPTY,
            ));
        }
        let parent = old_path.parent().unwrap_or(&self.saves_dir);
        let new_path = parent.join(trimmed);
        if new_path.exists()
            && !old_path
                .to_string_lossy()
                .eq_ignore_ascii_case(&new_path.to_string_lossy())
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                strings::core_project::RENAME_EXISTS,
            ));
        }
        fs::rename(old_path, &new_path)?;
        Ok(new_path)
    }

    pub fn delete_file(&self, path: &Path) -> io::Result<()> {
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn compute_storage_stats(&self) -> StorageStats {
        let mut stats = StorageStats::default();
        let ex = exe_dir();

        // 1. DB bytes: first existing candidate among the 4 paths (+ -wal and -shm)
        let db_candidates = [
            self.project_root.join("db").join("bot_data.db"),
            self.project_root.join("bot_data.db"),
            ex.join("db").join("bot_data.db"),
            ex.join("bot_data.db"),
        ];
        if let Some(db_path) = db_candidates.iter().find(|p| p.is_file()) {
            stats.db_bytes += file_len(db_path);
            let mut wal = db_path.as_os_str().to_os_string();
            wal.push("-wal");
            stats.db_bytes += file_len(Path::new(&wal));
            let mut shm = db_path.as_os_str().to_os_string();
            shm.push("-shm");
            stats.db_bytes += file_len(Path::new(&shm));
        }

        // 2. GameData JSONs (excluding versions.json)
        let gamedata_dir = self.project_root.join("gamedata");
        if let Ok(entries) = fs::read_dir(&gamedata_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if !name.ends_with(".json") || name == "versions.json" {
                    continue;
                }
                let len = file_len(&p);
                stats.text_map_bytes += len;
                if name.starts_with("hsr") {
                    stats.hsr_json_bytes += len;
                } else if name.starts_with("genshin") {
                    stats.gi_json_bytes += len;
                } else if name.starts_with("zzz") {
                    stats.zzz_json_bytes += len;
                }
            }
        }

        // 3. Cache / saves / user_data / server.log
        if let Ok(entries) = fs::read_dir(&self.saves_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    stats.cache_bytes += file_len(&p);
                }
            }
        }
        stats.cache_bytes += dir_size_recursive(&self.project_root.join("user_data"));
        stats.cache_bytes += file_len(&self.project_root.join("server.log"));

        stats.total_bytes = (stats.db_bytes + stats.text_map_bytes + stats.cache_bytes).max(1);
        stats
    }
}

fn file_len(p: &Path) -> u64 {
    fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn dir_size_recursive(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut sum = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            sum += dir_size_recursive(&p);
        } else if p.is_file() {
            sum += file_len(&p);
        }
    }
    sum
}
