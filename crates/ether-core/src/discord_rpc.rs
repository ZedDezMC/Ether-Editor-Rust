use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::strings;

pub const APPLICATION_ID: &str = "1558495991273889884";
pub const GITHUB_REPO_URL: &str = "https://github.com/ZedDezMC/Ether-Editor-Rust";

#[derive(Debug, Clone)]
pub struct DiscordPresenceState {
    pub details: String,
    pub state: String,
    pub large_image: String,
    pub large_text: String,
    pub small_image: Option<String>,
    pub small_text: Option<String>,
}

impl Default for DiscordPresenceState {
    fn default() -> Self {
        Self {
            details: strings::core_discord::DEFAULT_DETAILS.to_string(),
            state: strings::core_discord::DEFAULT_STATE.to_string(),
            large_image: "2".to_string(),
            large_text: format!("{} {}", strings::app::NAME, strings::app::VERSION_BADGE),
            small_image: Some("logo".to_string()),
            small_text: Some(strings::app::NAME.to_string()),
        }
    }
}

struct Inner {
    enabled: bool,
    pipe: Option<std::fs::File>,
    presence: DiscordPresenceState,
    start_timestamp: i64,
    nonce_counter: u64,
}

#[derive(Clone)]
pub struct DiscordRpcService {
    inner: Arc<Mutex<Inner>>,
}

impl Default for DiscordRpcService {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordRpcService {
    pub fn new() -> Self {
        let start = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Self {
            inner: Arc::new(Mutex::new(Inner {
                enabled: false,
                pipe: None,
                presence: DiscordPresenceState::default(),
                start_timestamp: start,
                nonce_counter: 1,
            })),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).enabled
    }

    pub fn set_enabled(&self, enabled: bool) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.enabled == enabled {
            return;
        }
        inner.enabled = enabled;
        if !enabled {
            let _ = send_empty_activity(&mut inner);
            inner.pipe = None;
        } else {
            let _ = try_connect_and_send(&mut inner);
        }
    }

    pub fn set_home_presence(&self, is_idle: bool) {
        let details = if is_idle {
            strings::core_discord::IDLE
        } else {
            strings::core_discord::HOME
        };
        self.update_presence(DiscordPresenceState {
            details: details.to_string(),
            state: format!("{} {}", strings::app::NAME, strings::app::VERSION_BADGE),
            large_image: "2".to_string(),
            large_text: strings::app::NAME.to_string(),
            small_image: Some("logo".to_string()),
            small_text: Some(strings::app::NAME.to_string()),
        });
    }

    pub fn set_translating_presence(
        &self,
        game_name: &str,
        article_title: Option<&str>,
        mode: Option<&str>,
        is_idle: bool,
    ) {
        let status = if is_idle {
            strings::core_discord::IDLE
        } else {
            mode.filter(|m| !m.is_empty())
                .unwrap_or(strings::core_discord::MODE_EDITING)
        };
        let g_name = if game_name.trim().is_empty() {
            strings::common::GAME_HSR_FULL
        } else {
            game_name
        };
        let details = format!("{status} - {g_name}");

        let base_title = article_title
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .unwrap_or(strings::app::UNTITLED_SHORT);
        let state = if base_title.to_ascii_lowercase().ends_with(".json") {
            base_title.to_string()
        } else {
            format!("{base_title}.json")
        };

        let lower = g_name.to_lowercase();
        let (large_key, large_text) = if lower.contains("zenless") || lower.contains("zzz") {
            ("1", "Zenless Zone Zero")
        } else if lower.contains("genshin") || lower == "gi" {
            ("3", "Genshin Impact")
        } else {
            ("2", "Honkai: Star Rail")
        };

        self.update_presence(DiscordPresenceState {
            details,
            state,
            large_image: large_key.to_string(),
            large_text: large_text.to_string(),
            small_image: Some("logo".to_string()),
            small_text: Some("Ether Editor".to_string()),
        });
    }

    pub fn update_presence(&self, presence: DiscordPresenceState) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.presence = presence;
        if inner.enabled {
            if inner.pipe.is_none() {
                let _ = try_connect_and_send(&mut inner);
            } else if send_activity(&mut inner).is_err() {
                inner.pipe = None;
            }
        }
    }

    /// Periodic tick (call every ~5s from app timer to auto-reconnect when Discord opens).
    pub fn tick_reconnect(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if inner.enabled && inner.pipe.is_none() {
            let _ = try_connect_and_send(&mut inner);
        }
    }

    pub fn shutdown(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let _ = send_empty_activity(&mut inner);
        inner.pipe = None;
        inner.enabled = false;
    }
}

fn try_connect_and_send(inner: &mut Inner) -> std::io::Result<()> {
    for i in 0..10 {
        for prefix in ["discord-ipc-", "discord-rpc-"] {
            let path = format!(r"\\.\pipe\{prefix}{i}");
            let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&path) else {
                continue;
            };
            let handshake = json!({
                "v": 1,
                "client_id": APPLICATION_ID,
            })
            .to_string();
            if write_packet(&mut file, 0, &handshake).is_err() {
                continue;
            }
            if let Ok((_, resp)) = read_packet(&mut file) {
                if resp.contains("READY") {
                    inner.pipe = Some(file);
                    let _ = send_activity(inner);
                    return Ok(());
                }
            }
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::NotConnected,
        "Discord IPC pipe not available",
    ))
}

fn send_activity(inner: &mut Inner) -> std::io::Result<()> {
    let mut assets = serde_json::Map::new();
    if !inner.presence.large_image.is_empty() {
        assets.insert("large_image".into(), Value::String(inner.presence.large_image.clone()));
        if !inner.presence.large_text.is_empty() {
            assets.insert("large_text".into(), Value::String(inner.presence.large_text.clone()));
        }
    }
    if let Some(ref si) = inner.presence.small_image {
        assets.insert("small_image".into(), Value::String(si.clone()));
        if let Some(ref st) = inner.presence.small_text {
            assets.insert("small_text".into(), Value::String(st.clone()));
        }
    }

    let mut activity = json!({
        "details": inner.presence.details,
        "state": inner.presence.state,
        "timestamps": { "start": inner.start_timestamp },
        "buttons": [{ "label": "GitHub", "url": GITHUB_REPO_URL }]
    });
    if !assets.is_empty() {
        activity["assets"] = Value::Object(assets);
    }

    inner.nonce_counter += 1;
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": activity
        },
        "nonce": format!("ether-{}", inner.nonce_counter)
    })
    .to_string();

    let Some(ref mut pipe) = inner.pipe else {
        return Err(std::io::Error::new(std::io::ErrorKind::NotConnected, "No pipe"));
    };
    write_packet(pipe, 1, &payload)
}

fn send_empty_activity(inner: &mut Inner) -> std::io::Result<()> {
    let Some(ref mut pipe) = inner.pipe else {
        return Ok(());
    };
    inner.nonce_counter += 1;
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": Value::Null
        },
        "nonce": format!("ether-clear-{}", inner.nonce_counter)
    })
    .to_string();
    write_packet(pipe, 1, &payload)
}

pub fn encode_ipc_packet(opcode: i32, payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut buf = Vec::with_capacity(8 + bytes.len());
    buf.extend_from_slice(&opcode.to_le_bytes());
    buf.extend_from_slice(&(bytes.len() as i32).to_le_bytes());
    buf.extend_from_slice(bytes);
    buf
}

fn write_packet(pipe: &mut std::fs::File, opcode: i32, payload: &str) -> std::io::Result<()> {
    let pkt = encode_ipc_packet(opcode, payload);
    pipe.write_all(&pkt)?;
    pipe.flush()
}

fn read_packet(pipe: &mut std::fs::File) -> std::io::Result<(i32, String)> {
    let mut header = [0u8; 8];
    pipe.read_exact(&mut header)?;
    let opcode = i32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = i32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    if len <= 0 || len > 65_536 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid Discord IPC frame length",
        ));
    }
    let mut body = vec![0u8; len as usize];
    pipe.read_exact(&mut body)?;
    Ok((opcode, String::from_utf8_lossy(&body).to_string()))
}

/// Returns system idle seconds via Win32 `GetLastInputInfo` (5-minute AFK detection parity).
#[cfg(windows)]
pub fn get_system_idle_seconds() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info` is stack-allocated with exact `cbSize`.
    let ok = unsafe { GetLastInputInfo(&mut info) };
    if ok == 0 {
        return 0;
    }
    let now_ms = unsafe { GetTickCount() };
    let elapsed_ms = now_ms.wrapping_sub(info.dwTime);
    (elapsed_ms / 1000) as u64
}

#[cfg(not(windows))]
pub fn get_system_idle_seconds() -> u64 {
    0
}
