use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Directory containing the running executable (mirrors C# `AppDomain.CurrentDomain.BaseDirectory`).
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// Walks parent directories from `start` (or `exe_dir()`) until finding the project root.
pub fn resolve_project_root(start: Option<&Path>) -> PathBuf {
    let base = start
        .map(Path::to_path_buf)
        .unwrap_or_else(exe_dir);

    let mut cur = Some(base.as_path());
    while let Some(dir) = cur {
        if is_project_root(dir) {
            return dir.to_path_buf();
        }
        cur = dir.parent();
    }

    // Fallback: walk from current working directory only when caller passed `None` (e.g. dev `cargo run`)
    if start.is_none() {
        if let Ok(cwd) = std::env::current_dir() {
            let mut cur = Some(cwd.as_path());
            while let Some(dir) = cur {
                if is_project_root(dir) {
                    return dir.to_path_buf();
                }
                cur = dir.parent();
            }
        }
    }

    base
}

fn is_project_root(dir: &Path) -> bool {
    dir.join("gamedata").is_dir()
        || dir.join("data").join("priority_glossary.json").is_file()
        || dir.join("db").join("bot_data.db").is_file()
        || dir.join("EtherEditorNative.sln").is_file()
        || dir.join("legacy-csharp").join("EtherEditorNative.sln").is_file()
}

/// Reads UTF-8 text and strips optional UTF-8 BOM (`\u{FEFF}`) written by .NET Framework.
pub fn read_text_strip_bom(path: &Path) -> io::Result<String> {
    let raw = fs::read_to_string(path)?;
    Ok(raw.strip_prefix('\u{FEFF}').unwrap_or(&raw).to_string())
}

/// Atomically writes UTF-8 text via `<target>.tmp` and rename (Windows-safe replace).
pub fn write_text_atomic(target: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut tmp = target.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp_path = PathBuf::from(tmp);

    fs::write(&tmp_path, content.as_bytes())?;

    match fs::rename(&tmp_path, target) {
        Ok(()) => Ok(()),
        Err(_) => {
            // On Windows, `fs::rename` fails if destination exists on some filesystems/handles.
            if target.exists() {
                let _ = fs::remove_file(target);
            }
            fs::rename(&tmp_path, target)
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

/// Unicode word-character predicate matching .NET `[\w\p{L}\p{N}]`.
#[inline]
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Case-insensitive whole-word check equivalent to `(?<![\w\p{L}\p{N}])query(?![\w\p{L}\p{N}])`.
pub fn has_whole_word_ci(text: &str, query: &str) -> bool {
    if text.is_empty() || query.is_empty() {
        return false;
    }
    let text_lower = text.to_lowercase();
    let query_lower = query.to_lowercase();
    if query_lower.is_empty() {
        return false;
    }

    let mut search_from = 0;
    while let Some(rel) = text_lower[search_from..].find(&query_lower) {
        let start = search_from + rel;
        let end = start + query_lower.len();
        let before_ok = text_lower[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !is_word_char(c));
        let after_ok = text_lower[end..]
            .chars()
            .next()
            .is_none_or(|c| !is_word_char(c));
        if before_ok && after_ok {
            return true;
        }
        // Advance by one UTF-8 character to avoid infinite loops and invalid boundaries.
        if let Some(ch) = text_lower[start..].chars().next() {
            search_from = start + ch.len_utf8();
        } else {
            break;
        }
    }
    false
}

/// Returns `true` if `s` looks like a standalone filename of any format (e.g. `Primogem.png`,
/// `Item Primogem.webp`, `VO_Kafka_01.ogg`, `archive.tar.gz`, `main.c`, `notes.markdown`).
pub fn is_filename_token(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty()
        || trimmed.contains(['\n', '\r', '[', ']', '{', '}', '|', '<', '>'])
        || trimmed.ends_with('.')
    {
        return false;
    }
    let Some((stem, ext)) = trimmed.rsplit_once('.') else {
        return false;
    };
    if stem.is_empty() || stem.ends_with(|c: char| c.is_whitespace() || c == '.' || c == '/') {
        return false;
    }
    if !is_valid_file_ext(ext) {
        return false;
    }
    // Reject short abbreviations like `e.g`, `i.e`, `U.S`, `a.m`.
    if ext.len() == 1 && is_short_abbrev_stem(stem) {
        return false;
    }
    true
}

#[inline]
fn is_valid_file_ext(ext: &str) -> bool {
    let len = ext.len();
    if !(1..=10).contains(&len) {
        return false;
    }
    let mut chars = ext.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric())
}

#[inline]
fn is_short_abbrev_stem(stem: &str) -> bool {
    let last_seg = stem.rsplit_once('.').map(|(_, tail)| tail).unwrap_or(stem);
    last_seg.len() == 1 && last_seg.chars().all(|c| c.is_ascii_alphabetic())
}

/// Extracts non-overlapping byte spans `(start, end, ext_lower)` of filenames in `text`.
/// Recognizes `File:/Image:/Media:` targets (including spaces), standalone filenames,
/// and contiguous `<stem>.<ext>` tokens (including compound extensions like `.tar.gz`).
pub fn extract_filename_spans(text: &str) -> Vec<(usize, usize, String)> {
    let mut spans: Vec<(usize, usize, String)> = Vec::new();
    if text.is_empty() {
        return spans;
    }

    // Pass 1: MediaWiki `File:` / `Image:` / `Media:` targets up to `|` or `]]` (may contain spaces).
    let lower = text.to_ascii_lowercase();
    for prefix in ["file:", "image:", "media:"] {
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find(prefix) {
            let abs = search_from + rel;
            let prefix_ok = abs == 0
                || matches!(
                    text[..abs].chars().next_back(),
                    Some(c) if !is_word_char(c)
                );
            let target_start = abs + prefix.len();
            search_from = target_start;
            if !prefix_ok {
                continue;
            }
            let rest = &text[target_start..];
            let raw_end = rest
                .find(|c| matches!(c, '|' | ']' | '\r' | '\n' | '<' | '>'))
                .unwrap_or(rest.len());
            let raw_target = &rest[..raw_end];
            let trimmed_start_off = raw_target.len() - raw_target.trim_start().len();
            let trimmed = raw_target.trim();
            if is_filename_token(trimmed) {
                let s = target_start + trimmed_start_off;
                let e = s + trimmed.len();
                if let Some((_, ext)) = trimmed.rsplit_once('.') {
                    if !spans.iter().any(|&(ps, pe, _)| s < pe && e > ps) {
                        spans.push((s, e, ext.to_ascii_lowercase()));
                    }
                }
                search_from = e;
            }
        }
    }

    // Pass 2: Whole string is a standalone filename (handles filenames with spaces in bare values).
    let trimmed = text.trim();
    if spans.is_empty() && is_filename_token(trimmed) {
        let start = text.len() - text.trim_start().len();
        let end = start + trimmed.len();
        if let Some((_, ext)) = trimmed.rsplit_once('.') {
            spans.push((start, end, ext.to_ascii_lowercase()));
            return spans;
        }
    }

    // Pass 3: Contiguous `<stem>.<ext>` tokens outside already-recorded spans.
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = text[i..].chars().next().unwrap();
        if is_word_char(ch) || matches!(ch, '-' | '.' | '/') {
            let run_start = i;
            let mut run_end = i + ch.len_utf8();
            while run_end < bytes.len() {
                let next = text[run_end..].chars().next().unwrap();
                if is_word_char(next) || matches!(next, '-' | '.' | '/') {
                    run_end += next.len_utf8();
                } else {
                    break;
                }
            }
            let raw_tok = &text[run_start..run_end];
            let tok = raw_tok.trim_end_matches('.');
            let tok_end = run_start + tok.len();
            if !tok.is_empty()
                && !spans.iter().any(|&(ps, pe, _)| run_start < pe && tok_end > ps)
            {
                if let Some((stem, ext)) = tok.rsplit_once('.') {
                    let has_trailing_dot = tok_end < run_end;
                    let valid = !stem.is_empty()
                        && !stem.ends_with(|c: char| c.is_whitespace() || c == '.' || c == '/')
                        && is_valid_file_ext(ext)
                        && !(ext.len() == 1 && (has_trailing_dot || is_short_abbrev_stem(stem)));
                    if valid {
                        spans.push((run_start, tok_end, ext.to_ascii_lowercase()));
                    }
                }
            }
            i = run_end;
        } else {
            i += ch.len_utf8();
        }
    }

    spans.sort_by_key(|&(s, _, _)| s);
    spans
}

/// Restores original filenames from `source` into `draft`, matching positionally by lowercased
/// file extension (1st `.png` in `draft` -> 1st `.png` in `source`, etc.).
/// Leaves matching filenames untouched and preserves surrounding translated text/captions.
pub fn restore_original_filenames(source: &str, draft: &str) -> String {
    let src_spans = extract_filename_spans(source);
    if src_spans.is_empty() {
        return draft.to_string();
    }
    let dst_spans = extract_filename_spans(draft);
    if dst_spans.is_empty() {
        return draft.to_string();
    }

    let mut by_ext: std::collections::HashMap<String, Vec<&str>> = std::collections::HashMap::new();
    for (s, e, ext) in &src_spans {
        by_ext.entry(ext.clone()).or_default().push(&source[*s..*e]);
    }

    let mut cursors: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut out = String::with_capacity(draft.len());
    let mut last = 0usize;
    let mut changed = false;

    for (ds, de, ext) in &dst_spans {
        let idx = {
            let c = cursors.entry(ext.as_str()).or_insert(0);
            let cur = *c;
            *c += 1;
            cur
        };
        if let Some(orig) = by_ext.get(ext).and_then(|list| list.get(idx)) {
            let current = &draft[*ds..*de];
            if current != *orig {
                out.push_str(&draft[last..*ds]);
                out.push_str(orig);
                last = *de;
                changed = true;
            }
        }
    }

    if !changed {
        return draft.to_string();
    }
    out.push_str(&draft[last..]);
    out
}

/// Returns `true` if the byte span `[start_byte, end_byte)` overlaps any detected filename span.
fn is_inside_filename_span(text: &str, start_byte: usize, end_byte: usize) -> bool {
    extract_filename_spans(text)
        .iter()
        .any(|&(s, e, _)| start_byte < e && end_byte > s)
}

/// Case-insensitive whole-word replacement equivalent to `(?i)(?<!\w)term(?!\w)` -> literal `replacement`.
/// Uses character-level mapping so Unicode case folding never panics on byte offsets.
/// Automatically skips matches that belong to a filename of any format (e.g. `Primogem.png`).
pub fn replace_whole_word_ci(text: &str, term: &str, replacement: &str) -> (String, usize) {
    if text.is_empty() || term.is_empty() {
        return (text.to_string(), 0);
    }

    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let term_chars: Vec<char> = term.chars().flat_map(char::to_lowercase).collect();
    if term_chars.is_empty() {
        return (text.to_string(), 0);
    }

    // Build lowered char stream mapped back to original byte spans.
    let mut lower_chars: Vec<char> = Vec::with_capacity(chars.len());
    let mut char_to_orig_idx: Vec<usize> = Vec::with_capacity(chars.len());
    for (orig_idx, &(_, ch)) in chars.iter().enumerate() {
        for lc in ch.to_lowercase() {
            lower_chars.push(lc);
            char_to_orig_idx.push(orig_idx);
        }
    }

    let mut out = String::with_capacity(text.len());
    let mut last_byte = 0usize;
    let mut count = 0usize;
    let mut i = 0usize;
    let tlen = term_chars.len();

    while i + tlen <= lower_chars.len() {
        if lower_chars[i..i + tlen] == term_chars[..] {
            let before_ok = i == 0 || !is_word_char(lower_chars[i - 1]);
            let after_ok = i + tlen == lower_chars.len() || !is_word_char(lower_chars[i + tlen]);
            if before_ok && after_ok {
                let start_orig = char_to_orig_idx[i];
                let end_orig = char_to_orig_idx[i + tlen - 1];
                let start_byte = chars[start_orig].0;
                let end_byte = chars[end_orig].0 + chars[end_orig].1.len_utf8();
                if start_byte >= last_byte && !is_inside_filename_span(text, start_byte, end_byte) {
                    out.push_str(&text[last_byte..start_byte]);
                    out.push_str(replacement);
                    last_byte = end_byte;
                    count += 1;
                    i += tlen;
                    continue;
                }
            }
        }
        i += 1;
    }

    if count == 0 {
        return (text.to_string(), 0);
    }
    out.push_str(&text[last_byte..]);
    (out, count)
}
