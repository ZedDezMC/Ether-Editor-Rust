use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::paths::{read_text_strip_bom, write_text_atomic};
use crate::project::ProjectService;

/// Exact `PascalCase` JSON schema matching legacy C# `user_data/recent_files.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RecentFileRecord {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub path: String,
    #[serde(default, rename = "Type")]
    pub file_type: String,
    #[serde(default)]
    pub timestamp: f64,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub project: String,
    #[serde(default)]
    pub modified_time: String,
}

pub struct HistoryService {
    history_file_path: PathBuf,
}

impl HistoryService {
    pub fn new(project_root: &Path) -> Self {
        let user_data_dir = project_root.join("user_data");
        let _ = fs::create_dir_all(&user_data_dir);
        Self {
            history_file_path: user_data_dir.join("recent_files.json"),
        }
    }

    pub fn get_recent_files(&self) -> Vec<RecentFileRecord> {
        let Ok(raw) = read_text_strip_bom(&self.history_file_path) else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn add_entry(
        &self,
        project_id: &str,
        file_path: &str,
        file_name: &str,
        file_type: &str,
    ) -> io::Result<()> {
        let mut history = self.get_recent_files();
        history.retain(|x| !x.path.eq_ignore_ascii_case(file_path));

        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let now = Local::now();

        history.insert(
            0,
            RecentFileRecord {
                id: project_id.to_string(),
                file: file_name.to_string(),
                file_name: file_name.to_string(),
                path: file_path.to_string(),
                file_type: file_type.to_string(),
                timestamp: epoch,
                date: now.format("%d/%m/%Y %H:%M").to_string(),
                modified_time: now.format("%d/%m %H:%M").to_string(),
                project: project_id.to_string(),
            },
        );
        history.truncate(10);

        let json = serde_json::to_string(&history)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_text_atomic(&self.history_file_path, &json)
    }

    pub fn remove_entry(&self, file_path: &str) -> io::Result<()> {
        let mut history = self.get_recent_files();
        let before = history.len();
        history.retain(|x| !x.path.eq_ignore_ascii_case(file_path));
        if history.len() != before {
            let json = serde_json::to_string(&history)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            write_text_atomic(&self.history_file_path, &json)?;
        }
        Ok(())
    }

    /// Merges `saves/` files (newest first) with existing files from `recent_files.json`, deduplicated case-insensitively.
    pub fn merged_recent_files(&self, projects: &ProjectService) -> Vec<RecentFileRecord> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();

        for f in projects.list_all_save_files() {
            let full = f.full_path.to_string_lossy().to_string();
            let key = full.to_ascii_lowercase();
            if seen.insert(key) {
                let ext = f
                    .extension
                    .trim_start_matches('.')
                    .to_ascii_uppercase();
                out.push(RecentFileRecord {
                    id: "saves".to_string(),
                    file: f.file_name.clone(),
                    file_name: f.file_name,
                    path: full,
                    file_type: ext,
                    timestamp: 0.0,
                    date: f.modified_time,
                    modified_time: f.modified_short,
                    project: "saves".to_string(),
                });
            }
        }

        for item in self.get_recent_files() {
            if item.path.is_empty() || !Path::new(&item.path).exists() {
                continue;
            }
            if seen.insert(item.path.to_ascii_lowercase()) {
                out.push(item);
            }
        }

        out
    }
}
