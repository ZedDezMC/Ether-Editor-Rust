use iced::font::{Family, Font, Stretch, Style, Weight};
use iced::widget::{button, container, scrollable, text_editor, text_input};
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
pub const TEXT_PAGE_TITLE: f32 = 26.0;
pub const TEXT_KPI: f32 = 23.0;
pub const TEXT_MODAL_TITLE: f32 = 18.0;
pub const TEXT_SECTION_TITLE: f32 = 16.5;
pub const TEXT_BODY: f32 = 14.5;
pub const TEXT_CONTROL: f32 = 14.0;
pub const TEXT_META: f32 = 13.0;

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
                accent: hex(0x02, 0x84, 0xc7),
                accent_soft: rgba(0x02, 0x84, 0xc7, 0.11),
                success: hex(0x05, 0x96, 0x69),
                success_soft: rgba(0x05, 0x96, 0x69, 0.11),
                warning: hex(0xd9, 0x77, 0x06),
                warning_soft: rgba(0xd9, 0x77, 0x06, 0.12),
                danger: hex(0xdc, 0x26, 0x26),
                danger_soft: rgba(0xdc, 0x26, 0x26, 0.11),
                genshin: hex(0x02, 0x84, 0xc7),
                hsr: hex(0x93, 0x33, 0xea),
                zzz: hex(0xea, 0x58, 0x0c),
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
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn rail_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_chrome.into()),
        text_color: Some(p.text_secondary),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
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
            color: Color { a: 0.35, ..accent },
            width: 1.0,
            radius: 8.0.into(),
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
            color: rgba(0, 0, 0, 0.35),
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
            color: border_col,
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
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
        let (bg, fg) = match status {
            button::Status::Active => (p.accent, hex(0x09, 0x0d, 0x14)),
            button::Status::Hovered => (
                Color::from_rgb(
                    (p.accent.r + 0.07).min(1.0),
                    (p.accent.g + 0.07).min(1.0),
                    (p.accent.b + 0.07).min(1.0),
                ),
                hex(0x09, 0x0d, 0x14),
            ),
            button::Status::Pressed => (p.accent, hex(0x09, 0x0d, 0x14)),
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
        let (bg, fg, border_c) = match status {
            button::Status::Active => (p.danger_soft, p.danger, p.danger),
            button::Status::Hovered => (p.danger, Color::WHITE, p.danger),
            button::Status::Pressed => (p.danger, Color::WHITE, p.danger),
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
            (p.accent, p.accent, hex(0x09, 0x0d, 0x14))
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

pub fn text_editor_style(
    p: Palette,
) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, _status| text_editor::Style {
        background: p.bg_surface.into(),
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
