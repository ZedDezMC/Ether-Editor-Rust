use crate::theme::AppTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxMode {
    WikiText,
    WikiLink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenWeight {
    Normal,
    SemiBold,
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Normal,
    HeadingMark,
    HeadingTitle,
    Bracket,
    Target,
    Pipe,
    Display,
    TemplateBracket,
    TemplateName,
    InfoboxHeader,
    ParamKey,
    ParamVal,
    Comment,
    Tag,
    Bold,
    LinkUrl,
    Table,
    TableHeader,
    ListMarker,
    Variable,
    ParserFunc,
    Namespace,
    MagicWord,
    Hr,
    TagAttr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a }
    }
    pub fn as_f32_rgba(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }
}

impl TokenKind {
    /// Exact Dark / Light palette ported from `WikitextRichTextBox.cs`.
    pub const fn color(self, theme: AppTheme) -> Rgba {
        match theme {
            AppTheme::Dark => match self {
                TokenKind::Normal => Rgba::rgb(0xd4, 0xd4, 0xd4),
                TokenKind::HeadingMark => Rgba::rgb(0x56, 0x9c, 0xd6),
                TokenKind::HeadingTitle => Rgba::rgb(0xdc, 0xdc, 0xaa),
                TokenKind::Bracket => Rgba::rgb(0xff, 0x79, 0xc6),
                TokenKind::Target => Rgba::rgb(0x4e, 0xc9, 0xb0),
                TokenKind::Pipe => Rgba::rgb(0x80, 0x80, 0x80),
                TokenKind::Display => Rgba::rgb(0x98, 0xc3, 0x79),
                TokenKind::TemplateBracket => Rgba::rgb(0xc5, 0x86, 0xc0),
                TokenKind::TemplateName => Rgba::rgb(0xce, 0x91, 0x78),
                TokenKind::InfoboxHeader => Rgba::rgb(0xe5, 0xc0, 0x7b),
                TokenKind::ParamKey => Rgba::rgb(0x9c, 0xdc, 0xfe),
                TokenKind::ParamVal => Rgba::rgb(0xdc, 0xdc, 0xaa),
                TokenKind::Comment => Rgba::argb(0x8c, 0x94, 0xa3, 0xb8),
                TokenKind::Tag => Rgba::rgb(0x4e, 0xc9, 0xb0),
                TokenKind::Bold => Rgba::rgb(0xce, 0x91, 0x78),
                TokenKind::LinkUrl => Rgba::rgb(0x37, 0x94, 0xff),
                TokenKind::Table => Rgba::rgb(0xe5, 0xc0, 0x7b),
                TokenKind::TableHeader => Rgba::rgb(0xe0, 0x6c, 0x75),
                TokenKind::ListMarker => Rgba::rgb(0x61, 0xaf, 0xef),
                TokenKind::Variable => Rgba::rgb(0xd1, 0x9a, 0x66),
                TokenKind::ParserFunc => Rgba::rgb(0xc6, 0x78, 0xdd),
                TokenKind::Namespace => Rgba::rgb(0xe5, 0xc0, 0x7b),
                TokenKind::MagicWord => Rgba::rgb(0x56, 0xb6, 0xc2),
                TokenKind::Hr => Rgba::rgb(0x7f, 0x84, 0x8e),
                TokenKind::TagAttr => Rgba::rgb(0x9c, 0xdc, 0xfe),
            },
            AppTheme::Light => match self {
                TokenKind::Normal => Rgba::rgb(0x0f, 0x17, 0x2a),
                TokenKind::HeadingMark => Rgba::rgb(0x02, 0x84, 0xc7),
                TokenKind::HeadingTitle => Rgba::rgb(0x03, 0x69, 0xa1),
                TokenKind::Bracket => Rgba::rgb(0x7c, 0x3a, 0xed),
                TokenKind::Target => Rgba::rgb(0x05, 0x96, 0x69),
                TokenKind::Pipe => Rgba::rgb(0x64, 0x74, 0x8b),
                TokenKind::Display => Rgba::rgb(0x15, 0x80, 0x3d),
                TokenKind::TemplateBracket => Rgba::rgb(0x93, 0x33, 0xea),
                TokenKind::TemplateName => Rgba::rgb(0xb4, 0x53, 0x09),
                TokenKind::InfoboxHeader => Rgba::rgb(0xc2, 0x41, 0x0c),
                TokenKind::ParamKey => Rgba::rgb(0x25, 0x63, 0xeb),
                TokenKind::ParamVal => Rgba::rgb(0x47, 0x55, 0x69),
                TokenKind::Comment => Rgba::argb(0x8c, 0x64, 0x74, 0x8b),
                TokenKind::Tag => Rgba::rgb(0x0d, 0x94, 0x88),
                TokenKind::Bold => Rgba::rgb(0x0f, 0x17, 0x2a),
                TokenKind::LinkUrl => Rgba::rgb(0x02, 0x84, 0xc7),
                TokenKind::Table => Rgba::rgb(0xb4, 0x53, 0x09),
                TokenKind::TableHeader => Rgba::rgb(0xb9, 0x1c, 0x1c),
                TokenKind::ListMarker => Rgba::rgb(0x02, 0x84, 0xc7),
                TokenKind::Variable => Rgba::rgb(0xb4, 0x53, 0x09),
                TokenKind::ParserFunc => Rgba::rgb(0x7c, 0x3a, 0xed),
                TokenKind::Namespace => Rgba::rgb(0xb4, 0x53, 0x09),
                TokenKind::MagicWord => Rgba::rgb(0x08, 0x91, 0xb2),
                TokenKind::Hr => Rgba::rgb(0x94, 0xa3, 0xb8),
                TokenKind::TagAttr => Rgba::rgb(0x25, 0x63, 0xeb),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightToken {
    /// Byte offset range inside the input line (always valid UTF-8 boundaries, suitable for Iced Highlighter).
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
    pub weight: TokenWeight,
    pub italic: bool,
}

impl HighlightToken {
    fn new(start: usize, end: usize, kind: TokenKind, weight: TokenWeight, italic: bool) -> Self {
        Self {
            start,
            end,
            kind,
            weight,
            italic,
        }
    }
}

pub fn tokenize_line(line: &str, mode: SyntaxMode) -> Vec<HighlightToken> {
    match mode {
        SyntaxMode::WikiText => tokenize_wikitext_line(line),
        SyntaxMode::WikiLink => tokenize_wikilink_line(line),
    }
}

pub fn tokenize_wikilink_line(line: &str) -> Vec<HighlightToken> {
    let mut tokens = Vec::new();
    if line.is_empty() {
        return tokens;
    }
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut plain_start = 0usize;

    let flush_plain = |tokens: &mut Vec<HighlightToken>, from: usize, to: usize| {
        if to > from {
            tokens.push(HighlightToken::new(
                from,
                to,
                TokenKind::Normal,
                TokenWeight::Normal,
                false,
            ));
        }
    };

    while i < len {
        if bytes[i..].starts_with(b"[[") {
            if let Some(rel_end) = line[i + 2..].find("]]") {
                flush_plain(&mut tokens, plain_start, i);
                let inner_start = i + 2;
                let inner_end = inner_start + rel_end;
                tokens.push(HighlightToken::new(
                    i,
                    inner_start,
                    TokenKind::Bracket,
                    TokenWeight::Bold,
                    false,
                ));

                let content = &line[inner_start..inner_end];
                if let Some(pipe_rel) = content.find('|') {
                    let pipe_pos = inner_start + pipe_rel;
                    if pipe_pos > inner_start {
                        tokens.push(HighlightToken::new(
                            inner_start,
                            pipe_pos,
                            TokenKind::Target,
                            TokenWeight::Normal,
                            false,
                        ));
                    }
                    tokens.push(HighlightToken::new(
                        pipe_pos,
                        pipe_pos + 1,
                        TokenKind::Pipe,
                        TokenWeight::Normal,
                        false,
                    ));
                    if inner_end > pipe_pos + 1 {
                        tokens.push(HighlightToken::new(
                            pipe_pos + 1,
                            inner_end,
                            TokenKind::Display,
                            TokenWeight::Normal,
                            false,
                        ));
                    }
                } else if inner_end > inner_start {
                    tokens.push(HighlightToken::new(
                        inner_start,
                        inner_end,
                        TokenKind::Target,
                        TokenWeight::Normal,
                        false,
                    ));
                }

                tokens.push(HighlightToken::new(
                    inner_end,
                    inner_end + 2,
                    TokenKind::Bracket,
                    TokenWeight::Bold,
                    false,
                ));
                i = inner_end + 2;
                plain_start = i;
                continue;
            }
        }
        i += line[i..].chars().next().map(char::len_utf8).unwrap_or(1);
    }

    flush_plain(&mut tokens, plain_start, len);
    tokens
}

pub fn tokenize_wikitext_line(line: &str) -> Vec<HighlightToken> {
    let mut tokens = Vec::new();
    if line.is_empty() {
        return tokens;
    }

    let trimmed = line.trim();
    let lead_ws = line.len() - line.trim_start().len();

    // 1. #REDIRECT (safe UTF-8 check: never slice `&trimmed[..9]` across multi-byte char boundaries)
    if trimmed
        .get(..9)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("#REDIRECT"))
    {
        if lead_ws > 0 {
            tokens.push(HighlightToken::new(
                0,
                lead_ws,
                TokenKind::Normal,
                TokenWeight::Normal,
                false,
            ));
        }
        tokens.push(HighlightToken::new(
            lead_ws,
            lead_ws + 9,
            TokenKind::MagicWord,
            TokenWeight::Bold,
            false,
        ));
        tokenize_inline_into(line, lead_ws + 9, line.len(), TokenKind::Normal, &mut tokens);
        return tokens;
    }

    // 2. Horizontal rule ----
    if trimmed.starts_with("----") && trimmed.bytes().all(|b| b == b'-') {
        tokens.push(HighlightToken::new(
            0,
            line.len(),
            TokenKind::Hr,
            TokenWeight::Bold,
            false,
        ));
        return tokens;
    }

    // 3. Magic words
    if matches!(
        trimmed,
        "__NOTOC__" | "__TOC__" | "__FORCETOC__" | "__NOEDITSECTION__" | "__INDEX__" | "__NOINDEX__"
    ) {
        tokens.push(HighlightToken::new(
            0,
            line.len(),
            TokenKind::MagicWord,
            TokenWeight::Bold,
            false,
        ));
        return tokens;
    }

    // 4. Headings == Title ==
    if trimmed.starts_with('=') && trimmed.ends_with('=') && trimmed.len() >= 4 {
        let start_eq = line.bytes().take_while(|&b| b == b'=').count();
        let end_eq = line.bytes().rev().take_while(|&b| b == b'=').count();
        let eq = start_eq.min(end_eq);
        if eq > 0 && line.len() > 2 * eq {
            tokens.push(HighlightToken::new(
                0,
                eq,
                TokenKind::HeadingMark,
                TokenWeight::Bold,
                false,
            ));
            tokens.push(HighlightToken::new(
                eq,
                line.len() - eq,
                TokenKind::HeadingTitle,
                TokenWeight::Bold,
                false,
            ));
            tokens.push(HighlightToken::new(
                line.len() - eq,
                line.len(),
                TokenKind::HeadingMark,
                TokenWeight::Bold,
                false,
            ));
            return tokens;
        } else if eq > 0 {
            tokens.push(HighlightToken::new(
                0,
                line.len(),
                TokenKind::HeadingMark,
                TokenWeight::Bold,
                false,
            ));
            return tokens;
        }
    }

    // 5. Tables & Template params
    if trimmed.starts_with("{|") {
        push_if_nonempty(&mut tokens, 0, lead_ws, TokenKind::Normal, TokenWeight::Normal);
        tokens.push(HighlightToken::new(
            lead_ws,
            lead_ws + 2,
            TokenKind::Table,
            TokenWeight::Bold,
            false,
        ));
        push_if_nonempty(
            &mut tokens,
            lead_ws + 2,
            line.len(),
            TokenKind::TagAttr,
            TokenWeight::Normal,
        );
        return tokens;
    }
    if trimmed == "|}" || (trimmed.starts_with("|}") && !trimmed.starts_with("|}-")) {
        push_if_nonempty(&mut tokens, 0, lead_ws, TokenKind::Normal, TokenWeight::Normal);
        tokens.push(HighlightToken::new(
            lead_ws,
            lead_ws + 2,
            TokenKind::Table,
            TokenWeight::Bold,
            false,
        ));
        push_if_nonempty(
            &mut tokens,
            lead_ws + 2,
            line.len(),
            TokenKind::Normal,
            TokenWeight::Normal,
        );
        return tokens;
    }
    if trimmed.starts_with("|-") {
        push_if_nonempty(&mut tokens, 0, lead_ws, TokenKind::Normal, TokenWeight::Normal);
        tokens.push(HighlightToken::new(
            lead_ws,
            lead_ws + 2,
            TokenKind::Table,
            TokenWeight::Bold,
            false,
        ));
        push_if_nonempty(
            &mut tokens,
            lead_ws + 2,
            line.len(),
            TokenKind::TagAttr,
            TokenWeight::Normal,
        );
        return tokens;
    }
    if trimmed.starts_with('!') {
        push_if_nonempty(&mut tokens, 0, lead_ws, TokenKind::Normal, TokenWeight::Normal);
        tokens.push(HighlightToken::new(
            lead_ws,
            lead_ws + 1,
            TokenKind::TableHeader,
            TokenWeight::Bold,
            false,
        ));
        tokenize_table_cells(
            line,
            lead_ws + 1,
            line.len(),
            TokenKind::TableHeader,
            "!!",
            &mut tokens,
        );
        return tokens;
    }
    if trimmed.starts_with('|') {
        push_if_nonempty(&mut tokens, 0, lead_ws, TokenKind::Normal, TokenWeight::Normal);
        let rest_start = lead_ws + 1;
        let rest = &line[rest_start..];
        if let Some(eq_rel) = rest.find('=') {
            let before_eq = &rest[..eq_rel];
            if !before_eq.contains('|') && !before_eq.contains('[') {
                let eq_pos = rest_start + eq_rel;
                tokens.push(HighlightToken::new(
                    lead_ws,
                    rest_start,
                    TokenKind::TemplateBracket,
                    TokenWeight::Bold,
                    false,
                ));
                push_if_nonempty(
                    &mut tokens,
                    rest_start,
                    eq_pos,
                    TokenKind::ParamKey,
                    TokenWeight::SemiBold,
                );
                tokens.push(HighlightToken::new(
                    eq_pos,
                    eq_pos + 1,
                    TokenKind::Pipe,
                    TokenWeight::Normal,
                    false,
                ));
                tokenize_inline_into(line, eq_pos + 1, line.len(), TokenKind::ParamVal, &mut tokens);
                return tokens;
            }
        }
        tokens.push(HighlightToken::new(
            lead_ws,
            rest_start,
            TokenKind::Table,
            TokenWeight::Bold,
            false,
        ));
        tokenize_table_cells(
            line,
            rest_start,
            line.len(),
            TokenKind::Normal,
            "||",
            &mut tokens,
        );
        return tokens;
    }

    // 6. Lists *, #, ;, :
    if trimmed.starts_with(['*', '#', ';', ':']) {
        let m_len = trimmed
            .bytes()
            .take_while(|&b| matches!(b, b'*' | b'#' | b';' | b':'))
            .count();
        push_if_nonempty(&mut tokens, 0, lead_ws, TokenKind::Normal, TokenWeight::Normal);
        tokens.push(HighlightToken::new(
            lead_ws,
            lead_ws + m_len,
            TokenKind::ListMarker,
            TokenWeight::Bold,
            false,
        ));
        tokenize_inline_into(line, lead_ws + m_len, line.len(), TokenKind::Normal, &mut tokens);
        return tokens;
    }

    // 6.5 Template close }}
    if trimmed.starts_with("}}") {
        push_if_nonempty(&mut tokens, 0, lead_ws, TokenKind::Normal, TokenWeight::Normal);
        tokens.push(HighlightToken::new(
            lead_ws,
            lead_ws + 2,
            TokenKind::TemplateBracket,
            TokenWeight::Bold,
            false,
        ));
        tokenize_inline_into(line, lead_ws + 2, line.len(), TokenKind::Normal, &mut tokens);
        return tokens;
    }

    // 7. General inline
    tokenize_inline_into(line, 0, line.len(), TokenKind::Normal, &mut tokens);
    tokens
}

fn push_if_nonempty(
    tokens: &mut Vec<HighlightToken>,
    start: usize,
    end: usize,
    kind: TokenKind,
    weight: TokenWeight,
) {
    if end > start {
        tokens.push(HighlightToken::new(start, end, kind, weight, false));
    }
}

fn tokenize_table_cells(
    line: &str,
    start: usize,
    end: usize,
    default_kind: TokenKind,
    sep: &str,
    tokens: &mut Vec<HighlightToken>,
) {
    let sep_kind = if sep == "!!" {
        TokenKind::TableHeader
    } else {
        TokenKind::Table
    };
    let mut cur = start;
    while cur < end {
        if let Some(rel) = line[cur..end].find(sep) {
            let sep_pos = cur + rel;
            tokenize_inline_into(line, cur, sep_pos, default_kind, tokens);
            tokens.push(HighlightToken::new(
                sep_pos,
                sep_pos + sep.len(),
                sep_kind,
                TokenWeight::Bold,
                false,
            ));
            cur = sep_pos + sep.len();
        } else {
            tokenize_inline_into(line, cur, end, default_kind, tokens);
            break;
        }
    }
}

fn tokenize_template_args(
    line: &str,
    start: usize,
    end: usize,
    tokens: &mut Vec<HighlightToken>,
) {
    let mut cur = start;
    while cur < end {
        if line.as_bytes()[cur] == b'|' {
            tokens.push(HighlightToken::new(
                cur,
                cur + 1,
                TokenKind::Pipe,
                TokenWeight::Normal,
                false,
            ));
            cur += 1;
        }
        let seg_end = line[cur..end]
            .find('|')
            .map(|r| cur + r)
            .unwrap_or(end);
        let seg = &line[cur..seg_end];
        if let Some(eq_rel) = seg.find('=') {
            let eq_pos = cur + eq_rel;
            push_if_nonempty(tokens, cur, eq_pos, TokenKind::ParamKey, TokenWeight::SemiBold);
            tokens.push(HighlightToken::new(
                eq_pos,
                eq_pos + 1,
                TokenKind::Pipe,
                TokenWeight::Normal,
                false,
            ));
            tokenize_inline_into(line, eq_pos + 1, seg_end, TokenKind::ParamVal, tokens);
        } else {
            tokenize_inline_into(line, cur, seg_end, TokenKind::Normal, tokens);
        }
        cur = seg_end;
    }
}

fn tokenize_inline_into(
    line: &str,
    start: usize,
    end: usize,
    default_kind: TokenKind,
    tokens: &mut Vec<HighlightToken>,
) {
    if start >= end {
        return;
    }
    let bytes = line.as_bytes();
    let mut i = start;
    let mut plain_start = start;

    let flush = |tokens: &mut Vec<HighlightToken>, from: usize, to: usize| {
        if to > from {
            tokens.push(HighlightToken::new(
                from,
                to,
                default_kind,
                TokenWeight::Normal,
                false,
            ));
        }
    };

    while i < end {
        let rem = &bytes[i..end];

        // 1. }}}
        if rem.starts_with(b"}}}") {
            flush(tokens, plain_start, i);
            tokens.push(HighlightToken::new(
                i,
                i + 3,
                TokenKind::Variable,
                TokenWeight::Bold,
                false,
            ));
            i += 3;
            plain_start = i;
            continue;
        }

        // 2. }}
        if rem.starts_with(b"}}") {
            flush(tokens, plain_start, i);
            tokens.push(HighlightToken::new(
                i,
                i + 2,
                TokenKind::TemplateBracket,
                TokenWeight::Bold,
                false,
            ));
            i += 2;
            plain_start = i;
            continue;
        }

        // 3. <!-- ... -->
        if rem.starts_with(b"<!--") {
            if let Some(rel) = line[i + 4..end].find("-->") {
                flush(tokens, plain_start, i);
                let close_end = i + 4 + rel + 3;
                tokens.push(HighlightToken::new(
                    i,
                    close_end,
                    TokenKind::Comment,
                    TokenWeight::Normal,
                    true,
                ));
                i = close_end;
                plain_start = i;
                continue;
            }
        }

        // 4. {{{var|default}}}
        if rem.starts_with(b"{{{") {
            if let Some(rel) = line[i + 3..end].find("}}}") {
                flush(tokens, plain_start, i);
                let inner_s = i + 3;
                let inner_e = inner_s + rel;
                tokens.push(HighlightToken::new(
                    i,
                    inner_s,
                    TokenKind::Variable,
                    TokenWeight::Bold,
                    false,
                ));
                if let Some(pipe_rel) = line[inner_s..inner_e].find('|') {
                    let p = inner_s + pipe_rel;
                    push_if_nonempty(tokens, inner_s, p, TokenKind::ParamKey, TokenWeight::SemiBold);
                    tokens.push(HighlightToken::new(
                        p,
                        p + 1,
                        TokenKind::Pipe,
                        TokenWeight::Normal,
                        false,
                    ));
                    push_if_nonempty(tokens, p + 1, inner_e, TokenKind::ParamVal, TokenWeight::Normal);
                } else {
                    push_if_nonempty(
                        tokens,
                        inner_s,
                        inner_e,
                        TokenKind::Variable,
                        TokenWeight::SemiBold,
                    );
                }
                tokens.push(HighlightToken::new(
                    inner_e,
                    inner_e + 3,
                    TokenKind::Variable,
                    TokenWeight::Bold,
                    false,
                ));
                i = inner_e + 3;
                plain_start = i;
                continue;
            }
        }

        // 5. {{Template|args}} or unclosed {{Infobox
        if rem.starts_with(b"{{") {
            flush(tokens, plain_start, i);
            if let Some(rel) = line[i + 2..end].find("}}") {
                let inner_s = i + 2;
                let inner_e = inner_s + rel;
                tokens.push(HighlightToken::new(
                    i,
                    inner_s,
                    TokenKind::TemplateBracket,
                    TokenWeight::Bold,
                    false,
                ));
                if let Some(pipe_rel) = line[inner_s..inner_e].find('|') {
                    let pipe_pos = inner_s + pipe_rel;
                    let name = &line[inner_s..pipe_pos];
                    if name.starts_with('#') {
                        tokens.push(HighlightToken::new(
                            inner_s,
                            pipe_pos,
                            TokenKind::ParserFunc,
                            TokenWeight::Bold,
                            false,
                        ));
                    } else if let Some(col_rel) = name.find(':').filter(|&c| c > 0) {
                        let col_end = inner_s + col_rel + 1;
                        tokens.push(HighlightToken::new(
                            inner_s,
                            col_end,
                            TokenKind::Namespace,
                            TokenWeight::SemiBold,
                            false,
                        ));
                        push_if_nonempty(
                            tokens,
                            col_end,
                            pipe_pos,
                            TokenKind::TemplateName,
                            TokenWeight::SemiBold,
                        );
                    } else {
                        push_if_nonempty(
                            tokens,
                            inner_s,
                            pipe_pos,
                            TokenKind::TemplateName,
                            TokenWeight::SemiBold,
                        );
                    }
                    tokenize_template_args(line, pipe_pos, inner_e, tokens);
                } else {
                    let name = &line[inner_s..inner_e];
                    let (kind, weight) = if name.starts_with('#') {
                        (TokenKind::ParserFunc, TokenWeight::Bold)
                    } else {
                        (TokenKind::TemplateName, TokenWeight::SemiBold)
                    };
                    push_if_nonempty(tokens, inner_s, inner_e, kind, weight);
                }
                tokens.push(HighlightToken::new(
                    inner_e,
                    inner_e + 2,
                    TokenKind::TemplateBracket,
                    TokenWeight::Bold,
                    false,
                ));
                i = inner_e + 2;
                plain_start = i;
                continue;
            } else {
                tokens.push(HighlightToken::new(
                    i,
                    i + 2,
                    TokenKind::TemplateBracket,
                    TokenWeight::Bold,
                    false,
                ));
                push_if_nonempty(
                    tokens,
                    i + 2,
                    end,
                    TokenKind::InfoboxHeader,
                    TokenWeight::Bold,
                );
                return;
            }
        }

        // 6. [[Namespace:Target|Display]]
        if rem.starts_with(b"[[") {
            if let Some(rel) = line[i + 2..end].find("]]") {
                flush(tokens, plain_start, i);
                let inner_s = i + 2;
                let inner_e = inner_s + rel;
                tokens.push(HighlightToken::new(
                    i,
                    inner_s,
                    TokenKind::Bracket,
                    TokenWeight::Bold,
                    false,
                ));
                if let Some(pipe_rel) = line[inner_s..inner_e].find('|') {
                    let pipe_pos = inner_s + pipe_rel;
                    emit_link_target(line, inner_s, pipe_pos, tokens);
                    tokens.push(HighlightToken::new(
                        pipe_pos,
                        pipe_pos + 1,
                        TokenKind::Pipe,
                        TokenWeight::Normal,
                        false,
                    ));
                    tokenize_inline_into(line, pipe_pos + 1, inner_e, TokenKind::Display, tokens);
                } else {
                    emit_link_target(line, inner_s, inner_e, tokens);
                }
                tokens.push(HighlightToken::new(
                    inner_e,
                    inner_e + 2,
                    TokenKind::Bracket,
                    TokenWeight::Bold,
                    false,
                ));
                i = inner_e + 2;
                plain_start = i;
                continue;
            }
        }

        // 7. '''''bold-italic'''''
        if rem.starts_with(b"'''''") {
            if let Some(rel) = line[i + 5..end].find("'''''") {
                flush(tokens, plain_start, i);
                let inner_s = i + 5;
                let inner_e = inner_s + rel;
                tokens.push(HighlightToken::new(i, inner_s, TokenKind::Bold, TokenWeight::Normal, false));
                if inner_e > inner_s {
                    tokens.push(HighlightToken::new(inner_s, inner_e, TokenKind::Bold, TokenWeight::Bold, true));
                }
                tokens.push(HighlightToken::new(inner_e, inner_e + 5, TokenKind::Bold, TokenWeight::Normal, false));
                i = inner_e + 5;
                plain_start = i;
                continue;
            }
        }

        // 8. '''bold'''
        if rem.starts_with(b"'''") {
            if let Some(rel) = line[i + 3..end].find("'''") {
                flush(tokens, plain_start, i);
                let inner_s = i + 3;
                let inner_e = inner_s + rel;
                tokens.push(HighlightToken::new(i, inner_s, TokenKind::Bold, TokenWeight::Normal, false));
                if inner_e > inner_s {
                    tokens.push(HighlightToken::new(inner_s, inner_e, TokenKind::Bold, TokenWeight::Bold, false));
                }
                tokens.push(HighlightToken::new(inner_e, inner_e + 3, TokenKind::Bold, TokenWeight::Normal, false));
                i = inner_e + 3;
                plain_start = i;
                continue;
            }
        }

        // 9. ''italic''
        if rem.starts_with(b"''") {
            if let Some(rel) = line[i + 2..end].find("''") {
                flush(tokens, plain_start, i);
                let inner_s = i + 2;
                let inner_e = inner_s + rel;
                tokens.push(HighlightToken::new(i, inner_s, TokenKind::HeadingTitle, TokenWeight::Normal, false));
                if inner_e > inner_s {
                    tokens.push(HighlightToken::new(inner_s, inner_e, TokenKind::HeadingTitle, TokenWeight::Normal, true));
                }
                tokens.push(HighlightToken::new(inner_e, inner_e + 2, TokenKind::HeadingTitle, TokenWeight::Normal, false));
                i = inner_e + 2;
                plain_start = i;
                continue;
            }
        }

        // 10. [http... label]
        if rem.len() > 7 && rem.starts_with(b"[http") {
            if let Some(rel) = line[i + 1..end].find(']') {
                flush(tokens, plain_start, i);
                let inner_s = i + 1;
                let inner_e = inner_s + rel;
                tokens.push(HighlightToken::new(i, inner_s, TokenKind::Pipe, TokenWeight::Normal, false));
                if let Some(sp_rel) = line[inner_s..inner_e].find(' ') {
                    let sp = inner_s + sp_rel;
                    push_if_nonempty(tokens, inner_s, sp, TokenKind::LinkUrl, TokenWeight::Normal);
                    tokens.push(HighlightToken::new(sp, sp + 1, TokenKind::Normal, TokenWeight::Normal, false));
                    push_if_nonempty(tokens, sp + 1, inner_e, TokenKind::Display, TokenWeight::Normal);
                } else {
                    push_if_nonempty(tokens, inner_s, inner_e, TokenKind::LinkUrl, TokenWeight::Normal);
                }
                tokens.push(HighlightToken::new(inner_e, inner_e + 1, TokenKind::Pipe, TokenWeight::Normal, false));
                i = inner_e + 1;
                plain_start = i;
                continue;
            }
        }

        // 11. <tag...>
        if rem[0] == b'<' {
            if let Some(rel) = line[i + 1..end].find('>') {
                flush(tokens, plain_start, i);
                let tag_end = i + 1 + rel + 1;
                tokens.push(HighlightToken::new(
                    i,
                    tag_end,
                    TokenKind::Tag,
                    TokenWeight::SemiBold,
                    false,
                ));
                i = tag_end;
                plain_start = i;
                continue;
            }
        }

        i += line[i..end].chars().next().map(char::len_utf8).unwrap_or(1);
    }

    flush(tokens, plain_start, end);
}

fn emit_link_target(
    line: &str,
    start: usize,
    end: usize,
    tokens: &mut Vec<HighlightToken>,
) {
    let slice = &line[start..end];
    if let Some(col_rel) = slice.find(':').filter(|&c| c > 0 && !slice.contains("//")) {
        let col_end = start + col_rel + 1;
        tokens.push(HighlightToken::new(
            start,
            col_end,
            TokenKind::Namespace,
            TokenWeight::SemiBold,
            false,
        ));
        push_if_nonempty(tokens, col_end, end, TokenKind::Target, TokenWeight::Normal);
    } else {
        push_if_nonempty(tokens, start, end, TokenKind::Target, TokenWeight::Normal);
    }
}
