use std::io;
use std::path::{Path, PathBuf};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};

use crate::paths::{read_text_strip_bom, write_text_atomic};
use crate::strings;

pub const DPAPI_PREFIX: &str = "dpapi:";

/// User preference for UI animations and spring motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum MotionPreference {
    #[default]
    System,
    Full,
    Reduced,
}

/// Exact `PascalCase` JSON schema compatible with legacy C# `app_settings.json`.
/// In memory, `bot_password` is always decrypted plaintext; on disk it is persisted with `dpapi:` via Windows DPAPI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AppSettingsConfig {
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_font_size")]
    pub font_size: String,
    #[serde(default = "default_line_height")]
    pub line_height: String,
    #[serde(default = "default_update_interval")]
    pub update_interval: String,
    #[serde(default = "default_true")]
    pub auto_scan_recent: bool,
    #[serde(default = "default_auto_save_interval")]
    pub auto_save_interval: String,
    #[serde(default = "default_true")]
    pub auto_save_on_type: bool,
    #[serde(default)]
    pub enable_discord_rpc: bool,
    #[serde(default)]
    pub prompt_save_on_exit_app: bool,
    #[serde(default)]
    pub bot_user: String,
    #[serde(default)]
    pub bot_password: String,
    #[serde(default = "default_ai_provider")]
    pub ai_provider: String,
    #[serde(default = "default_ai_base_url")]
    pub ai_base_url: String,
    #[serde(default = "default_ai_model")]
    pub ai_model: String,
    #[serde(default)]
    pub ai_api_key: String,
    #[serde(default)]
    pub ai_direct_overwrite: bool,
    #[serde(default)]
    pub ai_system_prompt: String,
    #[serde(default)]
    pub custom_batch_prompt: Option<String>,
    #[serde(default)]
    pub scanned_fonts: Vec<String>,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: f32,
    #[serde(default)]
    pub motion_preference: MotionPreference,
    #[serde(default)]
    pub onboarding_completed: bool,
    /// `None` = auto-detect weak hardware (≤4 logical CPUs or ≤6GB RAM).
    #[serde(default)]
    pub low_spec_mode: Option<bool>,
}

fn default_ui_scale() -> f32 {
    0.0
}

fn default_sidebar_width() -> f32 {
    320.0
}

fn default_font_family() -> String {
    "Google Sans Code".to_string()
}
fn default_font_size() -> String {
    strings::settings::OPT_FONT_SIZE_DEFAULT.to_string()
}
fn default_line_height() -> String {
    strings::settings::OPT_LINE_HEIGHT_DEFAULT.to_string()
}
fn default_update_interval() -> String {
    strings::settings::OPT_UPDATE_30M_DEFAULT.to_string()
}
fn default_auto_save_interval() -> String {
    strings::settings::OPT_AUTOSAVE_5M_DEFAULT.to_string()
}
fn default_true() -> bool {
    true
}
fn default_ai_provider() -> String {
    "gemini".to_string()
}
fn default_ai_base_url() -> String {
    "https://generativelanguage.googleapis.com/v1beta/openai".to_string()
}
fn default_ai_model() -> String {
    "gemini-3.8-flash".to_string()
}

impl Default for AppSettingsConfig {
    fn default() -> Self {
        Self {
            font_family: default_font_family(),
            font_size: default_font_size(),
            line_height: default_line_height(),
            update_interval: default_update_interval(),
            auto_scan_recent: true,
            auto_save_interval: default_auto_save_interval(),
            auto_save_on_type: true,
            enable_discord_rpc: false,
            prompt_save_on_exit_app: false,
            bot_user: String::new(),
            bot_password: String::new(),
            ai_provider: default_ai_provider(),
            ai_base_url: default_ai_base_url(),
            ai_model: default_ai_model(),
            ai_api_key: String::new(),
            ai_direct_overwrite: false,
            ai_system_prompt: String::new(),
            custom_batch_prompt: None,
            scanned_fonts: Vec::new(),
            ui_scale: default_ui_scale(),
            sidebar_width: default_sidebar_width(),
            motion_preference: MotionPreference::default(),
            onboarding_completed: false,
            low_spec_mode: None,
        }
    }
}

impl AppSettingsConfig {
    /// Returns true only for fresh installs that have not completed onboarding and have no existing data.
    pub fn should_run_onboarding(&self, has_installed_game: bool) -> bool {
        !self.onboarding_completed && !has_installed_game && self.bot_user.trim().is_empty()
    }
    pub fn effective_sidebar_width(&self) -> f32 {
        if self.sidebar_width.is_finite() && self.sidebar_width > 0.0 {
            self.sidebar_width.clamp(240.0, 460.0)
        } else {
            default_sidebar_width()
        }
    }

    pub fn effective_low_spec_mode(&self) -> bool {
        self.low_spec_mode
            .unwrap_or_else(|| detect_low_spec_hardware().0)
    }

    pub fn prefers_reduced_motion(&self) -> bool {
        if self.effective_low_spec_mode() {
            return true;
        }
        match self.motion_preference {
            MotionPreference::Full => false,
            MotionPreference::Reduced => true,
            MotionPreference::System => system_prefers_reduced_motion(),
        }
    }

    pub fn is_auto_ui_scale(&self) -> bool {
        !self.ui_scale.is_finite() || self.ui_scale <= 0.0
    }

    pub fn effective_ui_scale(&self) -> f32 {
        if self.is_auto_ui_scale() {
            0.0
        } else {
            self.ui_scale.clamp(0.75, 1.6)
        }
    }
}

impl AppSettingsConfig {
    pub fn settings_path(base_dir: &Path) -> PathBuf {
        base_dir.join("app_settings.json")
    }

    /// Loads `app_settings.json`, seamlessly decrypting `dpapi:` secrets OR accepting legacy plaintext `BotPassword`.
    pub fn load_from_dir(base_dir: &Path) -> Self {
        let path = Self::settings_path(base_dir);
        let Ok(raw) = read_text_strip_bom(&path) else {
            return Self::default();
        };
        let has_onboarding_key = serde_json::from_str::<serde_json::Value>(&raw)
            .ok()
            .and_then(|v| v.as_object().map(|m| m.contains_key("OnboardingCompleted")))
            .unwrap_or(false);
        let mut cfg: Self = serde_json::from_str(&raw).unwrap_or_default();
        // Existing settings file from an older version without OnboardingCompleted -> don't re-onboard.
        if !has_onboarding_key {
            cfg.onboarding_completed = true;
        }

        // Mirror legacy migration: "Segoe UI (Mặc định)" -> "JetBrains Mono"
        if cfg.font_family.contains("Segoe UI (Mặc định)") {
            cfg.font_family = "JetBrains Mono".to_string();
        }

        if let Some(encoded) = cfg.bot_password.strip_prefix(DPAPI_PREFIX) {
            cfg.bot_password = dpapi_decrypt_string(encoded).unwrap_or_default();
        }
        if let Some(encoded) = cfg.ai_api_key.strip_prefix(DPAPI_PREFIX) {
            cfg.ai_api_key = dpapi_decrypt_string(encoded).unwrap_or_default();
        }
        cfg
    }

    /// Atomically saves `app_settings.json`, encrypting non-empty secrets (`BotPassword`, `AiApiKey`) with Windows DPAPI (`dpapi:...`).
    pub fn save_to_dir(&self, base_dir: &Path) -> io::Result<()> {
        let mut on_disk = self.clone();
        if !on_disk.bot_password.is_empty() && !on_disk.bot_password.starts_with(DPAPI_PREFIX) {
            match dpapi_encrypt_string(&on_disk.bot_password) {
                Ok(enc) => on_disk.bot_password = format!("{DPAPI_PREFIX}{enc}"),
                Err(err) => return Err(err),
            }
        }
        if !on_disk.ai_api_key.is_empty() && !on_disk.ai_api_key.starts_with(DPAPI_PREFIX) {
            match dpapi_encrypt_string(&on_disk.ai_api_key) {
                Ok(enc) => on_disk.ai_api_key = format!("{DPAPI_PREFIX}{enc}"),
                Err(err) => return Err(err),
            }
        }
        let json = serde_json::to_string_pretty(&on_disk)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_text_atomic(&Self::settings_path(base_dir), &json)
    }

    pub fn clean_font_family(&self) -> &str {
        self.font_family
            .split('(')
            .next()
            .unwrap_or("JetBrains Mono")
            .trim()
    }

    pub fn font_size_px(&self) -> f32 {
        self.font_size
            .split('(')
            .next()
            .unwrap_or("")
            .trim()
            .parse::<f32>()
            .unwrap_or(14.0)
            .clamp(10.0, 32.0)
    }

    pub fn line_height_scale(&self) -> f32 {
        self.line_height
            .split('(')
            .next()
            .unwrap_or("")
            .trim()
            .parse::<f32>()
            .unwrap_or(1.6)
            .clamp(1.0, 2.5)
    }

    pub fn recent_changes_interval_secs(&self) -> u64 {
        parse_leading_minutes(&self.update_interval).unwrap_or(30) * 60
    }

    pub fn auto_save_interval_secs(&self) -> Option<u64> {
        if self
            .auto_save_interval
            .trim()
            .eq_ignore_ascii_case(strings::settings::OPT_AUTOSAVE_OFF)
        {
            return None;
        }
        Some(parse_leading_minutes(&self.auto_save_interval).unwrap_or(5) * 60)
    }

    pub fn validate_bot_credentials(&self) -> Result<(), String> {
        let user = self.bot_user.trim();
        let pass = self.bot_password.trim();
        if user.is_empty() || pass.is_empty() {
            return Err(strings::core_settings::ERR_BOT_EMPTY.to_string());
        }
        if user.contains(' ') {
            return Err(strings::core_settings::ERR_BOT_USER_SPACES.to_string());
        }
        if user.contains('@') {
            let parts: Vec<&str> = user.split('@').collect();
            if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
                return Err(strings::core_settings::ERR_BOT_USER_FORMAT.to_string());
            }
        }
        if pass.len() < 8 || pass.contains(' ') {
            return Err(strings::core_settings::ERR_BOT_PASS_INVALID.to_string());
        }
        Ok(())
    }
}

fn parse_leading_minutes(s: &str) -> Option<u64> {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok().filter(|&m| m > 0)
}

#[cfg(windows)]
pub fn dpapi_encrypt_string(plaintext: &str) -> io::Result<String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };

    let bytes = plaintext.as_bytes();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };

    // SAFETY: `in_blob` points to valid `bytes` for the duration of the Win32 call;
    // `out_blob.pbData` is allocated by Windows and freed via `LocalFree`.
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            null(),
            null(),
            null_mut(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }

    let encrypted = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let encoded = BASE64.encode(slice);
        LocalFree(out_blob.pbData as _);
        encoded
    };
    Ok(encrypted)
}

#[cfg(windows)]
pub fn dpapi_decrypt_string(encoded: &str) -> io::Result<String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };

    let mut cipher = BASE64
        .decode(encoded.trim())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };

    // SAFETY: `in_blob` points to `cipher`; `out_blob.pbData` is freed with `LocalFree`.
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            null_mut(),
            null(),
            null_mut(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }

    let plain = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let text = String::from_utf8(slice.to_vec())
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
        LocalFree(out_blob.pbData as _);
        text?
    };
    Ok(plain)
}

#[cfg(windows)]
pub fn detect_low_spec_hardware() -> (bool, usize, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let total_ram_mb = if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
        mem.ullTotalPhys / (1024 * 1024)
    } else {
        0
    };
    let is_low = logical_cpus <= 4 || (total_ram_mb > 0 && total_ram_mb <= 6_656);
    (is_low, logical_cpus, total_ram_mb)
}

#[cfg(not(windows))]
pub fn detect_low_spec_hardware() -> (bool, usize, u64) {
    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    (logical_cpus <= 4, logical_cpus, 0)
}

#[cfg(not(windows))]
pub fn dpapi_encrypt_string(plaintext: &str) -> io::Result<String> {
    Ok(BASE64.encode(plaintext.as_bytes()))
}

#[cfg(not(windows))]
pub fn dpapi_decrypt_string(encoded: &str) -> io::Result<String> {
    let bytes = BASE64
        .decode(encoded.trim())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Queries Windows `SPI_GETCLIENTAREAANIMATION` to detect if OS animations are disabled.
#[cfg(windows)]
pub fn system_prefers_reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled: i32 = 1;
    // SAFETY: `enabled` is a valid aligned `i32` (Win32 `BOOL`) out-parameter.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    if ok != 0 {
        enabled == 0
    } else {
        false
    }
}

#[cfg(not(windows))]
pub fn system_prefers_reduced_motion() -> bool {
    false
}
