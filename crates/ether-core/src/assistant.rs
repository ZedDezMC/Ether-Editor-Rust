use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

use regex::Regex;

use crate::database::DatabaseService;
use crate::glossary::GlossaryService;
use crate::logic::{
    KNOWN_INTERWIKI_CODES, LogicService, extract_interwiki_from_other_languages,
};
use crate::paths::{is_filename_token, restore_original_filenames};
use crate::rules::{
    AssistantRuleService, TemplateTracker, extract_leftover_lines, has_translatable_letters,
    is_dialogue_line,
};
use crate::session::AssistantState;
use crate::strings;

pub const DEFAULT_BULK_PROSE_PROMPT: &str = strings::core_assistant::DEFAULT_BULK_PROSE_PROMPT;

#[derive(Debug, Clone)]
pub struct WikilinkEntry {
    pub target: String,
    pub display: Option<String>,
    pub draft_vi: String,
    pub matched_db: bool,
    pub applied: bool,
    pub ai_filled: bool,
    pub occurrences: usize,
}

#[derive(Debug, Clone)]
pub struct InfoboxEntry {
    pub key: String,
    pub line_number: usize,
    pub raw_line: String,
    pub source_val: String,
    pub draft_vi: String,
    pub matched_db: bool,
    pub applied: bool,
    pub ai_filled: bool,
}

#[derive(Debug, Clone)]
pub struct TemplateEntry {
    pub template_name: String,
    pub param_key: String,
    pub line_number: usize,
    pub raw_line: String,
    pub source_val: String,
    pub draft_vi: String,
    pub matched_db: bool,
    pub applied: bool,
    pub ai_filled: bool,
}

#[derive(Debug, Clone)]
pub struct AutoRuleEntry {
    pub line_number: usize,
    pub rule_id: String,
    pub rule_name: String,
    pub badge: String,
    pub badge_color: String,
    pub raw_line: String,
    pub source_text: String,
    pub draft_vi: String,
    pub matched_db: bool,
    pub applied: bool,
    pub ai_filled: bool,
}

#[derive(Debug, Clone)]
pub struct InterwikiEntry {
    pub lang_code: String,
    pub title: String,
    pub enabled: bool,
    pub applied: bool,
}

#[derive(Debug, Clone)]
pub struct RefEntry {
    pub index: usize,
    pub full_tag: String,
    pub inner_en: String,
    pub draft_vi: String,
    pub applied: bool,
    pub ai_filled: bool,
}

#[derive(Debug, Clone)]
pub struct ProseEntry {
    pub line_number: usize,
    pub category: String,
    pub raw_line: String,
    pub source_text: String,
    pub draft_vi: String,
    pub applied: bool,
    pub ai_filled: bool,
    /// `(en_term, vi_term)` wikilink pills detected on this line.
    pub pills: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct AssistantScan {
    pub wikilinks: Vec<WikilinkEntry>,
    pub infobox: Vec<InfoboxEntry>,
    pub templates: Vec<TemplateEntry>,
    pub auto_rules: Vec<AutoRuleEntry>,
    pub interwiki: Vec<InterwikiEntry>,
    pub refs: Vec<RefEntry>,
    pub prose: Vec<ProseEntry>,
}

/// Scans `wikitext` and populates all Assistant tabs (Auto 4 blocks, Interwiki, Prose + `<ref>` + Leftover)
/// using Priority Glossary, SQLite DB, `LogicService`, `AssistantRuleService`, and saved `AssistantState`.
pub fn scan_wikitext(
    wikitext: &str,
    game_id: &str,
    db: &DatabaseService,
    glossary: &GlossaryService,
    rules: &AssistantRuleService,
    existing_state: Option<&AssistantState>,
) -> AssistantScan {
    let logic = LogicService::new(db.db_path().parent().unwrap_or(std::path::Path::new(".")), db, glossary);
    let mut scan = AssistantScan::default();

    // 1. Wikilinks
    scan.wikilinks = scan_wikilinks(wikitext, game_id, db, glossary, existing_state);
    let wl_map: HashMap<String, String> = scan
        .wikilinks
        .iter()
        .filter(|w| !w.draft_vi.trim().is_empty())
        .map(|w| (w.target.to_lowercase(), w.draft_vi.clone()))
        .collect();

    // 2. Infobox + Templates + Auto Rules + Prose
    let (infobox, templates, auto_rules, mut prose) =
        scan_structured_lines(wikitext, game_id, db, glossary, rules, &logic, existing_state);
    scan.infobox = infobox;
    scan.templates = templates;
    scan.auto_rules = auto_rules;

    // Append Leftover lines not already in Prose
    let existing_prose_lines: HashSet<usize> = prose.iter().map(|p| p.line_number).collect();
    for lo in extract_leftover_lines(wikitext, rules, true, false) {
        if existing_prose_lines.contains(&lo.line_number) {
            continue;
        }
        let line_key = lo.line_number.to_string();
        let saved_draft = existing_state
            .and_then(|s| s.prose_drafts.get(&line_key))
            .cloned()
            .unwrap_or_default();
        let applied = existing_state.is_some_and(|s| s.prose_applied.contains(&(lo.line_number as i32)));
        prose.push(ProseEntry {
            line_number: lo.line_number,
            category: lo.category,
            raw_line: lo.raw_line,
            source_text: lo.extracted_text,
            draft_vi: saved_draft,
            applied,
            ai_filled: false,
            pills: Vec::new(),
        });
    }
    prose.sort_by_key(|p| p.line_number);

    // Populate per-line Wikilink pills on every Prose card
    static RX_WL: OnceLock<Regex> = OnceLock::new();
    let rx_wl = RX_WL.get_or_init(|| Regex::new(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|([^\]]*))?\]\]").unwrap());
    for entry in &mut prose {
        let mut seen = HashSet::new();
        for caps in rx_wl.captures_iter(&entry.raw_line) {
            let target = caps[1].trim();
            let low = target.to_lowercase();
            if is_skipped_link_prefix(&low) {
                continue;
            }
            if let Some(vi) = wl_map.get(&low) {
                if seen.insert(low) {
                    entry.pills.push((target.to_string(), vi.clone()));
                }
            }
        }
    }
    scan.prose = prose;

    // 3. Interwiki
    scan.interwiki = scan_interwiki(wikitext, existing_state);

    // 4. <ref> tags
    scan.refs = scan_ref_tags(wikitext, game_id, &logic, existing_state);

    scan
}

fn scan_wikilinks(
    wikitext: &str,
    game_id: &str,
    db: &DatabaseService,
    glossary: &GlossaryService,
    existing_state: Option<&AssistantState>,
) -> Vec<WikilinkEntry> {
    static RX_WL: OnceLock<Regex> = OnceLock::new();
    let rx = RX_WL.get_or_init(|| Regex::new(r"\[\[([^\]|#\r\n]+)(?:#[^\]|\r\n]*)?(?:\|([^\]\r\n]*))?\]\]").unwrap());

    let mut order: Vec<String> = Vec::new();
    let mut counts: HashMap<String, (String, Option<String>, usize)> = HashMap::new();

    for caps in rx.captures_iter(wikitext) {
        let target = caps[1].trim();
        if target.is_empty() {
            continue;
        }
        let low = target.to_lowercase();
        if is_skipped_link_prefix(&low) || is_filename_token(target) {
            continue;
        }
        let display = caps
            .get(2)
            .map(|m| m.as_str().trim().to_string())
            .filter(|s| !s.is_empty());

        if let Some(e) = counts.get_mut(&low) {
            e.2 += 1;
        } else {
            order.push(low.clone());
            counts.insert(low, (target.to_string(), display, 1));
        }
    }

    let targets: Vec<String> = order
        .iter()
        .filter_map(|k| counts.get(k).map(|(t, _, _)| t.clone()))
        .collect();
    let bulk = db.get_bulk_translations(Some(game_id), &targets, "en_to_vi");
    let bulk_ci: HashMap<String, String> = bulk
        .into_iter()
        .map(|(k, v)| (k.to_lowercase(), v))
        .collect();

    let mut entries = Vec::with_capacity(order.len());
    for low in order {
        let (target, display, occurrences) = counts.remove(&low).unwrap();
        let saved = existing_state.and_then(|st| {
            st.wikilink_map
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&target))
                .map(|(_, v)| v.clone())
        });
        let applied = existing_state.is_some_and(|st| {
            st.wikilink_replaced
                .iter()
                .any(|x| x.eq_ignore_ascii_case(&target))
        });

        let auto_hit = glossary
            .lookup_ci(&target)
            .map(String::from)
            .or_else(|| bulk_ci.get(&low).cloned());
        let matched_db = auto_hit.is_some();
        let draft_vi = saved.or(auto_hit).unwrap_or_default();

        entries.push(WikilinkEntry {
            target,
            display,
            draft_vi,
            matched_db,
            applied,
            ai_filled: false,
            occurrences,
        });
    }
    entries
}

fn scan_structured_lines(
    wikitext: &str,
    game_id: &str,
    db: &DatabaseService,
    glossary: &GlossaryService,
    rules: &AssistantRuleService,
    logic: &LogicService<'_>,
    existing_state: Option<&AssistantState>,
) -> (
    Vec<InfoboxEntry>,
    Vec<TemplateEntry>,
    Vec<AutoRuleEntry>,
    Vec<ProseEntry>,
) {
    static RX_PARAM: OnceLock<Regex> = OnceLock::new();
    static RX_SKIP_INFOBOX_KEY: OnceLock<Regex> = OnceLock::new();
    let rx_param = RX_PARAM.get_or_init(|| Regex::new(r"^\|\s*([^=]+?)\s*=\s*(.+)$").unwrap());
    let rx_skip_ib = RX_SKIP_INFOBOX_KEY.get_or_init(|| {
        Regex::new(r"(?i)^(?:image\d*|file\d*|icon\d*|id|rarity|width|height|size|color|bg|align|class|style|link|sort|release|version|uid|code)$").unwrap()
    });

    let mut infobox = Vec::new();
    let mut templates = Vec::new();
    let mut auto_rules = Vec::new();
    let mut prose = Vec::new();

    let mut tracker = TemplateTracker::default();
    let mut in_table = false;
    let mut in_comment = false;
    let mut in_gallery = false;

    for (idx, raw_line) in wikitext.lines().enumerate() {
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
        let low = tr.to_lowercase();
        if low.starts_with("<gallery") {
            in_gallery = true;
            continue;
        }
        if low.starts_with("</gallery") {
            in_gallery = false;
            continue;
        }
        if in_gallery {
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
            continue;
        }

        let current_tmpl = tracker.current_template().map(String::from);
        tracker.track_line(tr);

        // Infobox parameter block
        if let Some(ref ct) = current_tmpl {
            let ct_low = ct.to_lowercase();
            if ct_low.contains("infobox") {
                if let Some(caps) = rx_param.captures(tr) {
                    let key = caps[1].trim().to_string();
                    let val = caps[2].trim().to_string();
                    if !rx_skip_ib.is_match(&key)
                        && !is_filename_token(&val)
                        && has_translatable_letters(&val)
                    {
                        let draft_key = format!("{line_num}:{key}");
                        let saved = existing_state
                            .and_then(|s| s.infobox_drafts.get(&draft_key).or_else(|| s.infobox_drafts.get(&key)))
                            .cloned();
                        let applied = existing_state.is_some_and(|s| {
                            s.infobox_applied.contains(&draft_key) || s.infobox_applied.contains(&key)
                        });
                        let auto = auto_translate_value(&val, game_id, db, glossary, logic);
                        let matched_db = auto.is_some();
                        infobox.push(InfoboxEntry {
                            key,
                            line_number: line_num,
                            raw_line: raw_line.to_string(),
                            source_val: val,
                            draft_vi: saved.or(auto).unwrap_or_default(),
                            matched_db,
                            applied,
                            ai_filled: false,
                        });
                    }
                }
                continue;
            }
        }

        // Auto Rules check (headers, steps, battle, dialogue, template params)
        if let Some((extracted, rule)) = rules.match_line(raw_line, current_tmpl.as_deref()) {
            if is_filename_token(&extracted) {
                continue;
            }
            let line_key = line_num.to_string();
            let saved = existing_state
                .and_then(|s| s.auto_drafts.get(&line_key))
                .cloned();
            let applied = existing_state.is_some_and(|s| s.auto_applied.contains(&(line_num as i32)));

            let auto = match rule.id.as_str() {
                "rule_header" => {
                    let t = logic.process_header_line(raw_line, game_id, "en_to_vi");
                    (t != raw_line).then_some(t)
                }
                "rule_dialogue" => {
                    let t = logic.process_dialogue_line_optimized(raw_line, game_id, "en_to_vi", false);
                    (t != raw_line).then_some(t)
                }
                _ => auto_translate_value(&extracted, game_id, db, glossary, logic),
            };
            let matched_db = auto.is_some();
            auto_rules.push(AutoRuleEntry {
                line_number: line_num,
                rule_id: rule.id,
                rule_name: rule.name,
                badge: rule.badge,
                badge_color: rule.badge_color,
                raw_line: raw_line.to_string(),
                source_text: extracted,
                draft_vi: saved.or(auto).unwrap_or_default(),
                matched_db,
                applied,
                ai_filled: false,
            });
            continue;
        }

        // Non-infobox Template parameters (5-column Template table)
        if let Some(ref ct) = current_tmpl {
            if !rules.is_template_excluded(ct, Some(tr))
                && !ct.to_lowercase().contains("other languages")
                && !ct.to_lowercase().contains("otherlang")
            {
                if let Some(caps) = rx_param.captures(tr) {
                    let key = caps[1].trim().to_string();
                    let val = caps[2].trim().to_string();
                    if !rx_skip_ib.is_match(&key)
                        && !is_filename_token(&val)
                        && has_translatable_letters(&val)
                    {
                        let tkey = format!("{line_num}:{ct}:{key}");
                        let saved = existing_state
                            .and_then(|s| s.template_drafts.get(&tkey))
                            .cloned();
                        let applied = existing_state.is_some_and(|s| s.template_applied.contains(&tkey));
                        let auto = auto_translate_value(&val, game_id, db, glossary, logic);
                        let matched_db = auto.is_some();
                        templates.push(TemplateEntry {
                            template_name: ct.clone(),
                            param_key: key,
                            line_number: line_num,
                            raw_line: raw_line.to_string(),
                            source_val: val,
                            draft_vi: saved.or(auto).unwrap_or_default(),
                            matched_db,
                            applied,
                            ai_filled: false,
                        });
                    }
                }
            }
            continue;
        }

        // Skip top-level templates, categories, interwiki, HRs, section tags
        if tracker.depth() > 0
            || tr.starts_with(['{', '}', '!', '|', '=', '<', '_'])
            || tr.starts_with("---")
            || (tr.starts_with("[[") && tr.ends_with("]]") && is_standalone_meta_link(tr))
            || is_dialogue_line(tr)
            || tr.trim_start_matches([':', ' ']).starts_with('#')
        {
            continue;
        }

        if !is_filename_token(tr) && has_translatable_letters(tr) {
            let line_key = line_num.to_string();
            let saved = existing_state
                .and_then(|s| s.prose_drafts.get(&line_key))
                .cloned()
                .unwrap_or_default();
            let applied = existing_state.is_some_and(|s| s.prose_applied.contains(&(line_num as i32)));
            prose.push(ProseEntry {
                line_number: line_num,
                category: strings::core_assistant::CATEGORY_PARAGRAPH.to_string(),
                raw_line: raw_line.to_string(),
                source_text: tr.to_string(),
                draft_vi: saved,
                applied,
                ai_filled: false,
                pills: Vec::new(),
            });
        }
    }

    (infobox, templates, auto_rules, prose)
}

fn scan_interwiki(wikitext: &str, existing_state: Option<&AssistantState>) -> Vec<InterwikiEntry> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for (code, title) in extract_interwiki_from_other_languages(wikitext) {
        if seen.insert(code.clone()) {
            let draft = existing_state
                .and_then(|s| s.interwiki_drafts.get(&code))
                .cloned()
                .unwrap_or(title);
            let applied = existing_state.is_some_and(|s| s.interwiki_applied.contains(&code));
            out.push(InterwikiEntry {
                lang_code: code,
                title: draft,
                enabled: true,
                applied,
            });
        }
    }

    // Also inspect existing [[lang:Title]] lines
    static RX_IW: OnceLock<Regex> = OnceLock::new();
    let rx = RX_IW.get_or_init(|| Regex::new(r"^\[\[([a-zA-Z-]{2,5}):([^\]\r\n]+)\]\]$").unwrap());
    for line in wikitext.lines() {
        if let Some(caps) = rx.captures(line.trim()) {
            let code = caps[1].to_lowercase();
            if KNOWN_INTERWIKI_CODES.contains(&code.as_str()) && seen.insert(code.clone()) {
                let applied = existing_state.is_some_and(|s| s.interwiki_applied.contains(&code));
                out.push(InterwikiEntry {
                    lang_code: code,
                    title: caps[2].trim().to_string(),
                    enabled: true,
                    applied,
                });
            }
        }
    }
    out
}

fn scan_ref_tags(
    wikitext: &str,
    game_id: &str,
    logic: &LogicService<'_>,
    existing_state: Option<&AssistantState>,
) -> Vec<RefEntry> {
    static RX_REF: OnceLock<Regex> = OnceLock::new();
    let rx = RX_REF.get_or_init(|| Regex::new(r"(?is)<ref\b[^>]*>(.*?)</ref>").unwrap());
    let mut out = Vec::new();

    for (idx, caps) in rx.captures_iter(wikitext).enumerate() {
        let full = caps[0].to_string();
        let inner = caps[1].trim().to_string();
        if inner.is_empty() || is_filename_token(&inner) {
            continue;
        }
        let key = idx.to_string();
        let saved = existing_state
            .and_then(|s| s.ref_drafts.get(&key))
            .cloned()
            .unwrap_or_else(|| {
                let auto = logic.translate_wikilinks_in_string(&inner, game_id, "en_to_vi");
                if auto != inner { auto } else { String::new() }
            });
        let applied = existing_state.is_some_and(|s| s.ref_applied.contains(&key));
        out.push(RefEntry {
            index: idx,
            full_tag: full,
            inner_en: inner,
            draft_vi: saved,
            applied,
            ai_filled: false,
        });
    }
    out
}

fn auto_translate_value(
    val: &str,
    game_id: &str,
    db: &DatabaseService,
    glossary: &GlossaryService,
    logic: &LogicService<'_>,
) -> Option<String> {
    let trimmed = val.trim();
    if trimmed.is_empty() || is_filename_token(trimmed) {
        return None;
    }
    if let Some(g) = glossary.lookup_ci(trimmed) {
        return Some(g.to_string());
    }
    if let Some(hit) = db.get_translation_by_source_text(Some(game_id), trimmed, "en_to_vi") {
        if !hit.eq_ignore_ascii_case(trimmed) {
            return Some(hit);
        }
    }
    let iq = logic.translate_item_quantity_list(trimmed, game_id, "en_to_vi");
    if !iq.eq_ignore_ascii_case(trimmed) {
        return Some(iq);
    }
    if let Some(fts) = logic.lookup_with_fts(trimmed, game_id, "en_to_vi", false) {
        if !fts.eq_ignore_ascii_case(trimmed) {
            return Some(fts);
        }
    }
    let wl = logic.translate_wikilinks_in_string(trimmed, game_id, "en_to_vi");
    if wl != trimmed {
        return Some(wl);
    }
    if trimmed.contains(';') {
        let parts: Vec<&str> = trimmed.split(';').collect();
        if parts.len() > 1 {
            let mut out = Vec::with_capacity(parts.len());
            let mut any_changed = false;
            for part in parts {
                let p_trim = part.trim();
                if p_trim.is_empty() {
                    out.push(String::new());
                    continue;
                }
                if let Some(tr) = auto_translate_value(p_trim, game_id, db, glossary, logic) {
                    if !tr.eq_ignore_ascii_case(p_trim) {
                        any_changed = true;
                    }
                    out.push(tr);
                } else {
                    out.push(p_trim.to_string());
                }
            }
            if any_changed {
                return Some(out.join(";"));
            }
        }
    }
    None
}

// ---------- Apply Functions ----------

pub fn apply_wikilinks(wikitext: &str, entries: &[WikilinkEntry]) -> String {
    let map: HashMap<String, &str> = entries
        .iter()
        .filter(|e| !e.draft_vi.trim().is_empty())
        .map(|e| (e.target.to_lowercase(), e.draft_vi.trim()))
        .collect();
    if map.is_empty() {
        return wikitext.to_string();
    }
    static RX_WL: OnceLock<Regex> = OnceLock::new();
    let rx = RX_WL.get_or_init(|| Regex::new(r"\[\[([^\]|#\r\n]+)(#[^\]|\r\n]*)?(?:\|([^\]\r\n]*))?\]\]").unwrap());

    rx.replace_all(wikitext, |caps: &regex::Captures<'_>| {
        let target = caps[1].trim();
        if is_skipped_link_prefix(&target.to_lowercase()) || is_filename_token(target) {
            return caps[0].to_string();
        }
        let anchor = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        let display = caps.get(3).map(|m| m.as_str());
        if let Some(&vi) = map.get(&target.to_lowercase()) {
            if let Some(disp) = display {
                let new_disp = map
                    .get(&disp.trim().to_lowercase())
                    .copied()
                    .unwrap_or(vi);
                if new_disp.eq_ignore_ascii_case(vi) && anchor.is_empty() {
                    format!("[[{vi}]]")
                } else {
                    format!("[[{vi}{anchor}|{new_disp}]]")
                }
            } else {
                format!("[[{vi}{anchor}]]")
            }
        } else {
            caps[0].to_string()
        }
    })
    .into_owned()
}

pub fn apply_line_replacements(
    wikitext: &str,
    replacements: &HashMap<usize, (String, String)>,
) -> String {
    if replacements.is_empty() {
        return wikitext.to_string();
    }
    let lines: Vec<String> = wikitext
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let ln = i + 1;
            if let Some((src, dst)) = replacements.get(&ln) {
                if !dst.trim().is_empty() {
                    if line.contains(src.as_str()) {
                        return line.replacen(src.as_str(), dst.trim(), 1);
                    }
                    return dst.trim().to_string();
                }
            }
            line.to_string()
        })
        .collect();
    lines.join("\n")
}

pub fn apply_infobox(wikitext: &str, entries: &[InfoboxEntry]) -> String {
    let map: HashMap<usize, (String, String)> = entries
        .iter()
        .filter(|e| !e.draft_vi.trim().is_empty())
        .map(|e| {
            let safe = restore_original_filenames(&e.source_val, &e.draft_vi);
            (e.line_number, (e.source_val.clone(), safe))
        })
        .collect();
    apply_line_replacements(wikitext, &map)
}

pub fn apply_templates(wikitext: &str, entries: &[TemplateEntry]) -> String {
    let map: HashMap<usize, (String, String)> = entries
        .iter()
        .filter(|e| !e.draft_vi.trim().is_empty())
        .map(|e| {
            let safe = restore_original_filenames(&e.source_val, &e.draft_vi);
            (e.line_number, (e.source_val.clone(), safe))
        })
        .collect();
    apply_line_replacements(wikitext, &map)
}

pub fn apply_auto_rules(wikitext: &str, entries: &[AutoRuleEntry]) -> String {
    let map: HashMap<usize, (String, String)> = entries
        .iter()
        .filter(|e| !e.draft_vi.trim().is_empty())
        .map(|e| {
            let src = if e.rule_id == "rule_header" || e.rule_id == "rule_dialogue" {
                e.raw_line.clone()
            } else {
                e.source_text.clone()
            };
            let safe = restore_original_filenames(&src, &e.draft_vi);
            (e.line_number, (src, safe))
        })
        .collect();
    apply_line_replacements(wikitext, &map)
}

pub fn apply_prose(wikitext: &str, entries: &[ProseEntry]) -> String {
    let map: HashMap<usize, (String, String)> = entries
        .iter()
        .filter(|e| !e.draft_vi.trim().is_empty())
        .map(|e| {
            let safe = restore_original_filenames(&e.source_text, &e.draft_vi);
            (e.line_number, (e.source_text.clone(), safe))
        })
        .collect();
    apply_line_replacements(wikitext, &map)
}

pub fn apply_refs(wikitext: &str, entries: &[RefEntry]) -> String {
    let mut out = wikitext.to_string();
    for entry in entries {
        let vi = entry.draft_vi.trim();
        if vi.is_empty() {
            continue;
        }
        let safe = restore_original_filenames(&entry.inner_en, vi);
        let replaced_tag = entry.full_tag.replacen(&entry.inner_en, &safe, 1);
        out = out.replacen(&entry.full_tag, &replaced_tag, 1);
    }
    out
}

pub fn apply_interwiki(wikitext: &str, entries: &[InterwikiEntry]) -> String {
    let active: Vec<&InterwikiEntry> = entries
        .iter()
        .filter(|e| e.enabled && !e.lang_code.trim().is_empty() && !e.title.trim().is_empty())
        .collect();
    if active.is_empty() {
        return wikitext.to_string();
    }

    static RX_IW: OnceLock<Regex> = OnceLock::new();
    let rx = RX_IW.get_or_init(|| Regex::new(r"^\[\[([a-zA-Z-]{2,5}):([^\]\r\n]+)\]\]$").unwrap());

    let mut kept: Vec<&str> = wikitext
        .lines()
        .filter(|line| {
            let tr = line.trim();
            if let Some(c) = rx.captures(tr) {
                !KNOWN_INTERWIKI_CODES.contains(&c[1].to_lowercase().as_str())
            } else {
                true
            }
        })
        .collect();

    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }

    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    for (idx, e) in active.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&format!("[[{}:{}]]", e.lang_code.trim(), e.title.trim()));
    }
    out
}

// ---------- Wikilink Pill Insertion / Word-Count Replacement (1..=15) ----------

/// Inserts or replaces trailing `word_count` words (`1..=15`) of `current_vi` with `[[pill_vi]]`
/// (or swaps an untranslated `pill_en` occurrence if found inside `current_vi`).
pub fn apply_pill_to_text(
    current_vi: &str,
    pill_en: &str,
    pill_vi: &str,
    word_count: usize,
) -> String {
    let insert = format!("[[{}]]", pill_vi.trim());
    let trimmed = current_vi.trim_end();
    if trimmed.is_empty() {
        return insert;
    }

    // If the untranslated EN phrase is still inside `current_vi`, replace it cleanly first.
    if !pill_en.is_empty() {
        let low = trimmed.to_lowercase();
        let needle = pill_en.to_lowercase();
        if let Some(pos) = low.find(&needle) {
            if trimmed.is_char_boundary(pos) && trimmed.is_char_boundary(pos + needle.len()) {
                return format!("{}{insert}{}", &trimmed[..pos], &trimmed[pos + needle.len()..]);
            }
        }
    }

    let count = word_count.clamp(1, 15);
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() <= count {
        return insert;
    }
    let keep = words[..words.len() - count].join(" ");
    format!("{keep} {insert}")
}

// ---------- Bulk Prose Prompt Builder & Parser ----------

pub fn build_bulk_prose_prompt(
    custom_prompt: Option<&str>,
    prose: &[ProseEntry],
    glossary_hints: &[(String, String)],
) -> String {
    let header = custom_prompt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_BULK_PROSE_PROMPT);

    let mut out = String::from(header);

    if !glossary_hints.is_empty() {
        out.push_str(strings::core_assistant::BULK_GLOSSARY_HEADER);
        for (en, vi) in glossary_hints.iter().take(40) {
            out.push_str(&format!("- {en} => {vi}\n"));
        }
    }

    out.push_str(strings::core_assistant::BULK_TEXT_HEADER);
    for (idx, p) in prose.iter().enumerate() {
        out.push_str(&format!("[{}] {}\n", idx + 1, p.source_text));
    }
    out
}

/// Parses numbered LLM output (`[1] ...`, `1. ...`, `1) ...`) into 1-based index -> translated text.
pub fn parse_bulk_prose_output(raw: &str) -> BTreeMap<usize, String> {
    static RX_NUM: OnceLock<Regex> = OnceLock::new();
    let rx = RX_NUM.get_or_init(|| Regex::new(r"^\s*(?:\[(\d+)\]|(\d+)[.)])\s*(.+)$").unwrap());
    let mut map = BTreeMap::new();
    for line in raw.lines() {
        if let Some(caps) = rx.captures(line) {
            let num_str = caps
                .get(1)
                .or_else(|| caps.get(2))
                .map(|m| m.as_str())
                .unwrap_or("");
            if let Ok(n) = num_str.parse::<usize>() {
                let text = caps[3].trim();
                if n > 0 && !text.is_empty() {
                    map.insert(n, text.to_string());
                }
            }
        }
    }
    map
}

pub fn find_flag_lines(prose: &[ProseEntry], phrase: &str) -> Vec<i32> {
    let q = phrase.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    prose
        .iter()
        .filter(|p| {
            p.source_text.to_lowercase().contains(&q) || p.draft_vi.to_lowercase().contains(&q)
        })
        .map(|p| p.line_number as i32)
        .collect()
}

fn is_skipped_link_prefix(lower_target: &str) -> bool {
    if lower_target.starts_with("file:")
        || lower_target.starts_with("image:")
        || lower_target.starts_with("media:")
        || lower_target.starts_with("category:")
        || lower_target.starts_with("thể loại:")
        || lower_target.starts_with("tập tin:")
    {
        return true;
    }
    if let Some((prefix, _)) = lower_target.split_once(':') {
        if KNOWN_INTERWIKI_CODES.contains(&prefix) {
            return true;
        }
    }
    false
}

fn is_standalone_meta_link(tr: &str) -> bool {
    let inner = tr.trim_start_matches("[[").trim_end_matches("]]");
    is_skipped_link_prefix(&inner.to_lowercase())
}
