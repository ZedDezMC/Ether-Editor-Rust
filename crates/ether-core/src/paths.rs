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

/// Case-insensitive whole-word replacement equivalent to `(?i)(?<!\w)term(?!\w)` -> literal `replacement`.
/// Uses character-level mapping so Unicode case folding never panics on byte offsets.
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
                if start_byte >= last_byte {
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
