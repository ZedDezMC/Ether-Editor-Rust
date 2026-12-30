use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

use regex::Regex;

use crate::logic::KNOWN_INTERWIKI_CODES;
use crate::paths::{extract_filename_spans, is_filename_token};
use crate::rules::{TemplateTracker, has_translatable_letters};
use crate::strings::{self, core_lint as scl};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LintSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintIssue {
    pub severity: LintSeverity,
    pub code: &'static str,
    /// 1-indexed line number in the current buffer, if applicable.
    pub line: Option<usize>,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct LintReport {
    pub issues: Vec<LintIssue>,
}

impl LintReport {
    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == LintSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == LintSeverity::Warning)
            .count()
    }

    pub fn has_filename_mismatch(&self) -> bool {
        self.issues.iter().any(|i| i.code == "filename_mismatch")
    }

    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

/// Runs QA / lint checks on `current` wikitext, optionally comparing filenames and structure
/// against `source` (the original EN wikitext) when `source` is non-empty.
pub fn lint_wikitext(source: &str, current: &str) -> LintReport {
    let mut issues = Vec::new();
    let has_source = !source.trim().is_empty();

    let (clean_current, comment_issues) = strip_html_comments_with_checks(current);
    issues.extend(comment_issues);

    check_syntax(&clean_current, &mut issues);

    if has_source {
        let (clean_source, _) = strip_html_comments_with_checks(source);
        check_filename_parity(source, current, &mut issues);
        check_structural_parity(&clean_source, &clean_current, &mut issues);
    }

    check_categories_and_interwiki(&clean_current, &mut issues);
    check_leftover_english(&clean_current, &mut issues);

    issues.sort_by_key(|i| (i.severity, i.line.unwrap_or(usize::MAX)));
    LintReport { issues }
}

/// Replaces `<!-- ... -->` spans with spaces (preserving newlines so line numbers stay accurate)
/// and reports unclosed comments or stray closing tags.
fn strip_html_comments_with_checks(text: &str) -> (String, Vec<LintIssue>) {
    let mut out = String::with_capacity(text.len());
    let mut issues = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut comment_open_line: Option<usize> = None;

    while i < bytes.len() {
        if comment_open_line.is_none() {
            if bytes[i..].starts_with(b"<!--") {
                comment_open_line = Some(line);
                out.push_str("    ");
                i += 4;
                continue;
            }
            if bytes[i..].starts_with(b"-->") {
                issues.push(LintIssue {
                    severity: LintSeverity::Error,
                    code: "comment_unmatched_close",
                    line: Some(line),
                    message: scl::ERR_COMMENT_UNMATCHED_CLOSE.to_string(),
                });
                out.push_str("   ");
                i += 3;
                continue;
            }
            let ch = text[i..].chars().next().unwrap();
            if ch == '\n' {
                line += 1;
            }
            out.push(ch);
            i += ch.len_utf8();
        } else if bytes[i..].starts_with(b"-->") {
            comment_open_line = None;
            out.push_str("   ");
            i += 3;
        } else {
            let ch = text[i..].chars().next().unwrap();
            if ch == '\n' {
                line += 1;
                out.push('\n');
            } else {
                out.push(' ');
            }
            i += ch.len_utf8();
        }
    }

    if let Some(open_line) = comment_open_line {
        issues.push(LintIssue {
            severity: LintSeverity::Error,
            code: "comment_unclosed",
            line: Some(open_line),
            message: scl::ERR_COMMENT_UNCLOSED.to_string(),
        });
    }

    (out, issues)
}

fn check_syntax(clean: &str, issues: &mut Vec<LintIssue>) {
    let mut brace_stack: Vec<usize> = Vec::new();
    let mut bracket_stack: Vec<usize> = Vec::new();
    let mut table_stack: Vec<usize> = Vec::new();
    let mut ref_stack: Vec<usize> = Vec::new();

    for (idx, line) in clean.lines().enumerate() {
        let ln = idx + 1;
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i..].starts_with(b"{{") {
                brace_stack.push(ln);
                i += 2;
                continue;
            }
            if bytes[i..].starts_with(b"}}") {
                if brace_stack.pop().is_none() {
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        code: "brace_unmatched_close",
                        line: Some(ln),
                        message: scl::ERR_BRACE_UNMATCHED_CLOSE.to_string(),
                    });
                }
                i += 2;
                continue;
            }
            if bytes[i..].starts_with(b"[[") {
                bracket_stack.push(ln);
                i += 2;
                continue;
            }
            if bytes[i..].starts_with(b"]]") {
                if bracket_stack.pop().is_none() {
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        code: "bracket_unmatched_close",
                        line: Some(ln),
                        message: scl::ERR_BRACKET_UNMATCHED_CLOSE.to_string(),
                    });
                }
                i += 2;
                continue;
            }
            if bytes[i..].starts_with(b"{|") {
                table_stack.push(ln);
                i += 2;
                continue;
            }
            if bytes[i..].starts_with(b"|}") {
                if table_stack.pop().is_none() {
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        code: "table_unmatched_close",
                        line: Some(ln),
                        message: scl::ERR_TABLE_UNMATCHED_CLOSE.to_string(),
                    });
                }
                i += 2;
                continue;
            }
            i += 1;
        }

        // Bold/italic parity per line (skip pure table/template markers and <nowiki>)
        let check_line = strip_nowiki(line);
        let (bold_count, italic_count) = count_wiki_quotes(&check_line);
        if bold_count % 2 == 1 {
            issues.push(LintIssue {
                severity: LintSeverity::Error,
                code: "quote_bold_unclosed",
                line: Some(ln),
                message: scl::ERR_BOLD_UNBALANCED.to_string(),
            });
        }
        if italic_count % 2 == 1 {
            issues.push(LintIssue {
                severity: LintSeverity::Error,
                code: "quote_italic_unclosed",
                line: Some(ln),
                message: scl::ERR_ITALIC_UNBALANCED.to_string(),
            });
        }
    }

    for ln in brace_stack {
        issues.push(LintIssue {
            severity: LintSeverity::Error,
            code: "brace_unclosed",
            line: Some(ln),
            message: scl::ERR_BRACE_UNCLOSED.to_string(),
        });
    }
    for ln in bracket_stack {
        issues.push(LintIssue {
            severity: LintSeverity::Error,
            code: "bracket_unclosed",
            line: Some(ln),
            message: scl::ERR_BRACKET_UNCLOSED.to_string(),
        });
    }
    for ln in table_stack {
        issues.push(LintIssue {
            severity: LintSeverity::Error,
            code: "table_unclosed",
            line: Some(ln),
            message: scl::ERR_TABLE_UNCLOSED.to_string(),
        });
    }

    // <ref> ... </ref> parity
    static RX_REF_TAG: OnceLock<Regex> = OnceLock::new();
    let rx_ref = RX_REF_TAG.get_or_init(|| Regex::new(r"(?i)<(/?)ref\b([^>]*)>").unwrap());
    for caps in rx_ref.captures_iter(clean) {
        let m = caps.get(0).unwrap();
        let ln = byte_offset_to_line(clean, m.start());
        let is_close = !caps[1].is_empty();
        let attrs = caps[2].trim();
        let is_self_closing = !is_close && attrs.ends_with('/');
        if is_self_closing {
            continue;
        }
        if is_close {
            if ref_stack.pop().is_none() {
                issues.push(LintIssue {
                    severity: LintSeverity::Error,
                    code: "ref_unmatched_close",
                    line: Some(ln),
                    message: scl::ERR_REF_UNMATCHED_CLOSE.to_string(),
                });
            }
        } else {
            ref_stack.push(ln);
        }
    }
    for ln in ref_stack {
        issues.push(LintIssue {
            severity: LintSeverity::Error,
            code: "ref_unclosed",
            line: Some(ln),
            message: scl::ERR_REF_UNCLOSED.to_string(),
        });
    }
}

fn strip_nowiki(line: &str) -> String {
    static RX_NOWIKI: OnceLock<Regex> = OnceLock::new();
    let rx = RX_NOWIKI.get_or_init(|| Regex::new(r"(?i)<nowiki>.*?</nowiki>").unwrap());
    rx.replace_all(line, "").into_owned()
}

fn count_wiki_quotes(line: &str) -> (usize, usize) {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    let mut bold = 0usize;
    let mut italic = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            let mut run = 0usize;
            while i + run < bytes.len() && bytes[i + run] == b'\'' {
                run += 1;
            }
            match run {
                2 => italic += 1,
                3 => bold += 1,
                5 => {
                    bold += 1;
                    italic += 1;
                }
                _ => {}
            }
            i += run;
        } else {
            i += 1;
        }
    }
    (bold, italic)
}

fn check_filename_parity(source: &str, current: &str, issues: &mut Vec<LintIssue>) {
    let src_spans = extract_filename_spans(source);
    if src_spans.is_empty() {
        return;
    }
    let cur_spans = extract_filename_spans(current);

    let mut src_by_ext: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (s, e, ext) in &src_spans {
        src_by_ext.entry(ext.clone()).or_default().push(&source[*s..*e]);
    }
    let mut cur_by_ext: BTreeMap<String, Vec<(usize, &str)>> = BTreeMap::new();
    for (s, e, ext) in &cur_spans {
        cur_by_ext
            .entry(ext.clone())
            .or_default()
            .push((*s, &current[*s..*e]));
    }

    for (ext, src_files) in &src_by_ext {
        let cur_files = cur_by_ext.get(ext).map(Vec::as_slice).unwrap_or(&[]);
        for (idx, orig) in src_files.iter().enumerate() {
            match cur_files.get(idx) {
                Some((offset, found)) if found != orig => {
                    let ln = byte_offset_to_line(current, *offset);
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        code: "filename_mismatch",
                        line: Some(ln),
                        message: strings::fmt(
                            scl::ERR_FILENAME_RENAMED,
                            &[("orig", orig), ("found", found)],
                        ),
                    });
                }
                None => {
                    issues.push(LintIssue {
                        severity: LintSeverity::Error,
                        code: "filename_mismatch",
                        line: None,
                        message: strings::fmt(scl::ERR_FILENAME_MISSING, &[("orig", orig)]),
                    });
                }
                _ => {}
            }
        }
    }
}

fn check_structural_parity(source: &str, current: &str, issues: &mut Vec<LintIssue>) {
    // 1. <ref> tag count parity (both paired opening tags and self-closing tags)
    static RX_REF_OPEN: OnceLock<Regex> = OnceLock::new();
    let rx_ref_open = RX_REF_OPEN.get_or_init(|| Regex::new(r"(?i)<ref\b[^>]*>").unwrap());
    let src_refs = rx_ref_open.find_iter(source).count();
    let cur_refs = rx_ref_open.find_iter(current).count();
    if src_refs != cur_refs {
        let s = src_refs.to_string();
        let c = cur_refs.to_string();
        issues.push(LintIssue {
            severity: LintSeverity::Warning,
            code: "ref_count_mismatch",
            line: None,
            message: strings::fmt(scl::WARN_REF_COUNT_MISMATCH, &[("src", &s), ("cur", &c)]),
        });
    }

    // 2. All templates parity (including {{Other Languages}})
    let src_tmpls = count_templates(source);
    let cur_tmpls = count_templates(current);
    for (name, (display, src_cnt, _)) in &src_tmpls {
        let cur_cnt = cur_tmpls.get(name).map(|v| v.1).unwrap_or(0);
        if cur_cnt < *src_cnt {
            let s = src_cnt.to_string();
            let c = cur_cnt.to_string();
            issues.push(LintIssue {
                severity: LintSeverity::Warning,
                code: "template_missing",
                line: None,
                message: strings::fmt(
                    scl::WARN_TEMPLATE_MISSING,
                    &[("name", display), ("src", &s), ("cur", &c)],
                ),
            });
        }
    }
    for (name, (display, cur_cnt, first_ln)) in &cur_tmpls {
        let src_cnt = src_tmpls.get(name).map(|v| v.1).unwrap_or(0);
        if *cur_cnt > src_cnt {
            let s = src_cnt.to_string();
            let c = cur_cnt.to_string();
            issues.push(LintIssue {
                severity: LintSeverity::Warning,
                code: "template_extra",
                line: Some(*first_ln),
                message: strings::fmt(
                    scl::WARN_TEMPLATE_EXTRA,
                    &[("name", display), ("src", &s), ("cur", &c)],
                ),
            });
        }
    }

    // 3. All infobox / template parameter keys parity (including {{Other Languages}})
    let src_keys = collect_template_param_keys(source);
    let cur_keys = collect_template_param_keys(current);
    for ((tmpl, key), (display_tmpl, display_key, _)) in &src_keys {
        if !cur_keys.contains_key(&(tmpl.clone(), key.clone())) {
            issues.push(LintIssue {
                severity: LintSeverity::Warning,
                code: "param_key_missing",
                line: None,
                message: strings::fmt(
                    scl::WARN_PARAM_MISSING,
                    &[("tmpl", display_tmpl), ("key", display_key)],
                ),
            });
        }
    }
    for ((tmpl, key), (display_tmpl, display_key, first_ln)) in &cur_keys {
        if !src_keys.contains_key(&(tmpl.clone(), key.clone())) {
            issues.push(LintIssue {
                severity: LintSeverity::Warning,
                code: "param_key_extra",
                line: Some(*first_ln),
                message: strings::fmt(
                    scl::WARN_PARAM_EXTRA,
                    &[("tmpl", display_tmpl), ("key", display_key)],
                ),
            });
        }
    }
}

fn count_templates(text: &str) -> BTreeMap<String, (String, usize, usize)> {
    static RX_TMPL: OnceLock<Regex> = OnceLock::new();
    let rx = RX_TMPL.get_or_init(|| Regex::new(r"\{\{\s*([A-Za-z0-9 _\-/]+)").unwrap());
    let mut map: BTreeMap<String, (String, usize, usize)> = BTreeMap::new();
    for caps in rx.captures_iter(text) {
        let m = caps.get(1).unwrap();
        let display = m.as_str().trim();
        if display.is_empty() {
            continue;
        }
        let key = display.to_lowercase();
        let ln = byte_offset_to_line(text, m.start());
        map.entry(key)
            .and_modify(|v| v.1 += 1)
            .or_insert_with(|| (display.to_string(), 1, ln));
    }
    map
}

fn collect_template_param_keys(
    text: &str,
) -> BTreeMap<(String, String), (String, String, usize)> {
    static RX_PARAM: OnceLock<Regex> = OnceLock::new();
    let rx_param = RX_PARAM.get_or_init(|| Regex::new(r"^\|\s*([A-Za-z0-9_\- ]+?)\s*=").unwrap());
    let mut tracker = TemplateTracker::default();
    let mut map: BTreeMap<(String, String), (String, String, usize)> = BTreeMap::new();

    for (idx, line) in text.lines().enumerate() {
        let ln = idx + 1;
        let tr = line.trim();
        let cur_tmpl = tracker.current_template().map(|t| t.to_string());
        if let Some(ref tmpl) = cur_tmpl {
            if let Some(caps) = rx_param.captures(tr) {
                let key_display = caps[1].trim();
                if !key_display.is_empty() {
                    map.entry((tmpl.to_lowercase(), key_display.to_lowercase()))
                        .or_insert_with(|| (tmpl.clone(), key_display.to_string(), ln));
                }
            }
        }
        tracker.track_line(line);
    }
    map
}

fn check_categories_and_interwiki(clean: &str, issues: &mut Vec<LintIssue>) {
    static RX_LINK: OnceLock<Regex> = OnceLock::new();
    let rx = RX_LINK
        .get_or_init(|| Regex::new(r"\[\[([A-Za-zÀ-ỹ _\-]+):([^\]|#\r\n]+)(?:[^\]]*)\]\]").unwrap());

    let non_interwiki: HashSet<&'static str> = [
        "file",
        "image",
        "media",
        "category",
        "thể loại",
        "template",
        "bản mẫu",
        "wikipedia",
        "special",
        "help",
        "user",
        "talk",
        "module",
        "draft",
        "portal",
        "project",
        "mediawiki",
    ]
    .into_iter()
    .collect();

    let mut seen_cats: HashMap<String, usize> = HashMap::new();
    let mut seen_iw: HashMap<String, usize> = HashMap::new();

    for (idx, line) in clean.lines().enumerate() {
        let ln = idx + 1;
        let tr = line.trim();
        for caps in rx.captures_iter(line) {
            let ns_raw = caps[1].trim();
            let ns_low = ns_raw.to_lowercase();
            let target = caps[2].trim();

            if ns_low == "category" || ns_low == "thể loại" {
                let cat_key = target.to_lowercase();
                if let Some(first_ln) = seen_cats.get(&cat_key) {
                    let first_s = first_ln.to_string();
                    issues.push(LintIssue {
                        severity: LintSeverity::Warning,
                        code: "category_duplicate",
                        line: Some(ln),
                        message: strings::fmt(
                            scl::WARN_CATEGORY_DUPLICATE,
                            &[("name", target), ("first", &first_s)],
                        ),
                    });
                } else {
                    seen_cats.insert(cat_key, ln);
                }
                continue;
            }

            if non_interwiki.contains(ns_low.as_str()) {
                continue;
            }

            let is_standalone = tr == caps[0].trim();
            if KNOWN_INTERWIKI_CODES.contains(&ns_low.as_str()) {
                if let Some(first_ln) = seen_iw.get(&ns_low) {
                    let first_s = first_ln.to_string();
                    issues.push(LintIssue {
                        severity: LintSeverity::Warning,
                        code: "interwiki_duplicate",
                        line: Some(ln),
                        message: strings::fmt(
                            scl::WARN_INTERWIKI_DUPLICATE,
                            &[("code", ns_raw), ("first", &first_s)],
                        ),
                    });
                } else {
                    seen_iw.insert(ns_low, ln);
                }
            } else if is_standalone
                && (2..=5).contains(&ns_low.len())
                && ns_low
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || c == '-')
            {
                issues.push(LintIssue {
                    severity: LintSeverity::Warning,
                    code: "interwiki_invalid",
                    line: Some(ln),
                    message: strings::fmt(scl::WARN_INTERWIKI_INVALID, &[("code", ns_raw)]),
                });
            }
        }
    }
}

fn check_leftover_english(clean: &str, issues: &mut Vec<LintIssue>) {
    static RX_FILE_LINK: OnceLock<Regex> = OnceLock::new();
    let rx_file = RX_FILE_LINK
        .get_or_init(|| Regex::new(r"(?i)\[\[(?:File|Image|Media):[^\]]+\]\]").unwrap());
    static RX_URL: OnceLock<Regex> = OnceLock::new();
    let rx_url = RX_URL.get_or_init(|| Regex::new(r"https?://\S+").unwrap());
    static RX_TMPL_TAG: OnceLock<Regex> = OnceLock::new();
    let rx_tmpl_tag = RX_TMPL_TAG.get_or_init(|| Regex::new(r"\{\{[^{}]*\}\}").unwrap());

    let mut tracker = TemplateTracker::default();
    for (idx, line) in clean.lines().enumerate() {
        let ln = idx + 1;
        let tr = line.trim();
        let in_other_langs = tracker
            .current_template()
            .is_some_and(|t| {
                let l = t.to_lowercase();
                l.contains("other languages") || l.contains("otherlang")
            });
        tracker.track_line(line);

        if in_other_langs
            || tr.is_empty()
            || tr.starts_with(['{', '}', '!', '|', '=', '_', '<'])
            || tr.starts_with("---")
            || is_filename_token(tr)
        {
            continue;
        }
        // Skip pure metadata links like [[Category:...]] / [[en:...]]
        if tr.starts_with("[[") && tr.ends_with("]]") && !tr[2..tr.len() - 2].contains("[[") {
            let inner = &tr[2..tr.len() - 2];
            if let Some((prefix, _)) = inner.split_once(':') {
                let p = prefix.trim().to_lowercase();
                if matches!(p.as_str(), "category" | "thể loại" | "file" | "image" | "media")
                    || KNOWN_INTERWIKI_CODES.contains(&p.as_str())
                {
                    continue;
                }
            }
        }

        let stripped = rx_file.replace_all(tr, "");
        let stripped = rx_url.replace_all(&stripped, "");
        let stripped = rx_tmpl_tag.replace_all(&stripped, "");
        let stripped = stripped.trim();

        if stripped.is_empty() || is_filename_token(stripped) || !has_translatable_letters(stripped)
        {
            continue;
        }
        if has_vietnamese_diacritics(stripped) {
            continue;
        }

        let en_words = stripped
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|w| w.len() >= 2)
            .count();
        if en_words >= 3 {
            let snippet = truncate_chars(stripped, 64);
            issues.push(LintIssue {
                severity: LintSeverity::Warning,
                code: "leftover_en",
                line: Some(ln),
                message: strings::fmt(scl::WARN_LEFTOVER_EN, &[("snippet", &snippet)]),
            });
        }
    }
}

fn has_vietnamese_diacritics(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c,
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
                | 'ẩ' | 'ẫ' | 'ậ' | 'đ' | 'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể'
                | 'ễ' | 'ệ' | 'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô'
                | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' | 'ù' | 'ú'
                | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'ỳ' | 'ý' | 'ỷ' | 'ỹ'
                | 'ỵ' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ'
                | 'Â' | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' | 'Đ' | 'È' | 'É' | 'Ẻ' | 'Ẽ' | 'Ẹ'
                | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' | 'Ò'
                | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ơ' | 'Ờ'
                | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' | 'Ù' | 'Ú' | 'Ủ' | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ'
                | 'Ử' | 'Ữ' | 'Ự' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ'
        )
    })
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{out}…")
    } else {
        out
    }
}

fn byte_offset_to_line(text: &str, offset: usize) -> usize {
    let end = offset.min(text.len());
    text.as_bytes()[..end]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}
