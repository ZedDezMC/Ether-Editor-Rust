use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

use crate::paths::{read_text_strip_bom, write_text_atomic};
use crate::strings;

/// Exact `snake_case` schema shared between `saves/*.json` (`assistant_state`) and `tabs_session.json` (`AssistantState`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AssistantState {
    #[serde(default)]
    pub wikilink_map: HashMap<String, String>,
    #[serde(default)]
    pub wikilink_reverse_map: HashMap<String, String>,
    #[serde(default)]
    pub wikilink_replaced: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_wikilink: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_infobox: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_template: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_interwiki: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_prose: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_auto: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_global: Option<String>,
    #[serde(default)]
    pub infobox_drafts: HashMap<String, String>,
    #[serde(default)]
    pub infobox_originals: HashMap<String, String>,
    #[serde(default)]
    pub infobox_applied: Vec<String>,
    #[serde(default)]
    pub template_drafts: HashMap<String, String>,
    #[serde(default)]
    pub template_originals: HashMap<String, String>,
    #[serde(default)]
    pub template_applied: Vec<String>,
    #[serde(default)]
    pub ref_drafts: HashMap<String, String>,
    #[serde(default)]
    pub ref_originals: HashMap<String, String>,
    #[serde(default)]
    pub ref_applied: Vec<String>,
    #[serde(default)]
    pub prose_drafts: HashMap<String, String>,
    #[serde(default)]
    pub prose_originals: HashMap<String, String>,
    #[serde(default)]
    pub prose_applied: Vec<i32>,
    #[serde(default)]
    pub auto_drafts: HashMap<String, String>,
    #[serde(default)]
    pub auto_originals: HashMap<String, String>,
    #[serde(default)]
    pub auto_applied: Vec<i32>,
    #[serde(default)]
    pub interwiki_drafts: HashMap<String, String>,
    #[serde(default)]
    pub interwiki_applied: Vec<String>,
    #[serde(default)]
    pub has_run_auto_lookup: bool,
    #[serde(default)]
    pub lookup_flags: Vec<LookupFlag>,
    #[serde(default = "default_neg_one")]
    pub active_lookup_flag_index: i32,
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

fn default_neg_one() -> i32 {
    -1
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LookupFlag {
    #[serde(default)]
    pub phrase: String,
    #[serde(default)]
    pub is_done: bool,
    #[serde(default)]
    pub lines: Vec<i32>,
}

/// Exact `PascalCase` schema for `tabs_session.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TabSessionContainer {
    #[serde(default = "default_one")]
    pub active_tab_id: i32,
    #[serde(default = "default_one")]
    pub tab_counter: i32,
    #[serde(default)]
    pub current_file_path: Option<String>,
    #[serde(default)]
    pub current_game: Option<String>,
    #[serde(default)]
    pub title_en: String,
    #[serde(default)]
    pub title_vi: String,
    #[serde(default)]
    pub last_saved_time: String,
    #[serde(default)]
    pub is_preview_active: bool,
    #[serde(default)]
    pub last_parsed_html: Option<String>,
    #[serde(default)]
    pub last_parsed_wikitext: Option<String>,
    #[serde(default)]
    pub last_parsed_game: Option<String>,
    #[serde(default)]
    pub preview_article_title: Option<String>,
    #[serde(default)]
    pub preview_article_meta: Option<String>,
    #[serde(default)]
    pub article_queue: Vec<String>,
    #[serde(default = "default_neg_one")]
    pub current_queue_index: i32,
    #[serde(default)]
    pub tabs: Vec<TabSessionItem>,
}

fn default_one() -> i32 {
    1
}

impl Default for TabSessionContainer {
    fn default() -> Self {
        Self {
            active_tab_id: 1,
            tab_counter: 1,
            current_file_path: None,
            current_game: Some("hsr".to_string()),
            title_en: String::new(),
            title_vi: String::new(),
            last_saved_time: String::new(),
            is_preview_active: false,
            last_parsed_html: None,
            last_parsed_wikitext: None,
            last_parsed_game: None,
            preview_article_title: None,
            preview_article_meta: None,
            article_queue: Vec::new(),
            current_queue_index: -1,
            tabs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TabSessionItem {
    #[serde(default)]
    pub id: i32,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub title_vi: Option<String>,
    #[serde(default)]
    pub title_en: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub source_content: Option<String>,
    #[serde(default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub preview_html: Option<String>,
    #[serde(default)]
    pub last_parsed_wikitext: Option<String>,
    #[serde(default)]
    pub last_parsed_game: Option<String>,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_preview_active: bool,
    #[serde(default)]
    pub assistant_state: Option<AssistantState>,
}

impl TabSessionContainer {
    pub fn session_path(base_dir: &Path) -> PathBuf {
        base_dir.join("tabs_session.json")
    }

    pub fn load_from_dir(base_dir: &Path) -> Option<Self> {
        let raw = read_text_strip_bom(&Self::session_path(base_dir)).ok()?;
        let mut session: Self = serde_json::from_str(&raw).ok()?;
        session.tab_counter = session.tab_counter.max(1);
        for tab in &mut session.tabs {
            tab.is_preview_active = false;
            if let Some(ref fp) = tab.file_path {
                if !fp.is_empty() && !Path::new(fp).exists() {
                    tab.file_path = Some(String::new());
                    if tab
                        .title
                        .as_deref()
                        .is_some_and(|t| t.to_ascii_lowercase().ends_with(".json"))
                    {
                        let id_s = tab.id.to_string();
                        tab.title = Some(strings::fmt(
                            strings::app::UNTITLED_MISSING_FILE,
                            &[("id", &id_s)],
                        ));
                    }
                }
            }
        }
        Some(session)
    }

    pub fn save_to_dir(&self, base_dir: &Path) -> io::Result<()> {
        let json = serde_json::to_string(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_text_atomic(&Self::session_path(base_dir), &json)
    }
}

/// Computes preview cache key matching C# MD5 `(game, wikitext)`.
pub fn preview_cache_key(game: &str, wikitext: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(game.trim().to_ascii_lowercase().as_bytes());
    hasher.update(b"::");
    hasher.update(wikitext.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}
