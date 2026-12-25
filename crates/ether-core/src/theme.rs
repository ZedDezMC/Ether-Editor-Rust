use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::{read_text_strip_bom, write_text_atomic};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppTheme {
    #[default]
    Dark,
    Light,
}

impl AppTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            AppTheme::Dark => "dark",
            AppTheme::Light => "light",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            AppTheme::Dark => AppTheme::Light,
            AppTheme::Light => AppTheme::Dark,
        }
    }
}

pub struct ThemeStore {
    config_path: PathBuf,
}

impl ThemeStore {
    pub fn new(base_dir: &Path) -> Self {
        let data_dir = base_dir.join("data");
        let _ = fs::create_dir_all(&data_dir);
        Self {
            config_path: data_dir.join("theme.txt"),
        }
    }

    pub fn load(&self) -> AppTheme {
        match read_text_strip_bom(&self.config_path) {
            Ok(s) if s.trim().eq_ignore_ascii_case("light") => AppTheme::Light,
            _ => AppTheme::Dark,
        }
    }

    pub fn save(&self, theme: AppTheme) -> io::Result<()> {
        write_text_atomic(&self.config_path, theme.as_str())
    }
}
