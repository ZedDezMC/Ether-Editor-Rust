use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use chrono::Local;
use flate2::read::GzDecoder;
use regex::Regex;
use reqwest::Client;
use serde_json::{Map, Value};

use crate::database::DatabaseService;
use crate::paths::{read_text_strip_bom, resolve_project_root, write_text_atomic};
use crate::strings;

#[derive(Debug, Clone)]
pub struct GameFilePart {
    pub part_key: &'static str,
    pub en_repo_path: &'static str,
    pub en_dest_name: &'static str,
    pub vi_repo_path: &'static str,
    pub vi_dest_name: &'static str,
    pub merged_prefix: &'static str,
}

#[derive(Debug, Clone)]
pub struct GameRepoConfig {
    pub game_id: &'static str,
    pub display_name: &'static str,
    pub repo_url: &'static str,
    pub branch: &'static str,
    pub api_url: &'static str,
    pub files: &'static [GameFilePart],
}

const GENSHIN_PARTS: &[GameFilePart] = &[
    GameFilePart {
        part_key: "base",
        en_repo_path: "TextMap/TextMapEN.json",
        en_dest_name: "genshin_en.json",
        vi_repo_path: "TextMap/TextMapVI.json",
        vi_dest_name: "genshin_vi.json",
        merged_prefix: "genshin_base",
    },
    GameFilePart {
        part_key: "medium",
        en_repo_path: "TextMap/TextMap_MediumEN.json",
        en_dest_name: "genshin_medium_en.json",
        vi_repo_path: "TextMap/TextMap_MediumVI.json",
        vi_dest_name: "genshin_medium_vi.json",
        merged_prefix: "genshin_medium",
    },
];

const HSR_PARTS: &[GameFilePart] = &[
    GameFilePart {
        part_key: "base",
        en_repo_path: "TextMap/TextMapEN.json",
        en_dest_name: "hsr_en.json",
        vi_repo_path: "TextMap/TextMapVI.json",
        vi_dest_name: "hsr_vi.json",
        merged_prefix: "hsr_base",
    },
    GameFilePart {
        part_key: "main",
        en_repo_path: "TextMap/TextMapMainEN.json",
        en_dest_name: "hsr_main_en.json",
        vi_repo_path: "TextMap/TextMapMainVI.json",
        vi_dest_name: "hsr_main_vi.json",
        merged_prefix: "hsr_main",
    },
];

const ZZZ_PARTS: &[GameFilePart] = &[
    GameFilePart {
        part_key: "base",
        en_repo_path: "TextMap/TextMap_ENTemplateTb.json",
        en_dest_name: "zzz_en.json",
        vi_repo_path: "TextMap/TextMap_VITemplateTb.json",
        vi_dest_name: "zzz_vi.json",
        merged_prefix: "zzz_base",
    },
    GameFilePart {
        part_key: "login",
        en_repo_path: "TextMap/TextMap_Login_ENTemplateTb.json",
        en_dest_name: "zzz_login_en.json",
        vi_repo_path: "TextMap/TextMap_Login_VITemplateTb.json",
        vi_dest_name: "zzz_login_vi.json",
        merged_prefix: "zzz_login",
    },
    GameFilePart {
        part_key: "overwrite",
        en_repo_path: "TextMap/TextMap_ENOverwriteTemplateTb.json",
        en_dest_name: "zzz_overwrite_en.json",
        vi_repo_path: "TextMap/TextMap_VIOverwriteTemplateTb.json",
        vi_dest_name: "zzz_overwrite_vi.json",
        merged_prefix: "zzz_overwrite",
    },
];

pub const GAME_REPOS: &[GameRepoConfig] = &[
    GameRepoConfig {
        game_id: "genshin",
        display_name: "Genshin Impact",
        repo_url: "https://github.com/DimbreathBot/AnimeGameData.git",
        branch: "master",
        api_url: "https://api.github.com/repos/DimbreathBot/AnimeGameData/commits?per_page=1",
        files: GENSHIN_PARTS,
    },
    GameRepoConfig {
        game_id: "hsr",
        display_name: "Honkai: Star Rail",
        repo_url: "https://github.com/DimbreathBot/TurnBasedGameData.git",
        branch: "main",
        api_url: "https://api.github.com/repos/DimbreathBot/TurnBasedGameData/commits?per_page=1",
        files: HSR_PARTS,
    },
    GameRepoConfig {
        game_id: "zzz",
        display_name: "Zenless Zone Zero",
        repo_url: "https://git.mero.moe/dimbreath/ZenlessData.git",
        branch: "master",
        api_url: "https://git.mero.moe/api/v1/repos/dimbreath/ZenlessData/commits?limit=1",
        files: ZZZ_PARTS,
    },
];

pub fn get_game_repo(game_id: &str) -> Option<&'static GameRepoConfig> {
    let key = game_id.trim().to_ascii_lowercase();
    let norm = match key.as_str() {
        "gi" => "genshin",
        other => other,
    };
    GAME_REPOS.iter().find(|r| r.game_id == norm)
}

pub fn get_raw_url(repo_url: &str, branch: &str, file_path: &str) -> String {
    let base = repo_url.trim_end_matches('/').trim_end_matches(".git");
    if base.contains("gitlab.com") {
        format!("{base}/-/raw/{branch}/{file_path}")
    } else if base.contains("git.mero.moe") {
        format!("{base}/raw/branch/{branch}/{file_path}")
    } else if base.contains("github.com") {
        let raw_base = base.replace("https://github.com/", "https://raw.githubusercontent.com/");
        format!("{raw_base}/{branch}/{file_path}")
    } else {
        format!("{base}/raw/{branch}/{file_path}")
    }
}

pub struct DownloadService {
    project_root: PathBuf,
    gamedata_dir: PathBuf,
    client: Client,
}

impl DownloadService {
    pub fn new(project_root: &Path) -> Self {
        let root = resolve_project_root(Some(project_root));
        let gamedata_dir = root.join("gamedata");
        let _ = fs::create_dir_all(&gamedata_dir);
        let client = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            project_root: root,
            gamedata_dir,
            client,
        }
    }

    pub fn gamedata_dir(&self) -> &Path {
        &self.gamedata_dir
    }

    pub fn versions_path(&self) -> PathBuf {
        self.gamedata_dir.join("versions.json")
    }

    pub fn load_versions(&self) -> BTreeMap<String, String> {
        let Ok(raw) = read_text_strip_bom(&self.versions_path()) else {
            return BTreeMap::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_versions(&self, map: &BTreeMap<String, String>) -> io::Result<()> {
        let json = serde_json::to_string(map)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_text_atomic(&self.versions_path(), &json)
    }

    pub fn get_game_version(&self, game_id: &str, fallback: &str) -> String {
        let versions = self.load_versions();
        let key = game_id.trim().to_ascii_lowercase();
        if let Some(v) = versions.get(&key).filter(|s| !s.trim().is_empty()) {
            return v.clone();
        }
        if !fallback.is_empty() {
            return fallback.to_string();
        }
        match key.as_str() {
            "hsr" => "v3.0".to_string(),
            "genshin" | "gi" => "v5.4".to_string(),
            "zzz" => "v1.5".to_string(),
            _ => "v1.0".to_string(),
        }
    }

    pub fn save_game_version(&self, game_id: &str, version: &str) -> io::Result<()> {
        let mut versions = self.load_versions();
        let key = game_id.trim().to_ascii_lowercase();
        versions.insert(key.clone(), version.to_string());
        versions.remove(&format!("{key}_detected"));
        self.save_versions(&versions)
    }

    pub fn set_detected_update(&self, game_id: &str, detected_version: &str) -> io::Result<()> {
        let mut versions = self.load_versions();
        let key = game_id.trim().to_ascii_lowercase();
        if !detected_version.trim().is_empty() {
            versions.insert(format!("{key}_detected"), detected_version.to_string());
        }
        versions.insert(
            format!("{key}_last_check"),
            Local::now().format("%Y-%m-%d").to_string(),
        );
        self.save_versions(&versions)
    }

    /// Checks Dimbreath repo latest commit message for `(\d+\.\d+)` -> `"vX.Y"`.
    pub async fn check_git_latest_version(&self, game_id: &str) -> String {
        let Some(cfg) = get_game_repo(game_id) else {
            return String::new();
        };
        let Ok(resp) = self
            .client
            .get(cfg.api_url)
            .header("User-Agent", "Mozilla/5.0 EtherEditor/2.0")
            .send()
            .await
        else {
            return String::new();
        };
        if !resp.status().is_success() {
            return String::new();
        }
        let Ok(Value::Array(arr)) = resp.json::<Value>().await else {
            return String::new();
        };
        let Some(Value::Object(first)) = arr.first() else {
            return String::new();
        };
        let msg = first
            .get("title")
            .and_then(|v| v.as_str())
            .or_else(|| {
                first
                    .get("commit")
                    .and_then(|c| c.get("message"))
                    .and_then(|m| m.as_str())
            })
            .unwrap_or("");

        static RX_VER: OnceLock<Regex> = OnceLock::new();
        let rx = RX_VER.get_or_init(|| Regex::new(r"(\d+\.\d+)").unwrap());
        rx.captures(msg)
            .and_then(|c| c.get(1))
            .map(|m| format!("v{}", m.as_str()))
            .unwrap_or_default()
    }

    /// Full download -> decompress -> merge -> SQLite ingest -> temp cleanup pipeline.
    pub async fn download_and_import_game<F>(
        &self,
        game_id: &str,
        db: &DatabaseService,
        cancel: &AtomicBool,
        mut on_progress: F,
    ) -> Result<usize, String>
    where
        F: FnMut(&str, i32),
    {
        let cfg = get_game_repo(game_id)
            .ok_or_else(|| strings::fmt(strings::core_download::UNSUPPORTED_GAME, &[("game", game_id)]))?;

        let mut download_plan: Vec<(String, PathBuf)> = Vec::new();
        for part in cfg.files {
            download_plan.push((
                get_raw_url(cfg.repo_url, cfg.branch, part.en_repo_path),
                self.gamedata_dir.join(part.en_dest_name),
            ));
            download_plan.push((
                get_raw_url(cfg.repo_url, cfg.branch, part.vi_repo_path),
                self.gamedata_dir.join(part.vi_dest_name),
            ));
        }

        let total_files = download_plan.len().max(1);
        for (idx, (url, dest)) in download_plan.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                self.cleanup_temp_files(cfg);
                return Err(strings::core_download::CANCELLED.to_string());
            }
            let file_idx = idx + 1;
            self.download_single_file(url, dest, file_idx, total_files, cancel, &mut on_progress)
                .await?;
        }

        if cancel.load(Ordering::Relaxed) {
            self.cleanup_temp_files(cfg);
            return Err(strings::core_download::CANCELLED.to_string());
        }

        // Stage 2: Merge multi-file parts (75%)
        on_progress(
            &strings::fmt(strings::core_download::MERGING_TEXTMAP, &[("name", cfg.display_name)]),
            75,
        );
        let merged_path = self.merge_multi_file_parts(cfg)?;

        if cancel.load(Ordering::Relaxed) {
            let _ = fs::remove_file(&merged_path);
            self.cleanup_temp_files(cfg);
            return Err(strings::core_download::CANCELLED.to_string());
        }

        // Stage 3: SQLite ingestion (88%..99%)
        on_progress(strings::core_download::IMPORTING_SQLITE, 88);
        db.create_tables().map_err(|e| e.to_string())?;
        db.populate_games_table().map_err(|e| e.to_string())?;
        let inserted = db
            .populate_game_data_from_json(Some(cfg.game_id), |msg, pct| {
                let mapped = 88 + ((pct.clamp(0, 100) as f32) * 0.11) as i32;
                on_progress(msg, mapped);
            })
            .map_err(|e| e.to_string())?;

        // Stage 4: Save version & cleanup temp files (100%)
        let current_ver = self.get_game_version(cfg.game_id, "");
        let _ = self.save_game_version(cfg.game_id, &current_ver);
        let _ = fs::remove_file(&merged_path);
        self.cleanup_temp_files(cfg);
        let inserted_s = inserted.to_string();
        on_progress(
            &strings::fmt(strings::core_download::IMPORT_DONE, &[("count", &inserted_s)]),
            100,
        );
        Ok(inserted)
    }

    async fn download_single_file<F>(
        &self,
        url: &str,
        dest: &Path,
        file_idx: usize,
        total_files: usize,
        cancel: &AtomicBool,
        on_progress: &mut F,
    ) -> Result<(), String>
    where
        F: FnMut(&str, i32),
    {
        let mut tmp_os = dest.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp_path = PathBuf::from(tmp_os);
        let file_name = dest
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file.json".to_string());

        let mut last_err = String::new();
        for attempt in 1..=2 {
            if cancel.load(Ordering::Relaxed) {
                let _ = fs::remove_file(&tmp_path);
                return Err(strings::core_download::CANCELLED.to_string());
            }

            let resp = match self
                .client
                .get(url)
                .header("User-Agent", "Mozilla/5.0 EtherEditor/2.0")
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    let st = r.status().to_string();
                    last_err = strings::fmt(
                        strings::core_download::HTTP_ERROR,
                        &[("status", &st), ("file", &file_name)],
                    );
                    if attempt < 2 {
                        tokio::time::sleep(Duration::from_millis(800)).await;
                    }
                    continue;
                }
                Err(e) => {
                    let es = e.to_string();
                    last_err = strings::fmt(
                        strings::core_download::NETWORK_ERROR,
                        &[("file", &file_name), ("err", &es)],
                    );
                    if attempt < 2 {
                        tokio::time::sleep(Duration::from_millis(800)).await;
                    }
                    continue;
                }
            };

            let total_bytes = resp.content_length();
            let mut file = File::create(&tmp_path).map_err(|e| e.to_string())?;
            let mut downloaded: u64 = 0;
            let mut last_report = Instant::now();
            let mut resp = resp;

            let mut failed = false;
            while let Some(chunk) = match resp.chunk().await {
                Ok(c) => c,
                Err(e) => {
                    let es = e.to_string();
                    last_err = strings::fmt(
                        strings::core_download::STREAM_ERROR,
                        &[("file", &file_name), ("err", &es)],
                    );
                    failed = true;
                    None
                }
            } {
                if cancel.load(Ordering::Relaxed) {
                    drop(file);
                    let _ = fs::remove_file(&tmp_path);
                    return Err(strings::core_download::CANCELLED.to_string());
                }
                file.write_all(&chunk).map_err(|e| e.to_string())?;
                downloaded += chunk.len() as u64;

                if last_report.elapsed() >= Duration::from_millis(120) {
                    let file_pct = match total_bytes {
                        Some(tot) if tot > 0 => (downloaded as f64 / tot as f64).min(1.0),
                        _ => (downloaded as f64 / (40.0 * 1024.0 * 1024.0)).min(0.95),
                    };
                    let overall =
                        (((file_idx - 1) as f64 + file_pct) / total_files as f64 * 72.0) as i32;
                    let idx_s = file_idx.to_string();
                    let tot_s = total_files.to_string();
                    on_progress(
                        &strings::fmt(
                            strings::core_download::DOWNLOADING_FILE,
                            &[("file", &file_name), ("idx", &idx_s), ("total", &tot_s)],
                        ),
                        overall,
                    );
                    last_report = Instant::now();
                }
            }
            drop(file);

            if failed {
                let _ = fs::remove_file(&tmp_path);
                if attempt < 2 {
                    tokio::time::sleep(Duration::from_millis(800)).await;
                }
                continue;
            }

            if dest.exists() {
                let _ = fs::remove_file(dest);
            }
            fs::rename(&tmp_path, dest).map_err(|e| e.to_string())?;
            check_and_decompress_gzip(dest).map_err(|e| e.to_string())?;
            return Ok(());
        }

        Err(last_err)
    }

    pub fn merge_multi_file_parts(&self, cfg: &GameRepoConfig) -> Result<PathBuf, String> {
        let merged_path = self.gamedata_dir.join(format!("{}.json", cfg.game_id));
        let mut master = Map::new();

        for part in cfg.files {
            let en_path = self.gamedata_dir.join(part.en_dest_name);
            let vi_path = self.gamedata_dir.join(part.vi_dest_name);
            if !en_path.is_file() || !vi_path.is_file() {
                continue;
            }
            let en_raw = read_text_strip_bom(&en_path).map_err(|e| e.to_string())?;
            let vi_raw = read_text_strip_bom(&vi_path).map_err(|e| e.to_string())?;
            let Value::Object(en_dict) = serde_json::from_str(&en_raw).map_err(|e| e.to_string())?
            else {
                continue;
            };
            let Value::Object(vi_dict) = serde_json::from_str(&vi_raw).map_err(|e| e.to_string())?
            else {
                continue;
            };

            for (item_id, en_val) in en_dict {
                if master.contains_key(&item_id) {
                    continue; // First-part-wins parity
                }
                let raw_en = convert_item_to_string(&en_val);
                let raw_vi = vi_dict
                    .get(&item_id)
                    .map(convert_item_to_string)
                    .unwrap_or_else(|| raw_en.clone());
                let mut entry = Map::new();
                entry.insert("name_en".into(), Value::String(raw_en));
                entry.insert("name_vi".into(), Value::String(raw_vi));
                master.insert(item_id, Value::Object(entry));
            }
        }

        let json = serde_json::to_string(&Value::Object(master)).map_err(|e| e.to_string())?;
        write_text_atomic(&merged_path, &json).map_err(|e| e.to_string())?;
        Ok(merged_path)
    }

    pub fn cleanup_temp_files(&self, cfg: &GameRepoConfig) {
        for part in cfg.files {
            let _ = fs::remove_file(self.gamedata_dir.join(part.en_dest_name));
            let _ = fs::remove_file(self.gamedata_dir.join(part.vi_dest_name));
        }
    }

    pub fn delete_game_files(&self, game_id: &str) {
        let prefix = game_id.trim().to_ascii_lowercase();
        if let Ok(entries) = fs::read_dir(&self.gamedata_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with(&prefix) && name.ends_with(".json") && name != "versions.json" {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }

    pub fn project_root(&self) -> &Path {
        &self.project_root
    }
}

pub fn check_and_decompress_gzip(path: &Path) -> io::Result<()> {
    let mut f = File::open(path)?;
    let mut header = [0u8; 2];
    let n = f.read(&mut header)?;
    drop(f);
    if n < 2 || header != [0x1F, 0x8B] {
        return Ok(());
    }

    let mut decomp_os = path.as_os_str().to_os_string();
    decomp_os.push(".decomp");
    let decomp_path = PathBuf::from(decomp_os);

    let src = File::open(path)?;
    let mut decoder = GzDecoder::new(src);
    let mut out = File::create(&decomp_path)?;
    io::copy(&mut decoder, &mut out)?;
    drop(out);

    fs::remove_file(path)?;
    fs::rename(&decomp_path, path)?;
    Ok(())
}

pub fn convert_item_to_string(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Object(map) => {
            if let Some(t) = map.get("Text").and_then(|v| v.as_str()) {
                t.to_string()
            } else if let Some(n) = map.get("Name").and_then(|v| v.as_str()) {
                n.to_string()
            } else {
                val.to_string()
            }
        }
        other => other.to_string(),
    }
}

/// Compares version strings like `"v4.7"` > `"v4.6"`.
pub fn is_version_newer(latest: &str, local: &str) -> bool {
    let a = latest.trim().trim_start_matches(['v', 'V']);
    let b = local.trim().trim_start_matches(['v', 'V']);
    if a.is_empty() || b.is_empty() || a == "---" || b == "---" {
        return false;
    }
    match (parse_ver_parts(a), parse_ver_parts(b)) {
        (Some(va), Some(vb)) => va > vb,
        _ => !a.eq_ignore_ascii_case(b),
    }
}

pub fn parse_ver_parts(s: &str) -> Option<Vec<u32>> {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.is_empty() {
        return None;
    }
    let mut nums = Vec::with_capacity(parts.len());
    for p in parts {
        nums.push(p.parse::<u32>().ok()?);
    }
    while nums.len() < 4 {
        nums.push(0);
    }
    Some(nums)
}
