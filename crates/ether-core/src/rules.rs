use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::paths::{read_text_strip_bom, write_text_atomic};
use crate::strings;

/// Exact `PascalCase` JSON schema matching `data/assistant_rules.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AssistantRule {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_rule_name")]
    pub name: String,
    #[serde(default = "default_badge")]
    pub badge: String,
    #[serde(default = "default_badge_color")]
    pub badge_color: String,
    #[serde(default = "default_true")]
    pub is_enabled: bool,
    #[serde(default = "default_rule_type")]
    pub rule_type: String,
    #[serde(default = "default_star")]
    pub template_name: String,
    #[serde(default = "default_param_names")]
    pub param_names: String,
    #[serde(default)]
    pub pattern: String,
    #[serde(default)]
    pub simplified_pattern: String,
    #[serde(default = "default_extract_target")]
    pub extract_target: String,
    #[serde(default)]
    pub is_system_rule: bool,
}

fn default_rule_name() -> String {
    "Quy tắc mới".to_string()
}
fn default_badge() -> String {
    "📖 Văn bản".to_string()
}
fn default_badge_color() -> String {
    "#a78bfa".to_string()
}
fn default_true() -> bool {
    true
}
fn default_rule_type() -> String {
    "TemplateParam".to_string()
}
fn default_star() -> String {
    "*".to_string()
}
fn default_param_names() -> String {
    "text*".to_string()
}
fn default_extract_target() -> String {
    "Value".to_string()
}

impl Default for AssistantRule {
    fn default() -> Self {
        Self {
            id: generate_hex_id(),
            name: default_rule_name(),
            badge: default_badge(),
            badge_color: default_badge_color(),
            is_enabled: true,
            rule_type: default_rule_type(),
            template_name: default_star(),
            param_names: default_param_names(),
            pattern: String::new(),
            simplified_pattern: String::new(),
            extract_target: default_extract_target(),
            is_system_rule: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AssistantRuleConfig {
    #[serde(default)]
    pub enable_universal_prose: bool,
    #[serde(default = "default_min_len")]
    pub universal_min_length: usize,
    #[serde(default)]
    pub rules: Vec<AssistantRule>,
    #[serde(default = "default_excluded_templates")]
    pub excluded_templates: Vec<String>,
}

fn default_min_len() -> usize {
    25
}

pub fn default_excluded_templates() -> Vec<String> {
    vec![
        "A".into(),
        "VO".into(),
        "Audio".into(),
        "Sound".into(),
        "PlayAudio".into(),
        "*.ogg".into(),
        ".ogg".into(),
    ]
}

impl Default for AssistantRuleConfig {
    fn default() -> Self {
        Self {
            enable_universal_prose: false,
            universal_min_length: 25,
            rules: default_rules(),
            excluded_templates: default_excluded_templates(),
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct TemplateTracker {
    stack: Vec<String>,
}

impl TemplateTracker {
    pub fn current_template(&self) -> Option<&str> {
        self.stack.last().map(String::as_str)
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn reset(&mut self) {
        self.stack.clear();
    }

    pub fn track_line(&mut self, line: &str) {
        let tr = line.trim();
        if tr.is_empty() || (!tr.contains("{{") && !tr.contains("}}")) {
            return;
        }
        static RX_OPEN: OnceLock<Regex> = OnceLock::new();
        let rx_open = RX_OPEN.get_or_init(|| Regex::new(r"\{\{\s*([A-Za-z0-9 _\-/]+)").unwrap());

        let opens: Vec<&str> = rx_open
            .captures_iter(tr)
            .filter_map(|c| c.get(1).map(|m| m.as_str().trim()))
            .collect();
        let close_count = tr.matches("}}").count();

        if !opens.is_empty() {
            let net = opens.len() as isize - close_count as isize;
            if net > 0 {
                if let Some(&last) = opens.last() {
                    self.stack.push(last.to_string());
                }
            } else if net < 0 {
                let to_pop = (-net) as usize;
                for _ in 0..to_pop {
                    self.stack.pop();
                }
            }
        } else if close_count > 0 {
            for _ in 0..close_count {
                self.stack.pop();
            }
        }
    }
}

pub struct AssistantRuleService {
    config_path: PathBuf,
    config: AssistantRuleConfig,
    regex_cache: Mutex<HashMap<String, Option<Regex>>>,
}

impl AssistantRuleService {
    pub fn new(base_dir: &Path) -> Self {
        let data_dir = base_dir.join("data");
        let _ = fs::create_dir_all(&data_dir);
        let config_path = data_dir.join("assistant_rules.json");
        let mut svc = Self {
            config_path,
            config: AssistantRuleConfig::default(),
            regex_cache: Mutex::new(HashMap::new()),
        };
        svc.load_rules();
        svc
    }

    pub fn config(&self) -> &AssistantRuleConfig {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut AssistantRuleConfig {
        &mut self.config
    }

    pub fn load_rules(&mut self) {
        if let Ok(raw) = read_text_strip_bom(&self.config_path) {
            if let Ok(mut cfg) = serde_json::from_str::<AssistantRuleConfig>(&raw) {
                let mut dirty = false;

                if cfg.excluded_templates.is_empty() {
                    cfg.excluded_templates = default_excluded_templates();
                    dirty = true;
                } else {
                    let before = cfg.excluded_templates.len();
                    cfg.excluded_templates.retain(|x| {
                        !x.eq_ignore_ascii_case("Character Story")
                            && !x.eq_ignore_ascii_case("Story")
                    });
                    if cfg.excluded_templates.len() != before {
                        dirty = true;
                    }
                }

                if !cfg.rules.is_empty() {
                    if let Some(steps) = cfg.rules.iter_mut().find(|r| r.id == "rule_steps") {
                        if steps.pattern == r"^[:\s]*(?<prefix>[#*]+)\s*(?<content>[^#*].*)$" {
                            steps.pattern =
                                r"^[:\s]*(?<prefix>#+[*#]*)\s*(?<content>[^#*].*)$".to_string();
                            dirty = true;
                        }
                    } else {
                        let idx = 1.min(cfg.rules.len());
                        cfg.rules.insert(idx, default_rule_steps());
                        dirty = true;
                    }

                    let before = cfg.rules.len();
                    cfg.rules.retain(|r| {
                        r.id != "rule_story_note"
                            && r.badge != "Văn bản thường"
                            && r.id != "rule_rewards"
                    });
                    if cfg.rules.len() != before {
                        dirty = true;
                    }

                    if let Some(dlg) = cfg.rules.iter_mut().find(|r| r.id == "rule_dialogue") {
                        if dlg.badge == "Mẫu dòng" || dlg.badge.is_empty() {
                            dlg.badge = "Lời thoại".to_string();
                            dlg.badge_color = "#818cf8".to_string();
                            dirty = true;
                        }
                    }

                    if !cfg.rules.iter().any(|r| {
                        r.id == "rule_missions" || r.extract_target.eq_ignore_ascii_case("Key")
                    }) {
                        cfg.rules.push(AssistantRule {
                            id: "rule_missions".to_string(),
                            name: "Nhiệm vụ & Sự kiện (Tên mục trong {{Missions and Events}})"
                                .to_string(),
                            badge: "Khóa mẫu".to_string(),
                            badge_color: "#2dd4bf".to_string(),
                            is_enabled: true,
                            rule_type: "TemplateParam".to_string(),
                            template_name: "Missions and Events*, Quests*".to_string(),
                            param_names: "*".to_string(),
                            extract_target: "Key".to_string(),
                            pattern: String::new(),
                            simplified_pattern: String::new(),
                            is_system_rule: true,
                        });
                        dirty = true;
                    }

                    for r in &mut cfg.rules {
                        let (badge, color) = detect_rule_category(r);
                        r.badge = badge.to_string();
                        r.badge_color = color.to_string();
                        if r.simplified_pattern.trim().is_empty()
                            || r.simplified_pattern.starts_with('^')
                        {
                            r.simplified_pattern = estimate_simplified_pattern(r);
                        }
                    }

                    self.config = cfg;
                    if dirty {
                        let _ = self.save_rules();
                    }
                    return;
                }
            }
        }

        self.reset_to_defaults();
    }

    pub fn save_rules(&self) -> io::Result<()> {
        let json = serde_json::to_string_pretty(&self.config)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_text_atomic(&self.config_path, &json)
    }

    pub fn reset_to_defaults(&mut self) {
        self.config = AssistantRuleConfig::default();
        let _ = self.save_rules();
    }

    pub fn is_template_excluded(&self, template_name: &str, inner: Option<&str>) -> bool {
        let t_name = template_name.replace('_', " ");
        let t_name = t_name.trim();
        static RX_HARD: OnceLock<Regex> = OnceLock::new();
        let rx_hard = RX_HARD.get_or_init(|| Regex::new(r"(?i)^VO\s*/|\bNavbox\b").unwrap());
        if rx_hard.is_match(t_name) {
            return true;
        }
        let full_inner = inner.unwrap_or("").trim();
        let t_lower = t_name.to_lowercase();
        let inner_lower = full_inner.to_lowercase();

        for raw_pat in &self.config.excluded_templates {
            let pat = raw_pat.trim();
            if pat.is_empty() {
                continue;
            }
            let pat_lower = pat.to_lowercase();
            if pat_lower.starts_with("*.") || pat_lower.starts_with('.') {
                let ext = pat_lower.trim_start_matches('*');
                if t_lower.contains(ext) || (!inner_lower.is_empty() && inner_lower.contains(ext)) {
                    return true;
                }
            } else if pat_lower.starts_with('*') && pat_lower.ends_with('*') && pat_lower.len() > 2
            {
                let sub = &pat_lower[1..pat_lower.len() - 1];
                if t_lower.contains(sub) {
                    return true;
                }
            } else if pat_lower.ends_with('*') {
                let prefix = pat_lower.trim_end_matches('*');
                if t_lower.starts_with(prefix) {
                    return true;
                }
            } else if pat_lower.starts_with('*') {
                let suffix = pat_lower.trim_start_matches('*');
                if t_lower.ends_with(suffix) {
                    return true;
                }
            } else if t_lower == pat_lower {
                return true;
            }
        }
        false
    }

    fn get_compiled_regex(&self, pattern: &str) -> Option<Regex> {
        let mut cache = self.regex_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = cache.get(pattern) {
            return entry.clone();
        }
        let compiled = Regex::new(&format!("(?i){pattern}")).ok();
        cache.insert(pattern.to_string(), compiled.clone());
        compiled
    }

    pub fn match_line(
        &self,
        raw_line: &str,
        current_template: Option<&str>,
    ) -> Option<(String, AssistantRule)> {
        let tr = raw_line.trim();
        if tr.is_empty() {
            return None;
        }
        if let Some(ct) = current_template.filter(|s| !s.is_empty()) {
            if self.is_template_excluded(ct, None) {
                return None;
            }
        }

        static RX_DLG_DELIM: OnceLock<Regex> = OnceLock::new();
        static RX_INLINE_TMPL: OnceLock<Regex> = OnceLock::new();
        static RX_TMPL_PARAM: OnceLock<Regex> = OnceLock::new();
        static RX_BATTLE_HEAD: OnceLock<Regex> = OnceLock::new();
        static RX_PURE_AUDIO: OnceLock<Regex> = OnceLock::new();
        static RX_STRIP_LEAD: OnceLock<Regex> = OnceLock::new();
        static RX_DLG_FALLBACK1: OnceLock<Regex> = OnceLock::new();
        static RX_DLG_DICON: OnceLock<Regex> = OnceLock::new();
        static RX_PAREN_NOTE: OnceLock<Regex> = OnceLock::new();
        static RX_EXCLUDED_KEY: OnceLock<Regex> = OnceLock::new();

        let rx_dlg_delim = RX_DLG_DELIM
            .get_or_init(|| Regex::new(r"(?i)^\{\{\s*dialogue\s+(?:start|end)\b").unwrap());
        let rx_inline_tmpl = RX_INLINE_TMPL
            .get_or_init(|| Regex::new(r"^\{\{\s*(?P<tmpl>[A-Za-z0-9 _\-/]+?)(?:\||\s|$)").unwrap());
        let rx_tmpl_param =
            RX_TMPL_PARAM.get_or_init(|| Regex::new(r"^\|\s*(?P<key>[^=]+?)\s*=\s*(?P<val>.+)$").unwrap());
        let rx_battle_head = RX_BATTLE_HEAD.get_or_init(|| {
            Regex::new(r"(?i)(?:Battle|Wave|Round|Phase|Stage|Turn|Level|Challenge|Đợt|Trận|Giai\s*đoạn|Vòng|Tầng)\s*\d*").unwrap()
        });
        let rx_pure_audio = RX_PURE_AUDIO.get_or_init(|| {
            Regex::new(r"(?i)^(?:\{\{\s*(?:A|VO|Vo|Audio|Sound|PlayAudio)\b[^}]*\}\}|[^|\s{}]+\.ogg)$").unwrap()
        });
        let rx_strip_lead = RX_STRIP_LEAD.get_or_init(|| {
            Regex::new(r"^([:*#\s]*)(?:(?:\{\{[^}]+\}\}|<!--.*?-->)\s*)+").unwrap()
        });
        let rx_dlg_fb1 = RX_DLG_FALLBACK1.get_or_init(|| {
            Regex::new(r#"^(?:[:*#]+\s*(?:'''|''")[^':\n\r"]+|[:*#\s]*(?:'''|''")[^':\n\r"]*:(?:'''|''")\s*).+"#).unwrap()
        });
        let rx_dlg_dicon =
            RX_DLG_DICON.get_or_init(|| Regex::new(r"^[:*#\s]*\{\{DIcon(?:\|[^}]+)?\}\}\s*.+").unwrap());
        let rx_paren_note =
            RX_PAREN_NOTE.get_or_init(|| Regex::new(r"^[:;*#\s]*\([^)]{2,}\)\s*$").unwrap());
        let rx_excl_key = RX_EXCLUDED_KEY.get_or_init(|| {
            Regex::new(r"(?i)^(?:image|file|icon|sound|audio|id|rarity|color|width|height|align|class|style|type|element)$").unwrap()
        });

        if tr.starts_with("{{") && tr.to_ascii_lowercase().contains("ialogue") && rx_dlg_delim.is_match(tr) {
            return None;
        }
        if tr.starts_with("{{") && tr.ends_with("}}") {
            if let Some(c) = rx_inline_tmpl.captures(tr) {
                let single_tmpl = c["tmpl"].trim();
                if self.is_template_excluded(single_tmpl, Some(tr)) {
                    return None;
                }
            }
        }

        let is_pipe = tr.starts_with('|');
        let mut parsed_param: Option<Option<(String, String)>> = None;

        for rule in &self.config.rules {
            if !rule.is_enabled {
                continue;
            }
            if rule.rule_type == "TemplateParam" {
                if !is_pipe {
                    continue;
                }
                if !rule.template_name.is_empty() && rule.template_name != "*" {
                    let Some(ct) = current_template else {
                        continue;
                    };
                    if !is_template_name_match(ct, &rule.template_name) {
                        continue;
                    }
                }
                if rule.extract_target.eq_ignore_ascii_case("Key") {
                    let item_text = tr.trim_start_matches('|').trim();
                    if item_text.is_empty() {
                        continue;
                    }
                    let key_name = item_text
                        .split_once('=')
                        .map(|(k, _)| k.trim())
                        .unwrap_or(item_text);
                    if key_name.is_empty()
                        || key_name == "}}"
                        || key_name.starts_with("<!--")
                        || key_name.to_ascii_lowercase().ends_with(".ogg")
                    {
                        continue;
                    }
                    if !rule.param_names.is_empty()
                        && rule.param_names != "*"
                        && !is_param_name_match(key_name, &rule.param_names)
                    {
                        continue;
                    }
                    return Some((key_name.to_string(), rule.clone()));
                }

                let kv = parsed_param.get_or_insert_with(|| {
                    rx_tmpl_param
                        .captures(tr)
                        .map(|c| (c["key"].trim().to_string(), c["val"].trim().to_string()))
                });
                if let Some((ref key, ref val)) = *kv {
                    if is_param_name_match(key, &rule.param_names) && !val.trim().is_empty() {
                        if rx_pure_audio.is_match(val.trim()) {
                            continue;
                        }
                        let mut out_val = val.clone();
                        if out_val.ends_with("}}") && !out_val.contains("{{") {
                            out_val = out_val[..out_val.len() - 2].trim().to_string();
                        }
                        return Some((out_val, rule.clone()));
                    }
                }
            } else if (rule.rule_type == "LinePattern" && rule.id == "rule_dialogue")
                || rule.pattern == "Dialogue"
                || (rule.simplified_pattern.contains("{tên}")
                    && rule.simplified_pattern.contains("'''"))
            {
                if is_pipe {
                    continue;
                }
                let mut is_dlg = is_dialogue_line(tr);
                if !is_dlg {
                    let stripped = rx_strip_lead.replace(tr, "$1");
                    is_dlg = is_dialogue_line(&stripped)
                        || rx_dlg_fb1.is_match(&stripped)
                        || rx_dlg_dicon.is_match(tr);
                }
                if is_dlg {
                    if rx_paren_note.is_match(tr) {
                        continue;
                    }
                    return Some((raw_line.to_string(), rule.clone()));
                }
            } else if rule.rule_type == "Regex" && !rule.pattern.is_empty() {
                if let Some(rx) = self.get_compiled_regex(&rule.pattern) {
                    if let Some(caps) = rx.captures(tr) {
                        if rule.id == "rule_steps"
                            || rule.simplified_pattern.contains("{mục tiêu}")
                            || rule.simplified_pattern.contains("{bước}")
                        {
                            if tr.to_ascii_uppercase().starts_with("#REDIRECT") {
                                continue;
                            }
                            if let Some(m) = caps.name("content") {
                                let c = m.as_str().trim();
                                if !c.is_empty() {
                                    return Some((c.to_string(), rule.clone()));
                                }
                            }
                        } else if rule.id == "rule_battle" {
                            if let Some(h) = caps.name("head") {
                                if rx_battle_head.is_match(h.as_str()) {
                                    return Some((h.as_str().trim().to_string(), rule.clone()));
                                }
                            }
                            continue;
                        } else if rule.id == "rule_header" {
                            if tr.starts_with("==") && tr.ends_with("==") {
                                return Some((raw_line.to_string(), rule.clone()));
                            }
                        } else {
                            let extracted = caps
                                .name("content")
                                .or_else(|| caps.name("text"))
                                .or_else(|| caps.get(1))
                                .map(|m| m.as_str().trim())
                                .filter(|s| !s.is_empty())
                                .unwrap_or(raw_line)
                                .to_string();
                            return Some((extracted, rule.clone()));
                        }
                    }
                }
            }
        }

        if self.config.enable_universal_prose {
            if let Some(caps) = rx_tmpl_param.captures(tr) {
                let key = caps["key"].trim();
                let val = caps["val"].trim();
                if !rx_excl_key.is_match(key)
                    && is_likely_prose_text(val, self.config.universal_min_length)
                {
                    let synth = AssistantRule {
                        id: "rule_universal_prose".to_string(),
                        name: format!("Văn bản tự động ({key})"),
                        badge: "📖 Đoạn văn".to_string(),
                        badge_color: "#34d399".to_string(),
                        is_enabled: true,
                        rule_type: "UniversalProse".to_string(),
                        ..Default::default()
                    };
                    return Some((val.to_string(), synth));
                }
            }
        }

        None
    }

    pub fn test_rule_match(
        &self,
        rule: &AssistantRule,
        sample_line: &str,
        sample_template: Option<&str>,
    ) -> String {
        let tr = sample_line.trim();
        if tr.is_empty() {
            return strings::core_rules::TEST_EMPTY_SAMPLE.to_string();
        }
        if rule.rule_type == "TemplateParam" {
            let mut tmpl = sample_template.unwrap_or("").trim().to_string();
            if tmpl.is_empty() {
                if let Some(c) =
                    Regex::new(r"^\{\{\s*(?P<tmpl>[A-Za-z0-9 _\-/]+?)(?:\||\s|$)")
                        .unwrap()
                        .captures(tr)
                {
                    tmpl = c["tmpl"].trim().to_string();
                }
            }
            if !rule.template_name.is_empty() && rule.template_name != "*" {
                if tmpl.is_empty() {
                    return strings::fmt(
                        strings::core_rules::TEST_NEED_TEMPLATE,
                        &[("template", &rule.template_name)],
                    );
                }
                if !is_template_name_match(&tmpl, &rule.template_name) {
                    return strings::fmt(
                        strings::core_rules::TEST_TEMPLATE_MISMATCH,
                        &[("found", &tmpl), ("expected", &rule.template_name)],
                    );
                }
            }
            let Some(caps) = Regex::new(r"^\|\s*(?P<key>[^=]+?)\s*=\s*(?P<val>.+)$")
                .unwrap()
                .captures(tr)
            else {
                return strings::core_rules::TEST_NOT_PARAM_LINE.to_string();
            };
            let key = caps["key"].trim();
            let val = caps["val"].trim();
            if !is_param_name_match(key, &rule.param_names) {
                return strings::fmt(
                    strings::core_rules::TEST_PARAM_MISMATCH,
                    &[("key", key), ("expected", &rule.param_names)],
                );
            }
            let tmpl_disp = if tmpl.is_empty() {
                strings::core_rules::TEST_ANY_TEMPLATE
            } else {
                &tmpl
            };
            strings::fmt(
                strings::core_rules::TEST_PARAM_MATCHED,
                &[("template", tmpl_disp), ("key", key), ("value", val)],
            )
        } else if rule.rule_type == "Regex" {
            if rule.pattern.trim().is_empty() {
                return strings::core_rules::TEST_EMPTY_REGEX.to_string();
            }
            match Regex::new(&format!("(?i){}", rule.pattern)) {
                Ok(rx) => match rx.captures(tr) {
                    Some(c) => {
                        let ext = c
                            .get(1)
                            .map(|m| m.as_str().trim())
                            .filter(|s| !s.is_empty())
                            .unwrap_or(tr);
                        strings::fmt(strings::core_rules::TEST_REGEX_MATCHED, &[("value", ext)])
                    }
                    None => strings::core_rules::TEST_REGEX_MISMATCH.to_string(),
                },
                Err(e) => {
                    let es = e.to_string();
                    strings::fmt(strings::core_rules::TEST_REGEX_ERROR, &[("err", &es)])
                }
            }
        } else {
            strings::core_rules::TEST_GENERIC_RULE.to_string()
        }
    }
}

pub fn default_rule_steps() -> AssistantRule {
    AssistantRule {
        id: "rule_steps".into(),
        name: "Mẫu dòng: # {mục tiêu}".into(),
        badge: "Mục tiêu".into(),
        badge_color: "#10b981".into(),
        is_enabled: true,
        rule_type: "Regex".into(),
        template_name: String::new(),
        param_names: String::new(),
        pattern: r"^[:\s]*(?<prefix>#+[*#]*)\s*(?<content>[^#*].*)$".into(),
        simplified_pattern: "# {mục tiêu}".into(),
        extract_target: "Value".into(),
        is_system_rule: true,
    }
}

pub fn default_rules() -> Vec<AssistantRule> {
    vec![
        AssistantRule {
            id: "rule_header".into(),
            name: "Mẫu dòng: == {tiêu đề} ==".into(),
            badge: "Tiêu đề".into(),
            badge_color: "#f472b6".into(),
            is_enabled: true,
            rule_type: "Regex".into(),
            template_name: String::new(),
            param_names: String::new(),
            pattern: r"^={2,}\s*(.*?)\s*={2,}$".into(),
            simplified_pattern: "== {tiêu đề} ==".into(),
            extract_target: "Value".into(),
            is_system_rule: true,
        },
        default_rule_steps(),
        AssistantRule {
            id: "rule_battle".into(),
            name: "Mẫu dòng: '''{đợt}:''' {nội dung}".into(),
            badge: "Mẫu dòng".into(),
            badge_color: "#38bdf8".into(),
            is_enabled: true,
            rule_type: "Regex".into(),
            template_name: String::new(),
            param_names: String::new(),
            pattern: r#"^(?<head>[:*#\s]*(?:'''|''"|'"|'''"|"'|''|")[^':\n\r"“”]+:?(?:'''|"''|"'''|"'|'"|''|")(?::)?)(?:\s+(?<template>\{\{.*\}\}))?$"#.into(),
            simplified_pattern: "'''{đợt}:''' {nội dung}".into(),
            extract_target: "Value".into(),
            is_system_rule: true,
        },
        AssistantRule {
            id: "rule_dialogue".into(),
            name: "Mẫu dòng: :'''{tên}:''' {lời thoại}".into(),
            badge: "Lời thoại".into(),
            badge_color: "#818cf8".into(),
            is_enabled: true,
            rule_type: "LinePattern".into(),
            template_name: String::new(),
            param_names: String::new(),
            pattern: "Dialogue".into(),
            simplified_pattern: ":'''{tên}:''' {lời thoại}".into(),
            extract_target: "Value".into(),
            is_system_rule: true,
        },
        AssistantRule {
            id: "rule_story".into(),
            name: "Bản mẫu: Character Story*".into(),
            badge: "Bản mẫu".into(),
            badge_color: "#a78bfa".into(),
            is_enabled: true,
            rule_type: "TemplateParam".into(),
            template_name: "Character Story*, Story*, Lore*".into(),
            param_names: "text*, story*, quote*, lore*".into(),
            pattern: String::new(),
            simplified_pattern: String::new(),
            extract_target: "Value".into(),
            is_system_rule: false,
        },
        AssistantRule {
            id: "rule_quote".into(),
            name: "Bản mẫu: Quote*".into(),
            badge: "Bản mẫu".into(),
            badge_color: "#a78bfa".into(),
            is_enabled: true,
            rule_type: "TemplateParam".into(),
            template_name: "Quote*, Character Quote*".into(),
            param_names: "text*, quote*".into(),
            pattern: String::new(),
            simplified_pattern: String::new(),
            extract_target: "Value".into(),
            is_system_rule: false,
        },
        AssistantRule {
            id: "rule_desc".into(),
            name: "Bản mẫu: Skill*".into(),
            badge: "Bản mẫu".into(),
            badge_color: "#a78bfa".into(),
            is_enabled: true,
            rule_type: "TemplateParam".into(),
            template_name: "Skill*, Trace*, Talent*, Combat*, Eidolon*, Relic*, Light Cone*".into(),
            param_names: "desc*, description*, effect*, detail*, summary*".into(),
            pattern: String::new(),
            simplified_pattern: String::new(),
            extract_target: "Value".into(),
            is_system_rule: false,
        },
        AssistantRule {
            id: "rule_missions".into(),
            name: "Bản mẫu: Missions and Events*".into(),
            badge: "Khóa mẫu".into(),
            badge_color: "#2dd4bf".into(),
            is_enabled: true,
            rule_type: "TemplateParam".into(),
            template_name: "Missions and Events*, Quests*".into(),
            param_names: "*".into(),
            pattern: String::new(),
            simplified_pattern: String::new(),
            extract_target: "Key".into(),
            is_system_rule: false,
        },
    ]
}

pub fn is_param_name_match(key: &str, pattern_list: &str) -> bool {
    if key.is_empty() || pattern_list.is_empty() {
        return false;
    }
    let key_l = key.to_lowercase();
    for p in pattern_list.split([',', ';']) {
        let pat = p.trim().to_lowercase();
        if pat.is_empty() {
            continue;
        }
        if let Some(prefix) = pat.strip_suffix('*') {
            if key_l.starts_with(prefix) {
                return true;
            }
        } else if let Some(suffix) = pat.strip_prefix('*') {
            if key_l.ends_with(suffix) {
                return true;
            }
        } else if key_l == pat || key_l.starts_with(&pat) {
            return true;
        }
    }
    false
}

pub fn is_template_name_match(template_name: &str, pattern_list: &str) -> bool {
    if pattern_list.is_empty() || pattern_list == "*" {
        return true;
    }
    if template_name.is_empty() {
        return false;
    }
    let norm = template_name.replace('_', " ");
    is_param_name_match(norm.trim(), pattern_list)
}

pub fn is_likely_prose_text(text: &str, min_length: usize) -> bool {
    let trimmed = text.trim();
    if trimmed.len() < min_length {
        return false;
    }
    let word_count = trimmed.split_whitespace().count();
    if word_count < 3 {
        return false;
    }
    if trimmed.contains("<br")
        || trimmed.contains('"')
        || trimmed.contains("''")
        || trimmed.contains('.')
        || trimmed.contains(',')
        || trimmed.contains('!')
        || trimmed.contains('?')
        || trimmed.contains("&mdash;")
        || trimmed.contains('—')
        || trimmed.contains('…')
    {
        return true;
    }
    trimmed.len() >= 45 && word_count >= 5
}

pub fn detect_rule_category(rule: &AssistantRule) -> (&'static str, &'static str) {
    let r_type = rule.rule_type.trim();
    let name = rule.name.to_lowercase();
    let pattern = rule.pattern.trim();
    let p_lower = pattern.to_lowercase();
    let simp = rule.simplified_pattern.to_lowercase();

    if r_type.eq_ignore_ascii_case("TemplateParam")
        || !rule.template_name.is_empty()
        || name.contains("trong {{")
        || name.contains("bản mẫu")
        || name.contains("template")
    {
        if rule.extract_target.eq_ignore_ascii_case("Key") {
            return ("Khóa mẫu", "#2dd4bf");
        }
        return ("Bản mẫu", "#a78bfa");
    }

    if p_lower.contains("={2,}")
        || p_lower.starts_with("^=")
        || simp.contains("==")
        || name.contains("tiêu đề bài viết")
        || name.contains("header")
    {
        return ("Tiêu đề", "#f472b6");
    }

    if p_lower.contains("[#*]+")
        || simp.starts_with('#')
        || simp.starts_with('*')
        || simp.contains("{mục tiêu}")
        || simp.contains("{bước}")
        || name.contains("mục tiêu")
        || name.contains("bước")
        || name.contains("step")
    {
        return ("Mục tiêu", "#10b981");
    }

    if pattern == "Dialogue"
        || simp.contains("{lời thoại}")
        || simp.contains("{thoại}")
        || name.contains("lời thoại")
        || name.contains("hội thoại")
        || name.contains("dialogue")
    {
        return ("Lời thoại", "#818cf8");
    }

    ("Mẫu dòng", "#38bdf8")
}

pub fn estimate_simplified_pattern(rule: &AssistantRule) -> String {
    let simp = rule.simplified_pattern.trim();
    if !simp.is_empty()
        && !simp.starts_with('^')
        && !simp.contains("(?<")
        && !simp.contains("(?:")
    {
        return simp.to_string();
    }
    let pat = rule.pattern.trim();
    let id = rule.id.to_lowercase();
    let name = rule.name.trim();
    let name_l = name.to_lowercase();

    if id == "rule_header" || pat.contains("={2,}") || pat.starts_with("^=") {
        return "== {tiêu đề} ==".to_string();
    }
    if id == "rule_steps"
        || pat.contains("(?<prefix>[#*]+)")
        || name_l.contains("mục tiêu")
        || name_l.contains("bước")
    {
        return "# {mục tiêu}".to_string();
    }
    if id == "rule_battle"
        || pat.contains("(?<head>")
        || name_l.contains("battle")
        || name_l.contains("đợt")
    {
        return "'''{đợt}:''' {nội dung}".to_string();
    }
    if id == "rule_dialogue"
        || pat == "Dialogue"
        || pat.contains("'{3,}")
        || name_l.contains("thoại")
    {
        return ":'''{tên}:''' {lời thoại}".to_string();
    }
    if let Some(rest) = name.strip_prefix("Mẫu dòng:") {
        let t = rest.trim();
        if !t.is_empty() && !t.starts_with('^') && !t.contains("(?<") {
            return t.to_string();
        }
    }
    if !pat.is_empty() {
        let mut conv = pat
            .trim_start_matches('^')
            .trim_end_matches('$')
            .replace("(?<content>.*?)", "{nội dung}")
            .replace("(?<content>.*)", "{nội dung}")
            .replace("(?<text>.*?)", "{nội dung}")
            .replace("(?<text>.*)", "{nội dung}")
            .replace("(?<title>.*?)", "{tiêu đề}")
            .replace("(?<title>.*)", "{tiêu đề}")
            .replace("(?<head>.*?)", "{tiêu đề}")
            .replace("(?<head>.*)", "{tiêu đề}")
            .replace("(?<name>.*?)", "{tên}")
            .replace("(?<name>.*)", "{tên}")
            .replace("(.*?)", "{nội dung}")
            .replace("(.*)", "{nội dung}")
            .replace("={2,}", "==")
            .replace("'{3,}", "'''")
            .replace(r"\s*", " ")
            .replace(r"\s+", " ");
        if conv.contains("(?") || conv.contains("[^") || conv.contains(r"\d") {
            return "{nội dung}".to_string();
        }
        conv = conv.trim().to_string();
        if !conv.is_empty() {
            return conv;
        }
    }
    "{nội dung}".to_string()
}

pub fn build_regex_from_pattern(pattern_template: &str) -> String {
    let trimmed = pattern_template.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.contains("==")
        && (trimmed.contains("{tiêu đề}")
            || trimmed.contains("{nội dung}")
            || trimmed.contains("{title}"))
    {
        return r"^={2,}\s*(.*?)\s*={2,}$".to_string();
    }
    if (trimmed.starts_with('#') || trimmed.starts_with('*'))
        && (trimmed.contains("{mục tiêu}")
            || trimmed.contains("{bước}")
            || trimmed.contains("{nội dung}")
            || trimmed.contains("{content}"))
    {
        return r"^[:\s]*(?<prefix>[#*]+)\s*(?<content>[^#*].*)$".to_string();
    }
    if trimmed.contains("{đợt}")
        || (trimmed.contains("'''")
            && (trimmed.to_lowercase().contains("battle") || trimmed.to_lowercase().contains("đợt")))
    {
        return r#"^(?<head>[:*#\s]*(?:'''|''"|'"|'''"|"'|''|")[^':\n\r"“”]+:?(?:'''|"''|"'''|"'|'"|''|")(?::)?)(?:\s+(?<template>\{\{.*\}\}))?$"#.to_string();
    }
    if (trimmed.starts_with(':') || trimmed.starts_with(":'''"))
        && trimmed.contains("{tên}")
        && trimmed.contains("'''")
    {
        return "Dialogue".to_string();
    }
    if trimmed.starts_with('^') && (trimmed.ends_with('$') || trimmed.contains("(?")) {
        return trimmed.to_string();
    }

    let rx_ph = Regex::new(r"\{(?P<key>[^}]+)\}").unwrap();
    let mut out = String::from("^");
    let mut last = 0usize;
    let mut matched = false;

    for caps in rx_ph.captures_iter(trimmed) {
        matched = true;
        let m = caps.get(0).unwrap();
        if m.start() > last {
            out.push_str(&escape_pattern_literal(&trimmed[last..m.start()]));
        }
        match caps["key"].trim().to_lowercase().as_str() {
            "tên" | "name" | "speaker" => out.push_str("(?<name>.*?)"),
            "tiêu đề" | "title" | "head" | "đợt" | "wave" => out.push_str("(?<title>.*?)"),
            _ => out.push_str("(?<content>.*?)"),
        }
        last = m.end();
    }

    if matched {
        if last < trimmed.len() {
            out.push_str(&escape_pattern_literal(&trimmed[last..]));
        }
    } else {
        for (i, part) in trimmed.split('*').enumerate() {
            if i > 0 {
                out.push_str("(?<content>.*?)");
            }
            out.push_str(&escape_pattern_literal(part));
        }
    }

    out.push('$');
    if let Some(prefix) = out.strip_suffix("(?<content>.*?)$") {
        format!("{prefix}(?<content>.*)$")
    } else {
        out
    }
}

fn escape_pattern_literal(text: &str) -> String {
    regex::escape(text)
        .replace(r"\ ", r"\s*")
        .replace("'''", "'{3,}")
}

/// Exact port of `TranslateView.IsDialogueLine(tr)`.
pub fn is_dialogue_line(tr: &str) -> bool {
    let tr = tr.trim();
    if tr.is_empty() {
        return false;
    }
    static RX_DELIM: OnceLock<Regex> = OnceLock::new();
    static RX_NON_DLG: OnceLock<Regex> = OnceLock::new();
    static RX_DLG_TMPL: OnceLock<Regex> = OnceLock::new();
    static RX_SPEAKER_INDENT: OnceLock<Regex> = OnceLock::new();
    static RX_SPEAKER_COLON: OnceLock<Regex> = OnceLock::new();
    static RX_QUOTED: OnceLock<Regex> = OnceLock::new();
    static RX_PAREN: OnceLock<Regex> = OnceLock::new();

    if RX_DELIM
        .get_or_init(|| Regex::new(r"(?i)^\{\{\s*dialogue\s+(?:start|end)\b").unwrap())
        .is_match(tr)
    {
        return false;
    }
    if RX_NON_DLG
        .get_or_init(|| {
            Regex::new(r"(?i)^\{\{\s*(?:enemy\s+list|enemies|drop|item\s+list|combat|battle|card|navbox|infobox|character\s+ascension)\b").unwrap()
        })
        .is_match(tr)
    {
        return false;
    }
    if RX_DLG_TMPL
        .get_or_init(|| {
            Regex::new(r"(?i)^[:;*#\s]*(?:<!--[\s\S]*?-->\s*)*\{\{\s*(?:Dialogue|Vo|VO|DIcon|dicon|A|Sound|PlayMusic|Audio|Traveler)\b").unwrap()
        })
        .is_match(tr)
    {
        return true;
    }
    if RX_SPEAKER_INDENT
        .get_or_init(|| {
            Regex::new(r#"(?i)^(?::+|;+|#+[*#]*)\s*(?:(?:\{\{[^}]+\}\}|<!--[\s\S]*?-->)\s*)*(?:'''|''"|'"|'''"|"'|''|")(?:\s*\[\[.+?\]\]\s*|[^:\n\r'"“”]+?):?(?:'''|"''|"'''|"'|'"|''|"|'|”)"#).unwrap()
        })
        .is_match(tr)
    {
        return true;
    }
    if RX_SPEAKER_COLON
        .get_or_init(|| {
            Regex::new(r#"(?i)^(?:(?::+|;+|#+[*#]*)\s*(?:(?:\{\{[^}]+\}\}|<!--[\s\S]*?-->)\s*)*|(?:\s*(?:\{\{[^}]+\}\}|<!--[\s\S]*?-->)\s*)*)(?:'''|''"|'"|'''"|"'|''|")(?:\s*\[\[.+?\]\]\s*|[^:\n\r'"“”]+?)(?::\s*(?:'''|"''|"'''|"'|'"|''|"|'|”)|(?:'''|"''|"'''|"'|'"|''|"|'|”)\s*:)"#).unwrap()
        })
        .is_match(tr)
    {
        return true;
    }
    if RX_QUOTED
        .get_or_init(|| Regex::new(r#"^[:;*#\s]+["“]"#).unwrap())
        .is_match(tr)
    {
        return true;
    }
    if RX_PAREN
        .get_or_init(|| Regex::new(r"^[:;*#\s]+\([^)]{2,}\)").unwrap())
        .is_match(tr)
    {
        return false;
    }
    false
}

#[derive(Debug, Clone)]
pub struct LeftoverLine {
    pub line_number: usize,
    pub category: String,
    pub raw_line: String,
    pub extracted_text: String,
}

/// Port of `TranslateView.Assistant.Leftover.cs` `ExtractLeftoverLines`.
pub fn extract_leftover_lines(
    text: &str,
    rules: &AssistantRuleService,
    include_tables: bool,
    tables_only: bool,
) -> Vec<LeftoverLine> {
    let mut results = Vec::new();
    let mut tracker = TemplateTracker::default();
    let mut in_table = false;
    let mut in_comment = false;
    let mut in_gallery = false;

    for (idx, raw_line) in text.lines().enumerate() {
        let line_num = idx + 1;
        let tr = raw_line.trim();
        if tr.is_empty() {
            continue;
        }

        if in_comment {
            if tr.contains("-->") {
                in_comment = false;
            }
            continue;
        }
        if tr.starts_with("<!--") {
            if !tr.contains("-->") {
                in_comment = true;
            }
            continue;
        }

        let lower = tr.to_lowercase();
        if lower.starts_with("<gallery") {
            in_gallery = true;
            continue;
        }
        if lower.starts_with("</gallery") {
            in_gallery = false;
            continue;
        }

        if in_gallery {
            if !tables_only {
                if let Some((_, caption)) = tr.split_once('|') {
                    let cap = caption.trim();
                    if has_translatable_letters(cap) {
                        results.push(LeftoverLine {
                            line_number: line_num,
                            category: crate::strings::core_assistant::CATEGORY_GALLERY.to_string(),
                            raw_line: raw_line.to_string(),
                            extracted_text: cap.to_string(),
                        });
                    }
                }
            }
            continue;
        }

        if tr.starts_with("{|") {
            in_table = true;
            continue;
        }
        if tr.starts_with("|}") {
            in_table = false;
            continue;
        }

        if in_table {
            if include_tables || tables_only {
                if tr.starts_with("|-") {
                    continue;
                }
                if let Some(rest) = tr.strip_prefix("|+") {
                    let cap = strip_table_attrs(rest);
                    if has_translatable_letters(cap) {
                        results.push(LeftoverLine {
                            line_number: line_num,
                            category: crate::strings::core_assistant::CATEGORY_TABLE_CAPTION.to_string(),
                            raw_line: raw_line.to_string(),
                            extracted_text: cap.to_string(),
                        });
                    }
                } else if let Some(rest) = tr.strip_prefix('!') {
                    let cell = strip_table_attrs(rest);
                    if has_translatable_letters(cell) {
                        results.push(LeftoverLine {
                            line_number: line_num,
                            category: crate::strings::core_assistant::CATEGORY_TABLE_HEADER.to_string(),
                            raw_line: raw_line.to_string(),
                            extracted_text: cell.to_string(),
                        });
                    }
                } else if let Some(rest) = tr.strip_prefix('|') {
                    let cell = strip_table_attrs(rest);
                    if has_translatable_letters(cell) {
                        results.push(LeftoverLine {
                            line_number: line_num,
                            category: crate::strings::core_assistant::CATEGORY_TABLE_CELL.to_string(),
                            raw_line: raw_line.to_string(),
                            extracted_text: cell.to_string(),
                        });
                    }
                }
            }
            continue;
        }

        let current_tmpl = tracker.current_template().map(String::from);
        tracker.track_line(tr);

        if tables_only || tracker.depth() > 0 {
            continue;
        }

        // Skip standalone templates, headings, HRs, section tags, category/file/interwiki
        if tr.starts_with("==") || tr.starts_with("---") || lower.starts_with("<section") {
            continue;
        }
        if tr.starts_with("{{") && tr.ends_with("}}") {
            continue;
        }
        if tr.starts_with("[[") && tr.ends_with("]]") {
            let inner = &tr[2..tr.len() - 2];
            let il = inner.to_lowercase();
            if il.starts_with("category:") || il.starts_with("thể loại:") {
                continue;
            }
            if il.starts_with("file:") || il.starts_with("image:") || il.starts_with("media:") {
                if let Some(cap) = extract_file_caption(inner) {
                    if has_translatable_letters(&cap) {
                        results.push(LeftoverLine {
                            line_number: line_num,
                            category: crate::strings::core_assistant::CATEGORY_FILE_CAPTION.to_string(),
                            raw_line: raw_line.to_string(),
                            extracted_text: cap,
                        });
                    }
                }
                continue;
            }
            if let Some((prefix, _)) = inner.split_once(':') {
                if prefix.len() <= 5 && prefix.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
                {
                    continue;
                }
            }
        }

        if rules.match_line(raw_line, current_tmpl.as_deref()).is_some() {
            continue;
        }

        // Unclassified translatable lines skipped by standard Prose
        let skipped_by_prose = tr.starts_with(['{', '}', '!', '|', '=', '<', '_'])
            || is_dialogue_line(tr)
            || tr.trim_start_matches([':', ' ']).starts_with('#');
        if skipped_by_prose && has_translatable_letters(tr) {
            results.push(LeftoverLine {
                line_number: line_num,
                category: crate::strings::core_assistant::CATEGORY_UNCLASSIFIED.to_string(),
                raw_line: raw_line.to_string(),
                extracted_text: tr.to_string(),
            });
        }
    }

    results
}

fn strip_table_attrs(cell: &str) -> &str {
    // Find depth-0 single `|` (outside `[[...]]` and `{{...}}`) separating HTML attributes from cell content.
    let bytes = cell.as_bytes();
    let mut brace_depth = 0i32;
    let mut bracket_depth = 0i32;
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() {
            match &bytes[i..i + 2] {
                b"{{" => {
                    brace_depth += 1;
                    i += 2;
                    continue;
                }
                b"}}" => {
                    brace_depth = (brace_depth - 1).max(0);
                    i += 2;
                    continue;
                }
                b"[[" => {
                    bracket_depth += 1;
                    i += 2;
                    continue;
                }
                b"]]" => {
                    bracket_depth = (bracket_depth - 1).max(0);
                    i += 2;
                    continue;
                }
                b"||" => {
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        if bytes[i] == b'|' && brace_depth == 0 && bracket_depth == 0 {
            return cell[i + 1..].trim();
        }
        i += 1;
    }
    cell.trim()
}

fn extract_file_caption(inner: &str) -> Option<String> {
    let parts: Vec<&str> = inner.split('|').skip(1).collect();
    for p in parts.into_iter().rev() {
        let t = p.trim();
        let l = t.to_lowercase();
        if t.is_empty()
            || matches!(
                l.as_str(),
                "thumb" | "thumbnail" | "frame" | "frameless" | "border" | "left" | "right" | "center" | "none"
            )
            || l.ends_with("px")
            || l.starts_with("alt=")
            || l.starts_with("link=")
        {
            continue;
        }
        return Some(t.to_string());
    }
    None
}

pub fn has_translatable_letters(text: &str) -> bool {
    let t = text.trim();
    t.chars().count() >= 2 && t.chars().any(char::is_alphabetic)
}

fn generate_hex_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:032x}")
}
