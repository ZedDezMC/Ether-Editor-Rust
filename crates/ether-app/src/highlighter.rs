use std::ops::Range;

use iced::advanced::text::highlighter::{Format, Highlighter};
use iced::{Color, Font, font};

use ether_core::theme::AppTheme;
use ether_core::wikitext::{SyntaxMode, TokenKind, TokenWeight, tokenize_line};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikitextHighlightSettings {
    pub theme: AppTheme,
    pub mode: SyntaxMode,
    pub search_query: String,
    pub search_case_sensitive: bool,
    pub font_family: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WikitextSpan {
    pub kind: TokenKind,
    pub weight: TokenWeight,
    pub italic: bool,
    pub is_search_match: bool,
    pub theme: AppTheme,
}

pub struct WikitextHighlighter {
    settings: WikitextHighlightSettings,
    current_line: usize,
}

impl Highlighter for WikitextHighlighter {
    type Settings = WikitextHighlightSettings;
    type Highlight = WikitextSpan;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, WikitextSpan)>;

    fn new(settings: &Self::Settings) -> Self {
        Self {
            settings: settings.clone(),
            current_line: 0,
        }
    }

    fn update(&mut self, new_settings: &Self::Settings) {
        self.settings = new_settings.clone();
        self.current_line = 0;
    }

    fn change_line(&mut self, line: usize) {
        if line < self.current_line {
            self.current_line = line;
        }
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.current_line += 1;

        let raw_tokens = tokenize_line(line, self.settings.mode);
        let mut out: Vec<(Range<usize>, WikitextSpan)> = raw_tokens
            .into_iter()
            .map(|t| {
                (
                    t.start..t.end,
                    WikitextSpan {
                        kind: t.kind,
                        weight: t.weight,
                        italic: t.italic,
                        is_search_match: false,
                        theme: self.settings.theme,
                    },
                )
            })
            .collect();

        // Overlay active Find query spans so Ctrl+F matches stand out cleanly
        let q = self.settings.search_query.as_str();
        if !q.is_empty() {
            let match_ranges = find_match_byte_ranges(line, q, self.settings.search_case_sensitive);
            if !match_ranges.is_empty() {
                out = overlay_search_highlights(out, &match_ranges, self.settings.theme);
            }
        }

        out.into_iter()
    }

    fn current_line(&self) -> usize {
        self.current_line
    }
}

pub fn format_wikitext_span(span: &WikitextSpan, _theme: &iced::Theme) -> Format<Font> {
    let color = if span.is_search_match {
        match span.theme {
            AppTheme::Dark => Color::from_rgb(1.0, 0.78, 0.22),
            AppTheme::Light => Color::from_rgb(0.85, 0.35, 0.02),
        }
    } else {
        let [r, g, b, a] = span.kind.color(span.theme).as_f32_rgba();
        Color::from_rgba(r, g, b, a)
    };

    let needs_styled_font =
        span.is_search_match || span.weight != TokenWeight::Normal || span.italic;
    let styled_font = if needs_styled_font {
        Some(Font {
            weight: if span.is_search_match || span.weight == TokenWeight::Bold {
                font::Weight::Bold
            } else if span.weight == TokenWeight::SemiBold {
                font::Weight::Semibold
            } else {
                font::Weight::Normal
            },
            style: if span.italic {
                font::Style::Italic
            } else {
                font::Style::Normal
            },
            ..crate::theme::FONT_CODE
        })
    } else {
        None
    };

    Format {
        color: Some(color),
        font: styled_font,
    }
}

pub fn find_match_byte_ranges(line: &str, query: &str, case_sensitive: bool) -> Vec<Range<usize>> {
    if line.is_empty() || query.is_empty() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    if case_sensitive {
        let mut from = 0;
        while let Some(rel) = line[from..].find(query) {
            let start = from + rel;
            let end = start + query.len();
            ranges.push(start..end);
            from = end;
        }
    } else {
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let q_chars: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
        if q_chars.is_empty() {
            return ranges;
        }
        let mut lower_chars = Vec::with_capacity(chars.len());
        let mut map_idx = Vec::with_capacity(chars.len());
        for (idx, &(_, ch)) in chars.iter().enumerate() {
            for lc in ch.to_lowercase() {
                lower_chars.push(lc);
                map_idx.push(idx);
            }
        }
        let mut i = 0;
        let qlen = q_chars.len();
        while i + qlen <= lower_chars.len() {
            if lower_chars[i..i + qlen] == q_chars[..] {
                let s_idx = map_idx[i];
                let e_idx = map_idx[i + qlen - 1];
                let s_byte = chars[s_idx].0;
                let e_byte = chars[e_idx].0 + chars[e_idx].1.len_utf8();
                ranges.push(s_byte..e_byte);
                i += qlen;
            } else {
                i += 1;
            }
        }
    }
    ranges
}

fn overlay_search_highlights(
    tokens: Vec<(Range<usize>, WikitextSpan)>,
    matches: &[Range<usize>],
    theme: AppTheme,
) -> Vec<(Range<usize>, WikitextSpan)> {
    let mut result = Vec::with_capacity(tokens.len() + matches.len() * 2);
    for (range, span) in tokens {
        let mut cur = range.start;
        for m in matches {
            if m.end <= cur || m.start >= range.end {
                continue;
            }
            let hit_s = m.start.max(cur);
            let hit_e = m.end.min(range.end);
            if hit_s > cur {
                result.push((cur..hit_s, span));
            }
            if hit_e > hit_s {
                result.push((
                    hit_s..hit_e,
                    WikitextSpan {
                        is_search_match: true,
                        theme,
                        ..span
                    },
                ));
            }
            cur = hit_e;
        }
        if cur < range.end {
            result.push((cur..range.end, span));
        }
    }
    result
}
