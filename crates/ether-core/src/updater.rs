use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Client;
use serde_json::Value;

use crate::download::is_version_newer;
use crate::strings;

pub const DEFAULT_GITHUB_REPO: &str = "ZedDezMC/Ether-Editor-Rust";
pub const RELEASES_FALLBACK_URL: &str = "https://github.com/ZedDezMC/Ether-Editor-Rust/releases";
pub const WEBVIEW2_BOOTSTRAPPER_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
pub const WEBVIEW2_DOWNLOAD_PAGE_URL: &str =
    "https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section";

#[derive(Debug, Clone)]
pub struct ReleaseCheckResult {
    pub current_version: String,
    pub latest_tag: String,
    pub html_url: String,
    pub zip_download_url: Option<String>,
    pub has_newer: bool,
}

/// Queries GitHub Releases `/latest` and finds a `.zip` package for pure-Rust auto-update.
pub async fn check_latest_release(
    github_repo: &str,
    current_version: &str,
) -> Result<ReleaseCheckResult, String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        github_repo.trim_matches('/')
    );
    let resp = client
        .get(&url)
        .header("User-Agent", "EtherEditor")
        .send()
        .await
        .map_err(|e| strings::fmt(strings::core_updater::CHECK_FAILED, &[("err", &e.to_string())]))?;

    if !resp.status().is_success() {
        let st = resp.status().to_string();
        return Err(strings::fmt(strings::core_updater::HTTP_ERROR, &[("status", &st)]));
    }

    let json: Value = resp
        .json()
        .await
        .map_err(|e| strings::fmt(strings::core_updater::JSON_ERROR, &[("err", &e.to_string())]))?;

    let latest_tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let html_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(RELEASES_FALLBACK_URL)
        .to_string();

    let zip_download_url = json
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|assets| {
            assets.iter().find_map(|asset| {
                let dl = asset.get("browser_download_url")?.as_str()?;
                if dl.to_ascii_lowercase().ends_with(".zip") {
                    Some(dl.to_string())
                } else {
                    None
                }
            })
        });

    let has_newer = is_version_newer(&latest_tag, current_version);

    Ok(ReleaseCheckResult {
        current_version: current_version.to_string(),
        latest_tag,
        html_url,
        zip_download_url,
        has_newer,
    })
}

/// Pure-Rust zip download + safe extract + Windows running-exe `.old` swap (zero `.bat` / WinRAR).
pub async fn download_and_apply_zip_update(
    zip_url: &str,
    target_dir: &Path,
    running_exe: Option<&Path>,
) -> Result<Vec<PathBuf>, String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| e.to_string())?;

    let bytes = client
        .get(zip_url)
        .header("User-Agent", "EtherEditor")
        .send()
        .await
        .map_err(|e| strings::fmt(strings::core_updater::DOWNLOAD_ERROR, &[("err", &e.to_string())]))?
        .error_for_status()
        .map_err(|e| strings::fmt(strings::core_updater::DOWNLOAD_STATUS_ERROR, &[("err", &e.to_string())]))?
        .bytes()
        .await
        .map_err(|e| strings::fmt(strings::core_updater::READ_BYTES_ERROR, &[("err", &e.to_string())]))?;

    extract_zip_bytes_with_exe_swap(&bytes, target_dir, running_exe).map_err(|e| e.to_string())
}

/// Extracts a ZIP archive into `target_dir` preventing Zip-Slip; renames `running_exe` to `.old` before replacing it.
pub fn extract_zip_bytes_with_exe_swap(
    zip_bytes: &[u8],
    target_dir: &Path,
    running_exe: Option<&Path>,
) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(target_dir)?;
    let canon_root = fs::canonicalize(target_dir)?;
    let cursor = io::Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let mut extracted = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let Some(rel_path) = entry.enclosed_name() else {
            continue;
        };
        let dest = canon_root.join(&rel_path);
        if !dest.starts_with(&canon_root) {
            continue; // Zip-Slip guard
        }

        if entry.is_dir() {
            fs::create_dir_all(&dest)?;
            continue;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }

        // Windows allows renaming a currently running `.exe` so the updated `.exe` can be written in place.
        if let Some(exe) = running_exe {
            if dest
                .file_name()
                .zip(exe.file_name())
                .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
                && dest.exists()
            {
                let mut old_os = dest.as_os_str().to_os_string();
                old_os.push(".old");
                let old_path = PathBuf::from(old_os);
                let _ = fs::remove_file(&old_path);
                fs::rename(&dest, &old_path)?;
            }
        }

        let mut out = File::create(&dest)?;
        io::copy(&mut entry, &mut out)?;
        extracted.push(dest);
    }
    Ok(extracted)
}

/// Cleans up any leftover `<exe>.old` binary from a prior self-update on startup.
pub fn cleanup_previous_update_backup(running_exe: &Path) {
    let mut old_os = running_exe.as_os_str().to_os_string();
    old_os.push(".old");
    let old_path = PathBuf::from(old_os);
    if old_path.is_file() {
        let _ = fs::remove_file(old_path);
    }
}

/// Downloads Microsoft's official WebView2 Evergreen Bootstrapper to the system temp folder.
pub async fn download_webview2_bootstrapper() -> Result<PathBuf, String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(WEBVIEW2_BOOTSTRAPPER_URL)
        .header("User-Agent", "EtherEditor")
        .send()
        .await
        .map_err(|e| strings::fmt(strings::onboarding::WV2_DOWNLOAD_FAILED, &[("err", &e.to_string())]))?;
    if !resp.status().is_success() {
        let st = resp.status().to_string();
        return Err(strings::fmt(
            strings::onboarding::WV2_DOWNLOAD_FAILED,
            &[("err", &st)],
        ));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| strings::fmt(strings::onboarding::WV2_DOWNLOAD_FAILED, &[("err", &e.to_string())]))?;
    // Sanity-check PE/MZ header before writing an executable to temp.
    if bytes.len() < 1024 || !bytes.starts_with(b"MZ") {
        return Err(strings::onboarding::WV2_INVALID_BINARY.to_string());
    }
    let dest = std::env::temp_dir().join("MicrosoftEdgeWebView2Setup.exe");
    fs::write(&dest, &bytes)
        .map_err(|e| strings::fmt(strings::onboarding::WV2_DOWNLOAD_FAILED, &[("err", &e.to_string())]))?;
    Ok(dest)
}
