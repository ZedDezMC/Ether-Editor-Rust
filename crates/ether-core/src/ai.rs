use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::{Value, json};

use crate::assistant::{
    DEFAULT_BULK_PROSE_PROMPT, ProseEntry, build_bulk_prose_prompt, parse_bulk_prose_output,
};
use crate::paths::restore_original_filenames;
use crate::strings::{self, core_ai as sca};

pub const BULK_AI_CHUNK_SIZE: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub base_url: &'static str,
    pub default_model: &'static str,
    pub requires_key: bool,
}

pub const AI_PRESETS: &[AiPreset] = &[
    AiPreset {
        id: "gemini",
        label: "Google Gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        default_model: "gemini-3.8-flash",
        requires_key: true,
    },
    AiPreset {
        id: "openai",
        label: "OpenAI",
        base_url: "https://api.openai.com/v1",
        default_model: "gpt-6-luna",
        requires_key: true,
    },
    AiPreset {
        id: "deepseek",
        label: "DeepSeek",
        base_url: "https://api.deepseek.com/v1",
        default_model: "deepseek-flash",
        requires_key: true,
    },
    AiPreset {
        id: "openrouter",
        label: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        default_model: "google/gemini-2.5-flash",
        requires_key: true,
    },
    AiPreset {
        id: "ollama",
        label: "Ollama (Local)",
        base_url: "http://localhost:11434/v1",
        default_model: "qwen2.5:7b",
        requires_key: false,
    },
    AiPreset {
        id: "custom",
        label: "Tùy chỉnh",
        base_url: "",
        default_model: "",
        requires_key: false,
    },
];

pub fn find_preset_by_id(id: &str) -> &'static AiPreset {
    AI_PRESETS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(id.trim()))
        .unwrap_or(&AI_PRESETS[0])
}

pub fn find_preset_by_label(label: &str) -> &'static AiPreset {
    AI_PRESETS
        .iter()
        .find(|p| p.label == label.trim())
        .unwrap_or(&AI_PRESETS[AI_PRESETS.len() - 1])
}

#[derive(Debug, Clone)]
pub struct AiRequestConfig {
    pub provider_id: String,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub system_prompt: String,
}

impl AiRequestConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.base_url.trim().is_empty() {
            return Err(sca::ERR_MISSING_BASE_URL.to_string());
        }
        if self.model.trim().is_empty() {
            return Err(sca::ERR_MISSING_MODEL.to_string());
        }
        let preset = find_preset_by_id(&self.provider_id);
        if preset.requires_key && self.api_key.trim().is_empty() {
            return Err(strings::fmt(
                sca::ERR_MISSING_API_KEY,
                &[("provider", preset.label)],
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionAiMode {
    Translate,
    Polish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssistantAiMode {
    /// Short wiki terms (Wikilink, Infobox, Template) — concise output, no trailing period.
    Term,
    /// Longer prose / `<ref>` entries — preserve full wiki syntax and sentence structure.
    Prose,
}

/// Builds a numbered `[1], [2]...` batch prompt tailored for short wiki terms or prose entries.
pub fn build_assistant_ai_prompt(
    mode: AssistantAiMode,
    sources: &[String],
    glossary_hints: &[(String, String)],
    custom_prompt: Option<&str>,
) -> (String, String) {
    let base_system = match mode {
        AssistantAiMode::Term => sca::PROMPT_BATCH_TERMS.to_string(),
        AssistantAiMode::Prose => custom_prompt
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_BULK_PROSE_PROMPT)
            .to_string(),
    };
    let system_prompt = format!("{base_system}\n{}", sca::PROMPT_FILENAME_LOCK);
    let mut user_prompt = String::new();
    if !glossary_hints.is_empty() {
        user_prompt.push_str(strings::core_assistant::BULK_GLOSSARY_HEADER);
        for (en, vi) in glossary_hints.iter().take(40) {
            user_prompt.push_str(&format!("- {en} => {vi}\n"));
        }
        user_prompt.push('\n');
    }
    user_prompt.push_str(strings::core_assistant::BULK_TEXT_HEADER);
    for (idx, src) in sources.iter().enumerate() {
        user_prompt.push_str(&format!("[{}] {}\n", idx + 1, src));
    }
    (system_prompt, user_prompt)
}

/// Post-processes a single AI output line for an assistant item: restores original filenames
/// and strips spurious trailing periods on short terms when the source had none.
pub fn sanitize_assistant_ai_output(mode: AssistantAiMode, source: &str, raw: &str) -> String {
    let mut cleaned = restore_original_filenames(source, raw.trim());
    if mode == AssistantAiMode::Term && !source.trim().ends_with('.') {
        cleaned = cleaned.trim_end_matches('.').trim().to_string();
    }
    cleaned
}

/// Translates a batch of numbered assistant entries (terms or prose) and restores filenames.
pub async fn translate_strings_batch(
    cfg: &AiRequestConfig,
    mode: AssistantAiMode,
    sources: &[String],
    glossary_hints: &[(String, String)],
) -> Result<BTreeMap<usize, String>, String> {
    if sources.is_empty() {
        return Ok(BTreeMap::new());
    }
    let custom = (!cfg.system_prompt.trim().is_empty()).then_some(cfg.system_prompt.as_str());
    let (system_prompt, user_prompt) =
        build_assistant_ai_prompt(mode, sources, glossary_hints, custom);
    let raw = send_chat_completion(cfg, &system_prompt, &user_prompt, 90).await?;
    let mut parsed = parse_bulk_prose_output(&raw);
    if parsed.is_empty() && sources.len() == 1 {
        let fallback = raw.trim();
        if !fallback.is_empty() {
            parsed.insert(1, fallback.to_string());
        }
    }
    for (idx_1based, val) in parsed.iter_mut() {
        if let Some(src) = sources.get(idx_1based.saturating_sub(1)) {
            *val = sanitize_assistant_ai_output(mode, src, val);
        }
    }
    Ok(parsed)
}

/// Normalizes an OpenAI-compatible base URL into the full `/chat/completions` endpoint.
pub fn chat_completions_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/chat/completions") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/chat/completions")
    }
}

/// Normalizes an OpenAI-compatible base URL into the full `/models` endpoint.
pub fn models_url(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    let base = trimmed.strip_suffix("/chat/completions").unwrap_or(trimmed);
    if base.ends_with("/models") {
        base.to_string()
    } else {
        format!("{base}/models")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiModelOption {
    pub id: String,
    pub display_name: String,
}

impl std::fmt::Display for AiModelOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.display_name)
    }
}

/// Returns `false` for non-text-generation models (image, video, audio, TTS, embeddings, etc.)
/// as well as excluded specialized variants (healthcare, live, codex, search, preview, thinking,
/// omni, deep-research, antigravity, decision, and date-stamped snapshots).
pub fn is_text_generation_model(id: &str) -> bool {
    let low = id.to_ascii_lowercase();
    const BLOCKED: &[&str] = &[
        "imagen",
        "dall-e",
        "dalle",
        "sdxl",
        "stable-diffusion",
        "flux",
        "midjourney",
        "ideogram",
        "image",
        "img-",
        "veo",
        "sora",
        "video",
        "kling",
        "runway",
        "luma",
        "pika",
        "hailuo",
        "whisper",
        "tts",
        "audio",
        "speech",
        "transcribe",
        "realtime",
        "lyria",
        "music",
        "suno",
        "udio",
        "voice",
        "embedding",
        "embed",
        "bge-",
        "rerank",
        "moderation",
        "nano-banana",
        "robotics",
        "computer-use",
        "/aqa",
        // Specialized / non-chat variants requested to hide
        "healthcare",
        "heathcare",
        "codex",
        "search-api",
        "search_api",
        "search",
        "antigravity",
        "deep-research",
        "deep_research",
        "deep research",
        "preview",
        "live-translate",
        "live_translate",
        "live-duplex",
        "live_duplex",
        "live-extended",
        "live_extended",
        "thinking",
        "omni",
        "decision",
    ];
    if low == "aqa" || low.ends_with("-aqa") {
        return false;
    }
    if BLOCKED.iter().any(|kw| low.contains(kw)) {
        return false;
    }
    // Exclude standalone "live" token (e.g. `gpt-live`, `gemini-live`, `live-flash`).
    if low
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| tok == "live")
    {
        return false;
    }
    // Exclude date-stamped model snapshots (e.g. `-2025-04-14`, `-20260301`, `-0325`, `-01-29`).
    if has_date_stamp(&low) {
        return false;
    }
    true
}

fn has_date_stamp(low: &str) -> bool {
    let tokens: Vec<&str> = low
        .split(['-', '_', '/'])
        .filter(|t| !t.is_empty())
        .collect();
    for (i, tok) in tokens.iter().enumerate() {
        let all_digits = tok.bytes().all(|b| b.is_ascii_digit());
        if !all_digits {
            continue;
        }
        // YYYYMMDD (e.g. 20260301)
        if tok.len() == 8 && (tok.starts_with("202") || tok.starts_with("203")) {
            return true;
        }
        // YYYY-MM-DD (e.g. 2025-04-14)
        if tok.len() == 4
            && (tok.starts_with("202") || tok.starts_with("203"))
            && i + 2 < tokens.len()
            && tokens[i + 1].len() == 2
            && tokens[i + 1].bytes().all(|b| b.is_ascii_digit())
            && tokens[i + 2].len() == 2
            && tokens[i + 2].bytes().all(|b| b.is_ascii_digit())
        {
            return true;
        }
        // MMDD suffix (e.g. gpt-4o-0806, o3-0416)
        if tok.len() == 4 && i > 0 {
            if let (Ok(mm), Ok(dd)) = (tok[..2].parse::<u32>(), tok[2..].parse::<u32>()) {
                if (1..=12).contains(&mm) && (1..=31).contains(&dd) {
                    return true;
                }
            }
        }
    }
    false
}

/// Formats an internal model ID into a clean human-readable display name.
pub fn format_model_display_name(id: &str, api_name: Option<&str>) -> String {
    if let Some(name) = api_name {
        let n = name.trim();
        if !n.is_empty()
            && !n.starts_with("models/")
            && !n.eq_ignore_ascii_case(id.trim())
            && !n.contains('/')
        {
            return n.to_string();
        }
    }
    let clean = id.trim().strip_prefix("models/").unwrap_or(id.trim());
    let mut parts: Vec<String> = Vec::new();
    for seg in clean.split('/') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        let mut words: Vec<String> = Vec::new();
        for raw_tok in seg.split(['-', '_', ':']).filter(|t| !t.is_empty()) {
            let low = raw_tok.to_ascii_lowercase();
            let pretty = match low.as_str() {
                "gpt" => "GPT".to_string(),
                "ai" => "AI".to_string(),
                "llm" => "LLM".to_string(),
                "vl" => "VL".to_string(),
                "deepseek" => "DeepSeek".to_string(),
                "openai" => "OpenAI".to_string(),
                "openrouter" => "OpenRouter".to_string(),
                "xai" => "xAI".to_string(),
                "4o" => "4o".to_string(),
                "3o" => "3o".to_string(),
                _ if low.starts_with('o') && low.len() <= 3 && low[1..].chars().all(|c| c.is_ascii_digit()) => {
                    low.to_ascii_uppercase()
                }
                _ if low.len() <= 3
                    && low.ends_with('b')
                    && low[..low.len() - 1].chars().all(|c| c.is_ascii_digit()) =>
                {
                    low.to_ascii_uppercase()
                }
                _ if low.len() <= 3
                    && (low.starts_with('r') || low.starts_with('v'))
                    && low[1..].chars().all(|c| c.is_ascii_digit()) =>
                {
                    low.to_ascii_uppercase()
                }
                _ => {
                    let mut chars = raw_tok.chars();
                    match chars.next() {
                        Some(first) => {
                            let mut s = first.to_uppercase().to_string();
                            s.push_str(chars.as_str());
                            s
                        }
                        None => String::new(),
                    }
                }
            };
            if !pretty.is_empty() {
                words.push(pretty);
            }
        }
        if !words.is_empty() {
            parts.push(words.join(" "));
        }
    }
    if parts.is_empty() {
        clean.to_string()
    } else {
        parts.join(" · ")
    }
}

/// Extracts, filters (text-generation only), deduplicates, and sorts model options
/// from an OpenAI-compatible `GET /models` JSON response.
pub fn extract_model_options(json_body: &str) -> Result<Vec<AiModelOption>, String> {
    let val: Value = serde_json::from_str(json_body)
        .map_err(|e| strings::fmt(sca::ERR_INVALID_JSON, &[("err", &e.to_string())]))?;
    if let Some(msg) = val.pointer("/error/message").and_then(|v| v.as_str()) {
        return Err(msg.to_string());
    }
    let Some(arr) = val.get("data").and_then(|v| v.as_array()) else {
        return Err(sca::ERR_EMPTY_RESPONSE.to_string());
    };
    let mut seen = std::collections::HashSet::new();
    let mut options: Vec<AiModelOption> = Vec::new();
    for item in arr {
        let Some(raw_id) = item.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let id = raw_id
            .trim()
            .strip_prefix("models/")
            .unwrap_or(raw_id.trim())
            .to_string();
        if id.is_empty() || !is_text_generation_model(&id) {
            continue;
        }
        if !seen.insert(id.clone()) {
            continue;
        }
        let api_name = item
            .get("name")
            .or_else(|| item.get("displayName"))
            .or_else(|| item.get("display_name"))
            .and_then(|v| v.as_str());
        let display_name = format_model_display_name(&id, api_name);
        options.push(AiModelOption { id, display_name });
    }
    options.sort_by(|a, b| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()));
    if options.is_empty() {
        return Err(sca::ERR_EMPTY_RESPONSE.to_string());
    }
    Ok(options)
}

/// Fetches the available text-generation models from `GET {base_url}/models`.
pub async fn fetch_models(cfg: &AiRequestConfig) -> Result<Vec<AiModelOption>, String> {
    if cfg.base_url.trim().is_empty() {
        return Err(sca::ERR_MISSING_BASE_URL.to_string());
    }
    let preset = find_preset_by_id(&cfg.provider_id);
    if preset.requires_key && cfg.api_key.trim().is_empty() {
        return Err(strings::fmt(
            sca::ERR_MISSING_API_KEY,
            &[("provider", preset.label)],
        ));
    }
    let client = build_client(25)?;
    let url = models_url(&cfg.base_url);
    let mut req = client.get(&url);
    let key = cfg.api_key.trim();
    if !key.is_empty() {
        req = req.bearer_auth(key);
    }
    let resp = req.send().await.map_err(|e| {
        if e.is_timeout() {
            sca::ERR_TIMEOUT.to_string()
        } else {
            strings::fmt(sca::ERR_CONNECT, &[("err", &e.to_string())])
        }
    })?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format_http_error(status, &body));
    }
    extract_model_options(&body)
}

/// Extracts `choices[0].message.content` from an OpenAI-compatible JSON response.
pub fn extract_chat_completion_text(json_body: &str) -> Result<String, String> {
    let val: Value = serde_json::from_str(json_body)
        .map_err(|e| strings::fmt(sca::ERR_INVALID_JSON, &[("err", &e.to_string())]))?;
    if let Some(msg) = val.pointer("/error/message").and_then(|v| v.as_str()) {
        return Err(msg.to_string());
    }
    let content = val
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| sca::ERR_EMPTY_RESPONSE.to_string())?;
    Ok(content.to_string())
}

fn format_http_error(status: reqwest::StatusCode, body: &str) -> String {
    let code_s = status.as_u16().to_string();
    let api_msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.pointer("/error/message").and_then(|m| m.as_str()).map(String::from));
    match status.as_u16() {
        401 | 403 => sca::ERR_UNAUTHORIZED.to_string(),
        429 => sca::ERR_RATE_LIMIT.to_string(),
        _ => {
            if let Some(m) = api_msg {
                strings::fmt(sca::ERR_HTTP_DETAIL, &[("code", &code_s), ("msg", &m)])
            } else {
                strings::fmt(sca::ERR_HTTP, &[("code", &code_s)])
            }
        }
    }
}

fn build_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| e.to_string())
}

pub async fn send_chat_completion(
    cfg: &AiRequestConfig,
    system_prompt: &str,
    user_prompt: &str,
    timeout_secs: u64,
) -> Result<String, String> {
    cfg.validate()?;
    let client = build_client(timeout_secs)?;
    let url = chat_completions_url(&cfg.base_url);
    let payload = json!({
        "model": cfg.model.trim(),
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt },
        ],
        "temperature": 0.3,
    });

    let mut req = client.post(&url).json(&payload);
    let key = cfg.api_key.trim();
    if !key.is_empty() {
        req = req.bearer_auth(key);
    }

    let resp = req.send().await.map_err(|e| {
        if e.is_timeout() {
            sca::ERR_TIMEOUT.to_string()
        } else {
            strings::fmt(sca::ERR_CONNECT, &[("err", &e.to_string())])
        }
    })?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format_http_error(status, &body));
    }
    extract_chat_completion_text(&body)
}

pub async fn test_connection(cfg: &AiRequestConfig) -> Result<String, String> {
    let reply = send_chat_completion(
        cfg,
        "Reply with exactly: OK",
        "Ping",
        25,
    )
    .await?;
    Ok(strings::fmt(
        sca::TEST_OK,
        &[("model", cfg.model.trim()), ("reply", &reply)],
    ))
}

/// Translates a batch of prose entries using `build_bulk_prose_prompt`, parses numbered lines,
/// and ALWAYS restores original filenames from each entry's `source_text`.
pub async fn translate_prose_batch(
    cfg: &AiRequestConfig,
    prose: &[ProseEntry],
    glossary_hints: &[(String, String)],
) -> Result<BTreeMap<usize, String>, String> {
    let custom = (!cfg.system_prompt.trim().is_empty()).then_some(cfg.system_prompt.as_str());
    let user_prompt = build_bulk_prose_prompt(custom, prose, glossary_hints);
    let system_prompt = if !cfg.system_prompt.trim().is_empty() {
        cfg.system_prompt.as_str()
    } else {
        DEFAULT_BULK_PROSE_PROMPT
    };
    let raw = send_chat_completion(cfg, system_prompt, &user_prompt, 90).await?;
    let mut parsed = parse_bulk_prose_output(&raw);
    for (idx_1based, val) in parsed.iter_mut() {
        if let Some(entry) = prose.get(idx_1based.saturating_sub(1)) {
            *val = restore_original_filenames(&entry.source_text, val);
        }
    }
    Ok(parsed)
}

/// Translates or polishes a single selected snippet, injecting glossary hints and restoring filenames.
pub async fn transform_selection(
    cfg: &AiRequestConfig,
    mode: SelectionAiMode,
    source_text: &str,
    glossary_hints: &[(String, String)],
) -> Result<String, String> {
    let task_instr = match mode {
        SelectionAiMode::Translate => sca::PROMPT_TRANSLATE_SELECTION,
        SelectionAiMode::Polish => sca::PROMPT_POLISH_SELECTION,
    };
    let mut system_prompt = format!("{task_instr}\n{}", sca::PROMPT_FILENAME_LOCK);
    if !cfg.system_prompt.trim().is_empty() {
        system_prompt.push_str("\n\n");
        system_prompt.push_str(cfg.system_prompt.trim());
    }
    let mut user_prompt = String::new();
    if !glossary_hints.is_empty() {
        user_prompt.push_str(strings::core_assistant::BULK_GLOSSARY_HEADER);
        for (en, vi) in glossary_hints.iter().take(40) {
            user_prompt.push_str(&format!("- {en} => {vi}\n"));
        }
        user_prompt.push('\n');
    }
    user_prompt.push_str(source_text);

    let raw = send_chat_completion(cfg, &system_prompt, &user_prompt, 60).await?;
    Ok(restore_original_filenames(source_text, &raw))
}
