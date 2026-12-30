use iced::font::{Family, Font, Stretch, Style, Weight};
use iced::widget::{button, container, pick_list, scrollable, text_editor, text_input, toggler};
use iced::{Border, Color, Shadow, Theme, Vector};

use ether_core::theme::AppTheme;

pub const FONT_UI: Font = Font {
    family: Family::Name("Google Sans Flex"),
    weight: Weight::Normal,
    stretch: Stretch::Normal,
    style: Style::Normal,
};

pub const FONT_MEDIUM: Font = Font {
    family: Family::Name("Google Sans Flex"),
    weight: Weight::Medium,
    stretch: Stretch::Normal,
    style: Style::Normal,
};

pub const FONT_SEMIBOLD: Font = Font {
    family: Family::Name("Google Sans Flex"),
    weight: Weight::Semibold,
    stretch: Stretch::Normal,
    style: Style::Normal,
};

pub const FONT_BOLD: Font = Font {
    family: Family::Name("Google Sans Flex"),
    weight: Weight::Bold,
    stretch: Stretch::Normal,
    style: Style::Normal,
};

pub const FONT_CODE: Font = Font {
    family: Family::Name("Google Sans Code"),
    weight: Weight::Normal,
    stretch: Stretch::Normal,
    style: Style::Normal,
};

pub fn editor_font(family: &str) -> Font {
    let trimmed = family.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("Google Sans Code") {
        FONT_CODE
    } else if trimmed.eq_ignore_ascii_case("Google Sans Flex") {
        FONT_UI
    } else if trimmed.eq_ignore_ascii_case("JetBrains Mono") {
        Font::with_name("JetBrains Mono")
    } else if trimmed.eq_ignore_ascii_case("Cascadia Code") {
        Font::with_name("Cascadia Code")
    } else if trimmed.eq_ignore_ascii_case("Fira Code") {
        Font::with_name("Fira Code")
    } else if trimmed.eq_ignore_ascii_case("Consolas") {
        Font::with_name("Consolas")
    } else if trimmed.eq_ignore_ascii_case("Inter") {
        Font::with_name("Inter")
    } else if trimmed.eq_ignore_ascii_case("Segoe UI") {
        Font::with_name("Segoe UI")
    } else if trimmed.eq_ignore_ascii_case("Bahnschrift") {
        Font::with_name("Bahnschrift")
    } else {
        FONT_CODE
    }
}

/// Deliberate typographic role scale (minimum 13px floor across the entire app).
pub const TEXT_PAGE_TITLE: f32 = 22.0;
pub const TEXT_KPI: f32 = 20.0;
pub const TEXT_MODAL_TITLE: f32 = 16.0;
pub const TEXT_SECTION_TITLE: f32 = 15.0;
pub const TEXT_BODY: f32 = 14.0;
pub const TEXT_CONTROL: f32 = 13.0;
pub const TEXT_META: f32 = 12.0;

/// Zed / Linear minimalist IDE semantic color tokens.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_app: Color,
    pub bg_chrome: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub bg_hover: Color,
    pub bg_active: Color,
    pub bg_input: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub on_accent_color: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub genshin: Color,
    pub hsr: Color,
    pub zzz: Color,
    pub backdrop: Color,
}

impl Palette {
    pub const fn for_theme(theme: AppTheme) -> Self {
        match theme {
            AppTheme::Dark => Self {
                bg_app: hex(0x0c, 0x0e, 0x13),
                bg_chrome: hex(0x10, 0x13, 0x19),
                bg_surface: hex(0x13, 0x17, 0x20),
                bg_elevated: hex(0x19, 0x1f, 0x2b),
                bg_hover: hex(0x1f, 0x27, 0x36),
                bg_active: hex(0x17, 0x2c, 0x46),
                bg_input: hex(0x0f, 0x12, 0x19),
                border: hex(0x26, 0x2f, 0x40),
                border_strong: hex(0x3b, 0x4b, 0x63),
                text_primary: hex(0xf8, 0xfa, 0xfc),
                text_secondary: hex(0xcb, 0xd5, 0xe1),
                text_muted: hex(0x94, 0xa3, 0xb8),
                accent: hex(0x38, 0xbd, 0xf8),
                accent_soft: rgba(0x38, 0xbd, 0xf8, 0.14),
                on_accent_color: hex(0x09, 0x0d, 0x14),
                success: hex(0x10, 0xb9, 0x81),
                success_soft: rgba(0x10, 0xb9, 0x81, 0.14),
                warning: hex(0xf5, 0x9e, 0x0b),
                warning_soft: rgba(0xf5, 0x9e, 0x0b, 0.15),
                danger: hex(0xef, 0x44, 0x44),
                danger_soft: rgba(0xef, 0x44, 0x44, 0.15),
                genshin: hex(0x38, 0xbd, 0xf8),
                hsr: hex(0xa8, 0x55, 0xf7),
                zzz: hex(0xf9, 0x73, 0x16),
                backdrop: rgba(0x05, 0x07, 0x0b, 0.68),
            },
            AppTheme::Light => Self {
                bg_app: hex(0xf6, 0xf8, 0xfb),
                bg_chrome: hex(0xff, 0xff, 0xff),
                bg_surface: hex(0xff, 0xff, 0xff),
                bg_elevated: hex(0xf1, 0xf5, 0xf9),
                bg_hover: hex(0xe8, 0xee, 0xf6),
                bg_active: hex(0xe0, 0xf2, 0xfe),
                bg_input: hex(0xff, 0xff, 0xff),
                border: hex(0xd8, 0xe0, 0xeb),
                border_strong: hex(0x94, 0xa3, 0xb8),
                text_primary: hex(0x0f, 0x17, 0x2a),
                text_secondary: hex(0x33, 0x41, 0x55),
                text_muted: hex(0x47, 0x55, 0x69),
                accent: hex(0x03, 0x69, 0xa1),
                accent_soft: rgba(0x03, 0x69, 0xa1, 0.10),
                on_accent_color: hex(0xff, 0xff, 0xff),
                success: hex(0x04, 0x78, 0x57),
                success_soft: rgba(0x04, 0x78, 0x57, 0.10),
                warning: hex(0xb4, 0x53, 0x09),
                warning_soft: rgba(0xb4, 0x53, 0x09, 0.11),
                danger: hex(0xb9, 0x1c, 0x1c),
                danger_soft: rgba(0xb9, 0x1c, 0x1c, 0.10),
                genshin: hex(0x03, 0x69, 0xa1),
                hsr: hex(0x7e, 0x22, 0xce),
                zzz: hex(0xc2, 0x41, 0x0c),
                backdrop: rgba(0x0f, 0x17, 0x2a, 0.42),
            },
        }
    }

    pub fn game_color(&self, game_id: &str) -> Color {
        match game_id.to_ascii_lowercase().as_str() {
            "genshin" | "gi" => self.genshin,
            "hsr" => self.hsr,
            "zzz" => self.zzz,
            _ => self.accent,
        }
    }

    pub fn on_accent(&self) -> Color {
        Color {
            a: self.accent.a,
            ..self.on_accent_color
        }
    }

    pub fn lerp(a: Self, b: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return a;
        }
        if t >= 1.0 {
            return b;
        }
        Self {
            bg_app: lerp_color(a.bg_app, b.bg_app, t),
            bg_chrome: lerp_color(a.bg_chrome, b.bg_chrome, t),
            bg_surface: lerp_color(a.bg_surface, b.bg_surface, t),
            bg_elevated: lerp_color(a.bg_elevated, b.bg_elevated, t),
            bg_hover: lerp_color(a.bg_hover, b.bg_hover, t),
            bg_active: lerp_color(a.bg_active, b.bg_active, t),
            bg_input: lerp_color(a.bg_input, b.bg_input, t),
            border: lerp_color(a.border, b.border, t),
            border_strong: lerp_color(a.border_strong, b.border_strong, t),
            text_primary: lerp_color(a.text_primary, b.text_primary, t),
            text_secondary: lerp_color(a.text_secondary, b.text_secondary, t),
            text_muted: lerp_color(a.text_muted, b.text_muted, t),
            accent: lerp_color(a.accent, b.accent, t),
            accent_soft: lerp_color(a.accent_soft, b.accent_soft, t),
            on_accent_color: lerp_color(a.on_accent_color, b.on_accent_color, t),
            success: lerp_color(a.success, b.success, t),
            success_soft: lerp_color(a.success_soft, b.success_soft, t),
            warning: lerp_color(a.warning, b.warning, t),
            warning_soft: lerp_color(a.warning_soft, b.warning_soft, t),
            danger: lerp_color(a.danger, b.danger, t),
            danger_soft: lerp_color(a.danger_soft, b.danger_soft, t),
            genshin: lerp_color(a.genshin, b.genshin, t),
            hsr: lerp_color(a.hsr, b.hsr, t),
            zzz: lerp_color(a.zzz, b.zzz, t),
            backdrop: lerp_color(a.backdrop, b.backdrop, t),
        }
    }

    pub fn with_alpha(self, alpha: f32) -> Self {
        let a = alpha.clamp(0.0, 1.0);
        if a >= 0.999 {
            return self;
        }
        let mul = |c: Color| Color { a: c.a * a, ..c };
        Self {
            bg_app: mul(self.bg_app),
            bg_chrome: mul(self.bg_chrome),
            bg_surface: mul(self.bg_surface),
            bg_elevated: mul(self.bg_elevated),
            bg_hover: mul(self.bg_hover),
            bg_active: mul(self.bg_active),
            bg_input: mul(self.bg_input),
            border: mul(self.border),
            border_strong: mul(self.border_strong),
            text_primary: mul(self.text_primary),
            text_secondary: mul(self.text_secondary),
            text_muted: mul(self.text_muted),
            accent: mul(self.accent),
            accent_soft: mul(self.accent_soft),
            on_accent_color: mul(self.on_accent_color),
            success: mul(self.success),
            success_soft: mul(self.success_soft),
            warning: mul(self.warning),
            warning_soft: mul(self.warning_soft),
            danger: mul(self.danger),
            danger_soft: mul(self.danger_soft),
            genshin: mul(self.genshin),
            hsr: mul(self.hsr),
            zzz: mul(self.zzz),
            backdrop: mul(self.backdrop),
        }
    }
}

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

pub const fn hex(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub fn parse_hex_color(s: &str, fallback: Color) -> Color {
    let clean = s.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return hex(r, g, b);
        }
    }
    fallback
}

pub fn iced_theme(theme: AppTheme) -> Theme {
    let p = Palette::for_theme(theme);
    let iced_pal = iced::theme::Palette {
        background: p.bg_app,
        text: p.text_primary,
        primary: p.accent,
        success: p.success,
        warning: p.warning,
        danger: p.danger,
    };
    Theme::custom(
        match theme {
            AppTheme::Dark => "Ether Dark".to_string(),
            AppTheme::Light => "Ether Light".to_string(),
        },
        iced_pal,
    )
}

// ---------- Container Styles ----------

pub fn app_shell_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_app.into()),
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn chrome_bar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_chrome.into()),
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn rail_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_chrome.into()),
        text_color: Some(p.text_secondary),
        ..Default::default()
    }
}

pub fn card_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_surface.into()),
        text_color: Some(p.text_primary),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_btn_style(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_c) = match status {
            button::Status::Hovered => (p.bg_hover, p.border_strong),
            button::Status::Pressed => (p.bg_active, p.accent),
            _ => (p.bg_surface, p.border),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: p.text_primary,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 12.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn subpanel_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_elevated.into()),
        text_color: Some(p.text_primary),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn poster_frame_style(p: Palette, accent: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_elevated.into()),
        border: Border {
            color: Color { a: 0.45, ..accent },
            width: 1.5,
            radius: 13.0.into(),
        },
        ..Default::default()
    }
}

pub fn modal_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_surface.into()),
        text_color: Some(p.text_primary),
        border: Border {
            color: p.border_strong,
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: rgba(0, 0, 0, 0.35 * p.bg_surface.a),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }
}

pub fn backdrop_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.backdrop.into()),
        ..Default::default()
    }
}

pub fn pill_badge_style(bg: Color, border_col: Color, fg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        text_color: Some(fg),
        border: Border {
            color: Color {
                a: border_col.a * 0.28,
                ..border_col
            },
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn with_tooltip<'a, M: 'a>(
    content: impl Into<iced::Element<'a, M>>,
    tip: impl Into<String>,
    pos: iced::widget::tooltip::Position,
    p: Palette,
) -> iced::Element<'a, M> {
    iced::widget::tooltip(
        content,
        container(
            iced::widget::text(tip.into())
                .font(FONT_MEDIUM)
                .size(TEXT_META)
                .color(p.text_primary),
        )
        .padding([5, 9])
        .style(move |_| container::Style {
            background: Some(p.bg_elevated.into()),
            text_color: Some(p.text_primary),
            border: Border {
                color: p.border_strong,
                width: 1.0,
                radius: 6.0.into(),
            },
            shadow: Shadow {
                color: rgba(0, 0, 0, 0.24),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 12.0,
            },
            ..Default::default()
        }),
        pos,
    )
    .delay(std::time::Duration::from_millis(380))
    .gap(6.0)
    .into()
}

pub fn divider_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.border.into()),
        ..Default::default()
    }
}

// ---------- Button Styles ----------

pub fn ghost_btn(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg, border_c) = match status {
            button::Status::Active => {
                if active {
                    (Some(p.accent_soft.into()), p.accent, p.accent)
                } else {
                    (None, p.text_secondary, Color::TRANSPARENT)
                }
            }
            button::Status::Hovered => (
                Some(if active { p.accent_soft } else { p.bg_hover }.into()),
                if active { p.accent } else { p.text_primary },
                if active { p.accent } else { Color::TRANSPARENT },
            ),
            button::Status::Pressed => (
                Some(p.bg_active.into()),
                p.text_primary,
                p.border_strong,
            ),
            button::Status::Disabled => (None, p.text_muted, Color::TRANSPARENT),
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: border_c,
                width: if active { 1.0 } else { 0.0 },
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn subtle_btn(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg, border_c) = match status {
            button::Status::Active => (p.bg_elevated, p.text_primary, p.border),
            button::Status::Hovered => (p.bg_hover, p.text_primary, p.border_strong),
            button::Status::Pressed => (p.bg_active, p.text_primary, p.accent),
            button::Status::Disabled => (p.bg_elevated, p.text_muted, p.border),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn primary_btn(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let on_acc = p.on_accent();
        let (bg, fg) = match status {
            button::Status::Active => (p.accent, on_acc),
            button::Status::Hovered => (
                Color::from_rgba(
                    (p.accent.r + 0.07).min(1.0),
                    (p.accent.g + 0.07).min(1.0),
                    (p.accent.b + 0.07).min(1.0),
                    p.accent.a,
                ),
                on_acc,
            ),
            button::Status::Pressed => (p.accent, on_acc),
            button::Status::Disabled => (p.bg_elevated, p.text_muted),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_btn(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let white_faded = Color {
            a: p.danger.a,
            ..Color::WHITE
        };
        let (bg, fg, border_c) = match status {
            button::Status::Active => (p.danger_soft, p.danger, p.danger),
            button::Status::Hovered => (p.danger, white_faded, p.danger),
            button::Status::Pressed => (p.danger, white_faded, p.danger),
            button::Status::Disabled => (p.bg_elevated, p.text_muted, p.border),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn win_ctrl_btn(p: Palette, is_close: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg) = match status {
            button::Status::Active => (None, p.text_secondary),
            button::Status::Hovered => {
                if is_close {
                    (Some(p.danger.into()), Color::WHITE)
                } else {
                    (Some(p.bg_hover.into()), p.text_primary)
                }
            }
            button::Status::Pressed => {
                if is_close {
                    (Some(p.danger.into()), Color::WHITE)
                } else {
                    (Some(p.bg_active.into()), p.text_primary)
                }
            }
            button::Status::Disabled => (None, p.text_muted),
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                radius: 5.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn pill_tab_btn(
    p: Palette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg) = match status {
            button::Status::Active => (None, if active { p.accent } else { p.text_secondary }),
            button::Status::Hovered => (
                if active {
                    None
                } else {
                    Some(Color { a: p.bg_hover.a * 0.55, ..p.bg_hover }.into())
                },
                if active { p.accent } else { p.text_primary },
            ),
            button::Status::Pressed => (
                Some(Color { a: p.bg_active.a * 0.5, ..p.bg_active }.into()),
                p.text_primary,
            ),
            button::Status::Disabled => (None, p.text_muted),
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn palette_row_btn(
    p: Palette,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_c) = if selected {
            (
                Some(p.bg_active.into()),
                Color {
                    a: (p.accent.a * 0.45).clamp(0.0, 1.0),
                    ..p.accent
                },
            )
        } else {
            let bg = match status {
                button::Status::Hovered => Some(Color { a: p.bg_hover.a * 0.65, ..p.bg_hover }.into()),
                button::Status::Pressed => Some(Color { a: p.bg_active.a * 0.55, ..p.bg_active }.into()),
                _ => None,
            };
            (bg, Color::TRANSPARENT)
        };
        button::Style {
            background: bg,
            text_color: p.text_primary,
            border: Border {
                color: border_c,
                width: if selected { 1.0 } else { 0.0 },
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn segmented_tab_btn(
    p: Palette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg) = match status {
            button::Status::Active => {
                if active {
                    (Some(p.bg_elevated.into()), p.text_primary)
                } else {
                    (None, p.text_secondary)
                }
            }
            button::Status::Hovered => (
                Some(if active { p.bg_elevated } else { p.bg_hover }.into()),
                p.text_primary,
            ),
            button::Status::Pressed => (Some(p.bg_active.into()), p.text_primary),
            button::Status::Disabled => (None, p.text_muted),
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: if active { p.border_strong } else { Color::TRANSPARENT },
                width: if active { 1.0 } else { 0.0 },
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn calendar_day_btn(
    p: Palette,
    in_month: bool,
    is_today: bool,
    is_selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_c, fg) = if is_selected {
            (p.accent, p.accent, p.on_accent())
        } else if is_today {
            let b = match status {
                button::Status::Hovered => p.bg_hover,
                _ => p.accent_soft,
            };
            (b, p.accent, p.accent)
        } else if in_month {
            let b = match status {
                button::Status::Hovered => p.bg_hover,
                _ => p.bg_elevated,
            };
            (b, p.border, p.text_primary)
        } else {
            let b = match status {
                button::Status::Hovered => p.bg_hover,
                _ => p.bg_app,
            };
            (b, Color::TRANSPARENT, p.text_muted)
        };

        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: Border {
                color: border_c,
                width: if is_selected || is_today || in_month { 1.0 } else { 0.0 },
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

// ---------- Input & Scrollable Styles ----------

pub fn input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_c = match status {
            text_input::Status::Focused { .. } => p.accent,
            text_input::Status::Hovered => p.border_strong,
            _ => p.border,
        };
        text_input::Style {
            background: p.bg_input.into(),
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 8.0.into(),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text_primary,
            selection: p.accent_soft,
        }
    }
}

pub fn underline_input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, _status| text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        icon: p.text_muted,
        placeholder: p.text_muted,
        value: p.text_primary,
        selection: p.accent_soft,
    }
}

pub fn text_editor_style(
    p: Palette,
) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, _status| text_editor::Style {
        background: Color::TRANSPARENT.into(),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        placeholder: p.text_muted,
        value: p.text_primary,
        selection: p.accent_soft,
    }
}

pub fn pick_list_style(p: Palette) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| {
        let border_c = match status {
            pick_list::Status::Opened { .. } => p.accent,
            pick_list::Status::Hovered => p.border_strong,
            pick_list::Status::Active => p.border,
        };
        pick_list::Style {
            text_color: p.text_primary,
            placeholder_color: p.text_muted,
            handle_color: p.text_secondary,
            background: p.bg_input.into(),
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 8.0.into(),
            },
        }
    }
}

pub fn toggler_style(p: Palette) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    move |_, status| {
        let is_toggled = matches!(
            status,
            toggler::Status::Active { is_toggled: true }
                | toggler::Status::Hovered { is_toggled: true }
                | toggler::Status::Disabled { is_toggled: true }
        );
        let bg = if is_toggled { p.accent } else { p.bg_elevated };
        let bg_border = if is_toggled { p.accent } else { p.border_strong };
        let fg = if is_toggled {
            p.on_accent()
        } else {
            p.text_secondary
        };
        toggler::Style {
            background: bg.into(),
            background_border_width: 1.0,
            background_border_color: bg_border,
            foreground: fg.into(),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: Some(p.text_primary),
            border_radius: None,
            padding_ratio: 0.15,
        }
    }
}

pub fn thin_v_scroll() -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new().width(5).scroller_width(4),
    )
}

pub fn thin_scrollable(p: Palette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut style = scrollable::default(theme, status);
        style.vertical_rail.background = None;
        style.vertical_rail.scroller.background = p.border_strong.into();
        style.vertical_rail.scroller.border.radius = 4.0.into();
        style.horizontal_rail.background = None;
        style.horizontal_rail.scroller.background = p.border_strong.into();
        style.horizontal_rail.scroller.border.radius = 4.0.into();
        style
    }
}
