use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{
    button, canvas as canvas_widget, column, container, image, mouse_area, pick_list, progress_bar,
    row, scrollable, space, stack, text, text_input,
};
use iced::{
    Alignment, Color, ContentFit, Element, Fill, FillPortion, Length, Point, Rectangle, Renderer,
    Size, Theme,
};

use ether_core::strings::{self, app as sa, onboarding as so, settings as ss};
use ether_core::theme::AppTheme;

use crate::icons::Icon;
use crate::motion_box::{MotionBox, spinner};
use crate::theme::{self, Palette};
use crate::views::home::GameCardState;
use crate::views::settings::{UI_SCALES, format_ui_scale_label};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingStep {
    Welcome = 0,
    Appearance = 1,
    Environment = 2,
    GameData = 3,
    BotAccount = 4,
}

impl OnboardingStep {
    pub const SETUP_STEPS: [Self; 4] = [
        Self::Appearance,
        Self::Environment,
        Self::GameData,
        Self::BotAccount,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn setup_index(self) -> Option<usize> {
        match self {
            Self::Welcome => None,
            Self::Appearance => Some(0),
            Self::Environment => Some(1),
            Self::GameData => Some(2),
            Self::BotAccount => Some(3),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Welcome => sa::NAME,
            Self::Appearance => so::STEP_1_LABEL,
            Self::Environment => so::STEP_2_LABEL,
            Self::GameData => so::STEP_3_LABEL,
            Self::BotAccount => so::STEP_4_LABEL,
        }
    }

    pub fn prev(self) -> Option<Self> {
        match self {
            Self::Welcome => None,
            Self::Appearance => Some(Self::Welcome),
            Self::Environment => Some(Self::Appearance),
            Self::GameData => Some(Self::Environment),
            Self::BotAccount => Some(Self::GameData),
        }
    }

    pub fn next(self) -> Option<Self> {
        match self {
            Self::Welcome => Some(Self::Appearance),
            Self::Appearance => Some(Self::Environment),
            Self::Environment => Some(Self::GameData),
            Self::GameData => Some(Self::BotAccount),
            Self::BotAccount => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum OnboardingMsg {
    GoStep(OnboardingStep),
    Back,
    Next,
    Skip,
    Finish,
    SelectTheme(AppTheme),
    UiScaleChanged(String),
    RecheckWebView2,
    DownloadWebView2,
    OpenWebView2Page,
    StartDownloadGame(String),
    CancelDownloadGame(String),
    HoverGame(usize, bool),
    BotUserChanged(String),
    BotPasswordChanged(String),
    VerifyBot,
    OpenBotGuide,
}

pub struct OnboardingViewProps<'a> {
    pub palette: Palette,
    pub app_logo: image::Handle,
    pub app_theme: AppTheme,
    pub ui_scale_setting: f32,
    pub logical_width: f32,
    pub step: OnboardingStep,
    pub is_replay: bool,
    pub wv2_version: Option<&'a str>,
    pub wv2_downloading: bool,
    pub wv2_notice: Option<&'a (bool, String)>,
    pub games: &'a [GameCardState],
    pub bot_user: &'a str,
    pub bot_password: &'a str,
    pub bot_dirty: bool,
    pub bot_verified: bool,
    pub bot_verifying: bool,
    pub bot_status: Option<&'a (bool, String)>,
    pub existing_bot_user: &'a str,
    pub reduced: bool,
    pub spinner_angle: f32,
    pub pulse_alpha: f32,
    pub step_enter: f32,
    pub step_dir: f32,
    pub step_progress: f32,
    pub celebrate_pop: f32,
    pub game_hover: [f32; 3],
}

fn stagger_t(base: f32, delay: f32, reduced: bool) -> f32 {
    if reduced {
        return base.clamp(0.0, 1.0);
    }
    ((base - delay) / (1.0 - delay).max(0.01)).clamp(0.0, 1.0)
}

pub fn view_onboarding<'a>(props: OnboardingViewProps<'a>) -> Element<'a, OnboardingMsg> {
    if props.step == OnboardingStep::Welcome {
        return view_splash_hero(&props);
    }

    let p = props.palette;
    let is_compact = props.logical_width < 880.0;
    let step_t = props.step_enter.clamp(0.0, 1.0);
    let setup_idx = props.step.setup_index().unwrap_or(0);

    let stepper = view_stepper(p, props.step, props.step_progress);

    let head_t = stagger_t(step_t, 0.0, props.reduced);
    let body_t = stagger_t(step_t, 0.14, props.reduced);

    let p_head = p.with_alpha(head_t);
    let p_body = p.with_alpha(body_t);

    let step_body: Element<'a, OnboardingMsg> = match props.step {
        OnboardingStep::Welcome => unreachable!(),
        OnboardingStep::Appearance => view_step_appearance(&props, p_head, p_body),
        OnboardingStep::Environment => view_step_environment(&props, p_head, p_body),
        OnboardingStep::GameData => view_step_game_data(&props, p_head, p_body),
        OnboardingStep::BotAccount => view_step_bot(&props, p_head, p_body),
    };

    let animated_step_body: Element<'a, OnboardingMsg> = if !props.reduced && step_t < 0.998 {
        let ox = (1.0 - step_t) * 18.0 * props.step_dir;
        MotionBox::new(step_body).offset(ox, 0.0).clip(true).into()
    } else {
        step_body
    };

    let cur_str = (setup_idx + 1).to_string();
    let total_str = OnboardingStep::SETUP_STEPS.len().to_string();
    let step_meta = strings::fmt(
        so::STEP_COUNTER,
        &[("current", &cur_str), ("total", &total_str)],
    );

    let mut right_actions = row![].spacing(10).align_y(Alignment::Center);
    if props.step.prev().is_some() {
        right_actions = right_actions.push(
            button(
                row![
                    Icon::ChevronLeft.view(15.0, p.text_secondary),
                    text(so::BTN_BACK)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([9, 16])
            .on_press(OnboardingMsg::Back)
            .style(theme::subtle_btn(p)),
        );
    }

    if props.step.next().is_some() {
        right_actions = right_actions.push(
            button(
                row![
                    text(so::BTN_NEXT)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                    Icon::ChevronRight.view(15.0, p.on_accent()),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([9, 20])
            .on_press(OnboardingMsg::Next)
            .style(theme::primary_btn(p)),
        );
    } else {
        let finish_label = if props.is_replay {
            so::BTN_FINISH_REPLAY
        } else {
            so::BTN_FINISH
        };
        right_actions = right_actions.push(
            button(
                row![
                    Icon::Check.view(15.0, p.on_accent()),
                    text(finish_label)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([9, 20])
            .on_press(OnboardingMsg::Finish)
            .style(theme::primary_btn(p)),
        );
    }

    let footer = row![
        button(
            text(so::BTN_SKIP)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_CONTROL)
                .color(p.text_muted),
        )
        .padding([8, 12])
        .on_press(OnboardingMsg::Skip)
        .style(theme::ghost_btn(p, false)),
        text(step_meta).size(theme::TEXT_META).color(p.text_muted),
        space::horizontal(),
        right_actions,
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let right_panel = container(
        column![
            stepper,
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
            scrollable(container(animated_step_body).width(Fill).padding([6, 4]))
                .height(Fill)
                .direction(theme::thin_v_scroll())
                .style(theme::thin_scrollable(p)),
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
            footer,
        ]
        .spacing(16)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .padding([22, 28])
    .style(theme::card_style(p));

    if is_compact {
        return container(
            container(right_panel)
                .width(Fill)
                .height(Fill)
                .max_width(720),
        )
        .width(Fill)
        .height(Fill)
        .padding([16, 20])
        .align_x(Alignment::Center)
        .into();
    }

    let left_stage = view_left_stage(&props, step_t);

    let split = container(
        row![
            container(left_stage).width(FillPortion(42)).height(Fill),
            container(right_panel).width(FillPortion(58)).height(Fill),
        ]
        .spacing(18)
        .width(Fill)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .max_width(1140);

    container(split)
        .width(Fill)
        .height(Fill)
        .padding([20, 28])
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}

// ============================================================================
// Step 0: Atmospheric Splash Hero
// ============================================================================

fn view_splash_hero<'a>(props: &OnboardingViewProps<'a>) -> Element<'a, OnboardingMsg> {
    let p = props.palette;
    let t = props.step_enter.clamp(0.0, 1.0);
    let t1 = stagger_t(t, 0.0, props.reduced);
    let t2 = stagger_t(t, 0.12, props.reduced);
    let t3 = stagger_t(t, 0.24, props.reduced);
    let p1 = p.with_alpha(t1);
    let p2 = p.with_alpha(t2);
    let p3 = p.with_alpha(t3);

    let bg = canvas_widget(OnboardingAuraCanvas {
        accent: p.accent,
        secondary: p.hsr,
        is_light: props.app_theme == AppTheme::Light,
        alpha: p.bg_surface.a,
        centered: true,
    })
    .width(Fill)
    .height(Fill);

    let emblem = container(
        image(props.app_logo.clone())
            .width(Length::Fixed(64.0))
            .height(Length::Fixed(64.0))
            .opacity(t1 * p.bg_surface.a)
            .content_fit(ContentFit::Contain),
    )
    .width(Length::Fixed(92.0))
    .height(Length::Fixed(92.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(move |_| container::Style {
        background: Some(p1.bg_surface.into()),
        border: iced::Border {
            color: Color {
                a: 0.45 * p1.accent.a,
                ..p1.accent
            },
            width: 1.5,
            radius: 24.0.into(),
        },
        shadow: iced::Shadow {
            color: Color {
                a: 0.22 * p1.accent.a,
                ..p1.accent
            },
            offset: iced::Vector::new(0.0, 10.0),
            blur_radius: 32.0,
        },
        ..Default::default()
    });

    let emblem_el: Element<'a, OnboardingMsg> = if !props.reduced && t1 < 0.998 {
        MotionBox::new(emblem)
            .scale(0.92 + 0.08 * t1)
            .offset(0.0, (1.0 - t1) * 14.0)
            .into()
    } else {
        emblem.into()
    };

    let heading_block = column![
        text(so::WELCOME_TITLE)
            .font(theme::FONT_BOLD)
            .size(32)
            .color(p2.text_primary),
        container(
            text(so::SPLASH_TAGLINE)
                .size(15.5)
                .color(p2.text_secondary)
                .align_x(Alignment::Center),
        )
        .max_width(520),
    ]
    .spacing(10)
    .align_x(Alignment::Center);

    let heading_el: Element<'a, OnboardingMsg> = if !props.reduced && t2 < 0.998 {
        MotionBox::new(heading_block)
            .offset(0.0, (1.0 - t2) * 12.0)
            .into()
    } else {
        heading_block.into()
    };

    let mut game_chips = row![].spacing(12).align_y(Alignment::Center);
    for g in props.games {
        let gcol = p3.game_color(g.game_id);
        let chip = container(
            row![
                image(g.poster.clone())
                    .width(Length::Fixed(24.0))
                    .height(Length::Fixed(24.0))
                    .border_radius(6.0)
                    .opacity(t3 * p.bg_surface.a)
                    .content_fit(ContentFit::Cover),
                text(g.display_name)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .color(p3.text_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .style(move |_| container::Style {
            background: Some(p3.bg_surface.into()),
            border: iced::Border {
                color: Color {
                    a: 0.45 * gcol.a,
                    ..gcol
                },
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        });
        game_chips = game_chips.push(chip);
    }

    let cta_block = column![
        game_chips,
        space::vertical().height(Length::Fixed(8.0)),
        button(
            row![
                text(so::SPLASH_CTA)
                    .font(theme::FONT_SEMIBOLD)
                    .size(15.5),
                Icon::ChevronRight.view(17.0, p3.on_accent()),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([12, 28])
        .on_press(OnboardingMsg::Next)
        .style(theme::primary_btn(p3)),
        button(
            text(so::BTN_SKIP)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_CONTROL)
                .color(p3.text_muted),
        )
        .padding([6, 14])
        .on_press(OnboardingMsg::Skip)
        .style(theme::ghost_btn(p3, false)),
    ]
    .spacing(12)
    .align_x(Alignment::Center);

    let cta_el: Element<'a, OnboardingMsg> = if !props.reduced && t3 < 0.998 {
        MotionBox::new(cta_block)
            .offset(0.0, (1.0 - t3) * 10.0)
            .into()
    } else {
        cta_block.into()
    };

    let fg = container(
        column![emblem_el, heading_el, cta_el]
            .spacing(22)
            .align_x(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .padding(32)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center);

    stack![bg, fg].width(Fill).height(Fill).into()
}

// ============================================================================
// Left Column: Live Visual Stage (changes per step)
// ============================================================================

fn view_left_stage<'a>(props: &OnboardingViewProps<'a>, step_t: f32) -> Element<'a, OnboardingMsg> {
    let p = props.palette;
    let p_stage = p.with_alpha(step_t);

    let (primary_aura, secondary_aura) = match props.step {
        OnboardingStep::Welcome | OnboardingStep::Appearance => (p.accent, p.hsr),
        OnboardingStep::Environment => {
            if props.wv2_version.is_some() {
                (p.success, p.accent)
            } else {
                (p.warning, p.accent)
            }
        }
        OnboardingStep::GameData => (p.hsr, p.genshin),
        OnboardingStep::BotAccount => {
            let bot_ok = props.bot_verified
                || (!props.bot_dirty && !props.existing_bot_user.trim().is_empty());
            if bot_ok {
                (p.success, p.accent)
            } else {
                (p.accent, p.zzz)
            }
        }
    };

    let aura = canvas_widget(OnboardingAuraCanvas {
        accent: primary_aura,
        secondary: secondary_aura,
        is_light: props.app_theme == AppTheme::Light,
        alpha: p.bg_surface.a,
        centered: false,
    })
    .width(Fill)
    .height(Fill);

    let stage_inner: Element<'a, OnboardingMsg> = match props.step {
        OnboardingStep::Welcome | OnboardingStep::Appearance => {
            view_stage_appearance(props, p_stage)
        }
        OnboardingStep::Environment => view_stage_environment(props, p_stage),
        OnboardingStep::GameData => view_stage_games(props, p_stage),
        OnboardingStep::BotAccount => view_stage_bot(props, p_stage),
    };

    let animated_inner: Element<'a, OnboardingMsg> = if !props.reduced && step_t < 0.998 {
        MotionBox::new(stage_inner)
            .scale(0.96 + 0.04 * step_t)
            .offset(0.0, (1.0 - step_t) * 10.0)
            .into()
    } else {
        stage_inner
    };

    let overlay = container(animated_inner)
        .width(Fill)
        .height(Fill)
        .padding([24, 24])
        .align_x(Alignment::Center)
        .align_y(Alignment::Center);

    container(stack![aura, overlay].width(Fill).height(Fill))
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(p.bg_chrome.into()),
            border: iced::Border {
                color: p.border,
                width: 1.0,
                radius: 14.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Step 1 Stage: Live Mini Ether Editor preview reacting to Dark/Light & UI Scale.
fn view_stage_appearance<'a>(
    props: &OnboardingViewProps<'a>,
    p: Palette,
) -> Element<'a, OnboardingMsg> {
    let dot = |col: Color| {
        container(space::horizontal())
            .width(Length::Fixed(8.0))
            .height(Length::Fixed(8.0))
            .style(move |_| container::Style {
                background: Some(col.into()),
                border: iced::Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
    };

    let mini_titlebar = container(
        row![
            dot(p.danger),
            dot(p.warning),
            dot(p.success),
            space::horizontal().width(Length::Fixed(6.0)),
            text(sa::NAME)
                .font(theme::FONT_SEMIBOLD)
                .size(12)
                .color(p.text_primary),
            space::horizontal(),
            container(
                text(so::STAGE_PREVIEW_TAB)
                    .font(theme::FONT_MEDIUM)
                    .size(11.5)
                    .color(p.accent),
            )
            .padding([2, 8])
            .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([9, 12])
    .style(theme::chrome_bar_style(p));

    let code_lines = column![
        row![
            text("1").font(theme::FONT_CODE).size(12).color(p.text_muted),
            text("{{Character Infobox")
                .font(theme::FONT_CODE)
                .size(12.5)
                .color(p.hsr),
        ]
        .spacing(12),
        row![
            text("2").font(theme::FONT_CODE).size(12).color(p.text_muted),
            text("|title   = ").font(theme::FONT_CODE).size(12.5).color(p.text_secondary),
            text("Kafka").font(theme::FONT_CODE).size(12.5).color(p.text_primary),
        ]
        .spacing(12),
        row![
            text("3").font(theme::FONT_CODE).size(12).color(p.text_muted),
            text("|faction = ").font(theme::FONT_CODE).size(12.5).color(p.text_secondary),
            text("[[Thợ Săn Stellaron]]")
                .font(theme::FONT_CODE)
                .size(12.5)
                .color(p.accent),
        ]
        .spacing(12),
        row![
            text("4").font(theme::FONT_CODE).size(12).color(p.text_muted),
            text("}}").font(theme::FONT_CODE).size(12.5).color(p.hsr),
        ]
        .spacing(12),
        space::vertical().height(Length::Fixed(4.0)),
        row![
            text("5").font(theme::FONT_CODE).size(12).color(p.text_muted),
            text("'''Kafka''' là nhân vật chơi được")
                .font(theme::FONT_CODE)
                .size(12.5)
                .color(p.text_primary),
        ]
        .spacing(12),
        row![
            text("6").font(theme::FONT_CODE).size(12).color(p.text_muted),
            text("trong ''[[Honkai: Star Rail]]''.")
                .font(theme::FONT_CODE)
                .size(12.5)
                .color(p.success),
        ]
        .spacing(12),
    ]
    .spacing(6);

    let scale_label = format_ui_scale_label(props.ui_scale_setting);
    let theme_label = match props.app_theme {
        AppTheme::Dark => ss::THEME_DARK,
        AppTheme::Light => ss::THEME_LIGHT,
    };

    let mini_footer = container(
        row![
            match props.app_theme {
                AppTheme::Dark => Icon::Moon.view(13.0, p.accent),
                AppTheme::Light => Icon::Sun.view(13.0, p.warning),
            },
            text(theme_label)
                .font(theme::FONT_MEDIUM)
                .size(12)
                .color(p.text_secondary),
            space::horizontal(),
            text(strings::fmt(
                so::STAGE_PREVIEW_SCALE_BADGE,
                &[("scale", &scale_label)],
            ))
            .font(theme::FONT_MEDIUM)
            .size(12)
            .color(p.text_secondary),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([8, 12])
    .style(theme::subpanel_style(p));

    let window_frame = container(
        column![
            mini_titlebar,
            container(code_lines).width(Fill).padding([16, 14]),
            container(mini_footer).width(Fill).padding([0, 10]),
            space::vertical().height(Length::Fixed(10.0)),
        ]
        .width(Fill),
    )
    .width(Fill)
    .max_width(370)
    .style(theme::modal_style(p));

    column![window_frame]
        .width(Fill)
        .align_x(Alignment::Center)
        .into()
}

/// Step 2 Stage: Simulated Fandom Preview frame with BOUNCY ready/missing badge.
fn view_stage_environment<'a>(
    props: &OnboardingViewProps<'a>,
    p: Palette,
) -> Element<'a, OnboardingMsg> {
    let ready = props.wv2_version.is_some();
    let bar = |w: Length, h: f32, col: Color| {
        container(space::horizontal())
            .width(w)
            .height(Length::Fixed(h))
            .style(move |_| container::Style {
                background: Some(col.into()),
                border: iced::Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
    };

    let line_col = if ready {
        Color {
            a: 0.25 * p.text_secondary.a,
            ..p.text_secondary
        }
    } else {
        Color {
            a: 0.14 * p.text_muted.a,
            ..p.text_muted
        }
    };
    let accent_line = if ready { p.accent_soft } else { p.bg_elevated };

    let preview_body = row![
        column![
            bar(Length::FillPortion(8), 10.0, line_col),
            bar(Length::Fill, 8.0, line_col),
            bar(Length::FillPortion(9), 8.0, line_col),
            space::vertical().height(Length::Fixed(6.0)),
            bar(Length::FillPortion(6), 10.0, accent_line),
            bar(Length::Fill, 8.0, line_col),
            bar(Length::FillPortion(7), 8.0, line_col),
        ]
        .spacing(8)
        .width(FillPortion(65)),
        container(
            column![
                bar(Length::Fill, 42.0, accent_line),
                bar(Length::Fill, 8.0, line_col),
                bar(Length::FillPortion(8), 8.0, line_col),
            ]
            .spacing(7),
        )
        .padding(8)
        .width(FillPortion(35))
        .style(theme::subpanel_style(p)),
    ]
    .spacing(12);

    let badge: Element<'a, OnboardingMsg> = if let Some(ver) = props.wv2_version {
        let b = container(
            row![
                Icon::Check.view(15.0, p.success),
                text(strings::fmt(so::STAGE_WV2_READY_PILL, &[("version", ver)]))
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_META)
                    .color(p.success),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([7, 14])
        .style(theme::pill_badge_style(p.success_soft, p.success, p.success));
        if !props.reduced && (props.celebrate_pop - 1.0).abs() > 0.002 {
            MotionBox::new(b).scale(props.celebrate_pop).into()
        } else {
            b.into()
        }
    } else {
        container(
            row![
                Icon::Alert.view(15.0, p.warning),
                text(so::STAGE_WV2_MISSING_PILL)
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_META)
                    .color(p.warning),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([7, 14])
        .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning))
        .into()
    };

    let frame = container(
        column![
            row![
                Icon::Eye.view(15.0, if ready { p.success } else { p.warning }),
                column![
                    text(so::STAGE_WV2_PREVIEW_TITLE)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_primary),
                    text(so::STAGE_WV2_PREVIEW_META)
                        .size(11.5)
                        .color(p.text_muted),
                ]
                .spacing(2),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
            preview_body,
        ]
        .spacing(14),
    )
    .width(Fill)
    .max_width(360)
    .padding([18, 18])
    .style(theme::modal_style(p));

    column![frame, badge]
        .spacing(16)
        .width(Fill)
        .align_x(Alignment::Center)
        .into()
}

/// Step 3 Stage: 3 large illuminated game posters + ready count.
fn view_stage_games<'a>(
    props: &OnboardingViewProps<'a>,
    p: Palette,
) -> Element<'a, OnboardingMsg> {
    let ready_count = props.games.iter().filter(|g| g.installed).count();
    let ready_str = ready_count.to_string();

    let mut posters_row = row![].spacing(14).align_y(Alignment::Center);
    for (idx, g) in props.games.iter().enumerate() {
        let accent = p.game_color(g.game_id);
        let active = g.installed || g.downloading;
        let hov = if props.reduced {
            0.0
        } else {
            props.game_hover.get(idx).copied().unwrap_or(0.0).clamp(0.0, 1.2)
        };
        let frame_col = if active || hov > 0.05 {
            accent
        } else {
            Color {
                a: 0.35 * p.border_strong.a,
                ..p.border_strong
            }
        };
        let poster_img = image(g.poster.clone())
            .width(Length::Fixed(78.0))
            .height(Length::Fixed(78.0))
            .border_radius(14.0)
            .opacity(if active {
                p.bg_surface.a
            } else {
                (0.48 + 0.35 * hov).min(1.0) * p.bg_surface.a
            })
            .content_fit(ContentFit::Cover);

        let framed = container(poster_img)
            .padding(2.5)
            .style(theme::poster_frame_style(p, frame_col));

        let badge_line: Element<'a, OnboardingMsg> = if g.installed {
            row![
                Icon::Check.view(12.0, p.success),
                text(g.short_name)
                    .font(theme::FONT_SEMIBOLD)
                    .size(12)
                    .color(p.success),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        } else if g.downloading {
            text(format!("{}%", g.progress_pct.clamp(0, 100)))
                .font(theme::FONT_CODE)
                .size(12)
                .color(accent)
                .into()
        } else {
            text(g.short_name)
                .font(theme::FONT_MEDIUM)
                .size(12)
                .color(p.text_muted)
                .into()
        };

        let item = column![framed, badge_line]
            .spacing(7)
            .align_x(Alignment::Center);
        let item_el: Element<'a, OnboardingMsg> = if hov > 0.002 {
            MotionBox::new(item)
                .offset(0.0, -4.0 * hov)
                .scale(1.0 + 0.04 * hov)
                .into()
        } else {
            item.into()
        };
        posters_row = posters_row.push(item_el);
    }

    let status_pill = container(
        row![
            Icon::Database.view(15.0, if ready_count > 0 { p.success } else { p.accent }),
            text(strings::fmt(so::STAGE_GAMES_READY, &[("ready", &ready_str)]))
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_CONTROL)
                .color(if ready_count > 0 { p.success } else { p.text_primary }),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([8, 16])
    .style(theme::pill_badge_style(
        if ready_count > 0 { p.success_soft } else { p.bg_surface },
        if ready_count > 0 { p.success } else { p.border_strong },
        if ready_count > 0 { p.success } else { p.text_primary },
    ));

    column![
        posters_row,
        status_pill,
        container(
            text(so::STAGE_GAMES_HINT)
                .size(theme::TEXT_META)
                .color(p.text_secondary)
                .align_x(Alignment::Center),
        )
        .max_width(330),
    ]
    .spacing(18)
    .width(Fill)
    .align_x(Alignment::Center)
    .into()
}

/// Step 4 Stage: Ether Editor <-> Fandom Wiki connection diagram + BOUNCY check + 4-item readiness summary.
fn view_stage_bot<'a>(props: &OnboardingViewProps<'a>, p: Palette) -> Element<'a, OnboardingMsg> {
    let bot_ok =
        props.bot_verified || (!props.bot_dirty && !props.existing_bot_user.trim().is_empty());
    let link_col = if bot_ok { p.success } else { p.border_strong };

    let app_node = container(
        column![
            image(props.app_logo.clone())
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .opacity(p.bg_surface.a)
                .content_fit(ContentFit::Contain),
            text(so::STAGE_BOT_NODE_APP)
                .font(theme::FONT_SEMIBOLD)
                .size(12)
                .color(p.text_primary),
        ]
        .spacing(6)
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(108.0))
    .padding([12, 10])
    .align_x(Alignment::Center)
    .style(theme::card_style(p));

    let wiki_node = container(
        column![
            Icon::Upload.view(24.0, if bot_ok { p.success } else { p.accent }),
            text(so::STAGE_BOT_NODE_WIKI)
                .font(theme::FONT_SEMIBOLD)
                .size(12)
                .color(p.text_primary),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(112.0))
    .padding([12, 10])
    .align_x(Alignment::Center)
    .style(theme::card_style(p));

    let center_badge_raw = container(if bot_ok {
        Icon::Check.view(16.0, p.success)
    } else {
        Icon::Key.view(15.0, p.text_secondary)
    })
    .width(Length::Fixed(34.0))
    .height(Length::Fixed(34.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(theme::pill_badge_style(
        if bot_ok { p.success_soft } else { p.bg_elevated },
        link_col,
        if bot_ok { p.success } else { p.text_secondary },
    ));

    let center_badge: Element<'a, OnboardingMsg> =
        if bot_ok && !props.reduced && (props.celebrate_pop - 1.0).abs() > 0.002 {
            MotionBox::new(center_badge_raw)
                .scale(props.celebrate_pop)
                .into()
        } else {
            center_badge_raw.into()
        };

    let connector = || {
        container(space::horizontal())
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(2.0))
            .style(move |_| container::Style {
                background: Some(link_col.into()),
                ..Default::default()
            })
    };

    let diagram = row![app_node, connector(), center_badge, connector(), wiki_node]
        .spacing(6)
        .align_y(Alignment::Center);

    let dpapi_pill = container(
        row![
            Icon::Key.view(13.0, if bot_ok { p.success } else { p.text_secondary }),
            text(if bot_ok {
                so::STAGE_BOT_CONNECTED
            } else {
                so::STAGE_BOT_DPAPI
            })
            .font(theme::FONT_MEDIUM)
            .size(12)
            .color(if bot_ok { p.success } else { p.text_secondary }),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([5, 12])
    .style(theme::pill_badge_style(
        if bot_ok { p.success_soft } else { p.bg_surface },
        if bot_ok { p.success } else { p.border },
        if bot_ok { p.success } else { p.text_secondary },
    ));

    // Readiness Summary (4 items)
    let ready_games = props.games.iter().filter(|g| g.installed).count();
    let active_dl = props
        .games
        .iter()
        .filter(|g| g.downloading && !g.dl_closing)
        .count();
    let games_val = if active_dl > 0 {
        let r = ready_games.to_string();
        let a = active_dl.to_string();
        strings::fmt(so::SUMMARY_GAMES_DOWNLOADING, &[("ready", &r), ("active", &a)])
    } else {
        let r = ready_games.to_string();
        strings::fmt(so::SUMMARY_GAMES_COUNT, &[("ready", &r)])
    };
    let theme_val = format!(
        "{} · {}",
        match props.app_theme {
            AppTheme::Dark => ss::THEME_DARK,
            AppTheme::Light => ss::THEME_LIGHT,
        },
        format_ui_scale_label(props.ui_scale_setting),
    );
    let wv2_val = if let Some(ver) = props.wv2_version {
        format!("v{ver}")
    } else {
        so::SUMMARY_OPTIONAL.to_string()
    };
    let bot_val = if bot_ok {
        so::SUMMARY_READY.to_string()
    } else {
        so::SUMMARY_OPTIONAL.to_string()
    };

    let summary_row = |label: &'static str, value: String, ok: bool| {
        row![
            if ok {
                Icon::Check.view(13.0, p.success)
            } else {
                Icon::Alert.view(13.0, p.text_muted)
            },
            text(label)
                .size(theme::TEXT_META)
                .color(p.text_secondary)
                .width(Fill),
            text(value)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(if ok { p.text_primary } else { p.text_muted }),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
    };

    let summary_box = container(
        column![
            text(so::SUMMARY_TITLE)
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_META)
                .color(p.text_primary),
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
            summary_row(so::SUMMARY_THEME, theme_val, true),
            summary_row(so::SUMMARY_WV2, wv2_val, props.wv2_version.is_some()),
            summary_row(so::SUMMARY_GAMES, games_val, ready_games > 0 || active_dl > 0),
            summary_row(so::SUMMARY_BOT, bot_val, bot_ok),
        ]
        .spacing(9),
    )
    .width(Fill)
    .max_width(350)
    .padding([14, 16])
    .style(theme::card_style(p));

    column![diagram, dpapi_pill, summary_box]
        .spacing(16)
        .width(Fill)
        .align_x(Alignment::Center)
        .into()
}

// ============================================================================
// Right Column: Spring Stepper & 4 Setup Steps
// ============================================================================

fn view_stepper<'a>(
    p: Palette,
    current: OnboardingStep,
    progress_spring: f32,
) -> Element<'a, OnboardingMsg> {
    let cur_idx = current.setup_index().unwrap_or(0);
    let mut items = row![].spacing(6).align_y(Alignment::Center).width(Fill);

    for (i, step) in OnboardingStep::SETUP_STEPS.iter().enumerate() {
        let is_current = i == cur_idx;
        let is_done = i < cur_idx;

        let badge: Element<'a, OnboardingMsg> = if is_done {
            container(Icon::Check.view(11.5, p.success))
                .width(Length::Fixed(20.0))
                .height(Length::Fixed(20.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(theme::pill_badge_style(p.success_soft, p.success, p.success))
                .into()
        } else {
            let (bg, border, fg) = if is_current {
                (p.accent, p.accent, p.on_accent())
            } else {
                (p.bg_elevated, p.border, p.text_muted)
            };
            container(
                text((i + 1).to_string())
                    .font(theme::FONT_BOLD)
                    .size(11.5)
                    .color(fg),
            )
            .width(Length::Fixed(20.0))
            .height(Length::Fixed(20.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(theme::pill_badge_style(bg, border, fg))
            .into()
        };

        let label_color = if is_current {
            p.text_primary
        } else if is_done {
            p.text_secondary
        } else {
            p.text_muted
        };

        let pill = button(
            row![
                badge,
                text(step.label())
                    .font(if is_current {
                        theme::FONT_SEMIBOLD
                    } else {
                        theme::FONT_MEDIUM
                    })
                    .size(theme::TEXT_META)
                    .color(label_color),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(FillPortion(1))
        .padding([6, 8])
        .on_press(OnboardingMsg::GoStep(*step))
        .style(theme::ghost_btn(p, is_current));

        items = items.push(pill);
    }

    let frac = ((progress_spring + 1.0) / 4.0).clamp(0.05, 1.0);
    let track = canvas_widget(StepperProgressBar {
        fraction: frac,
        track_color: p.border,
        fill_color: p.accent,
    })
    .width(Fill)
    .height(Length::Fixed(4.0));

    column![items, track].spacing(8).width(Fill).into()
}

fn view_step_appearance<'a>(
    props: &OnboardingViewProps<'a>,
    p_head: Palette,
    p_body: Palette,
) -> Element<'a, OnboardingMsg> {
    let ui_scales: Vec<String> = UI_SCALES.iter().map(|s| (*s).to_string()).collect();

    let header = column![
        text(so::THEME_SECTION_TITLE)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_PAGE_TITLE - 2.0)
            .color(p_head.text_primary),
        text(so::THEME_SECTION_DESC)
            .size(theme::TEXT_BODY)
            .color(p_head.text_secondary),
    ]
    .spacing(5);

    let dark_selected = props.app_theme == AppTheme::Dark;
    let light_selected = props.app_theme == AppTheme::Light;

    let theme_cards = row![
        theme_choice_btn(
            p_body,
            AppTheme::Dark,
            dark_selected,
            Icon::Moon,
            p_body.accent,
            so::THEME_DARK_TITLE,
            so::THEME_DARK_DESC,
        ),
        theme_choice_btn(
            p_body,
            AppTheme::Light,
            light_selected,
            Icon::Sun,
            p_body.warning,
            so::THEME_LIGHT_TITLE,
            so::THEME_LIGHT_DESC,
        ),
    ]
    .spacing(12)
    .width(Fill);

    let scale_row = row![
        column![
            text(so::SCALE_SECTION_TITLE)
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_BODY)
                .color(p_body.text_primary),
            text(so::SCALE_SECTION_DESC)
                .size(theme::TEXT_META)
                .color(p_body.text_secondary),
        ]
        .spacing(3)
        .width(Fill),
        pick_list(
            ui_scales,
            Some(format_ui_scale_label(props.ui_scale_setting)),
            OnboardingMsg::UiScaleChanged,
        )
        .width(Length::Fixed(205.0))
        .text_size(theme::TEXT_CONTROL)
        .style(theme::pick_list_style(p_body)),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    column![
        header,
        theme_cards,
        container(space::vertical().height(1))
            .width(Fill)
            .style(theme::divider_style(p_body)),
        scale_row,
    ]
    .spacing(18)
    .into()
}

fn theme_choice_btn<'a>(
    p: Palette,
    target: AppTheme,
    selected: bool,
    icon: Icon,
    icon_color: Color,
    title: &'static str,
    desc: &'static str,
) -> Element<'a, OnboardingMsg> {
    let top = row![
        icon.view(18.0, icon_color),
        text(title)
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_BODY)
            .color(p.text_primary),
        space::horizontal(),
        if selected {
            Element::from(Icon::Check.view(16.0, p.accent))
        } else {
            Element::from(space::horizontal().width(Length::Fixed(16.0)))
        },
    ]
    .spacing(9)
    .align_y(Alignment::Center);

    button(
        column![
            top,
            text(desc).size(theme::TEXT_META).color(p.text_secondary),
        ]
        .spacing(6),
    )
    .width(FillPortion(1))
    .padding([14, 16])
    .on_press(OnboardingMsg::SelectTheme(target))
    .style(move |_, status| {
        let bg = if selected {
            p.accent_soft
        } else {
            match status {
                button::Status::Hovered => p.bg_hover,
                button::Status::Pressed => p.bg_active,
                _ => p.bg_elevated,
            }
        };
        let border_c = if selected {
            p.accent
        } else if matches!(status, button::Status::Hovered) {
            p.border_strong
        } else {
            p.border
        };
        button::Style {
            background: Some(bg.into()),
            text_color: p.text_primary,
            border: iced::Border {
                color: border_c,
                width: if selected { 1.5 } else { 1.0 },
                radius: 10.0.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

fn view_step_environment<'a>(
    props: &OnboardingViewProps<'a>,
    p_head: Palette,
    p: Palette,
) -> Element<'a, OnboardingMsg> {
    let heading = column![
        text(so::WV2_TITLE)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_PAGE_TITLE - 2.0)
            .color(p_head.text_primary),
        text(so::WV2_SUBTITLE)
            .size(theme::TEXT_BODY)
            .color(p_head.text_secondary),
    ]
    .spacing(6);

    let status_block: Element<'a, OnboardingMsg> = if let Some(ver) = props.wv2_version {
        let ready_desc = strings::fmt(so::WV2_READY_DESC, &[("version", ver)]);
        container(
            row![
                container(Icon::Check.view(18.0, p.success))
                    .width(Length::Fixed(36.0))
                    .height(Length::Fixed(36.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(theme::pill_badge_style(p.success_soft, p.success, p.success)),
                column![
                    text(so::WV2_READY_TITLE)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_BODY)
                        .color(p.text_primary),
                    text(ready_desc)
                        .size(theme::TEXT_META)
                        .color(p.text_secondary),
                ]
                .spacing(4)
                .width(Fill),
                button(
                    row![
                        Icon::Refresh.view(14.0, p.text_secondary),
                        text(so::WV2_BTN_RECHECK)
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_META),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([7, 12])
                .on_press(OnboardingMsg::RecheckWebView2)
                .style(theme::subtle_btn(p)),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([16, 18])
        .style(theme::pill_badge_style(p.success_soft, p.success, p.text_primary))
        .into()
    } else {
        let dl_icon: Element<'a, OnboardingMsg> = if props.wv2_downloading {
            spinner(15.0, p.on_accent(), props.spinner_angle, props.reduced, props.pulse_alpha)
        } else {
            Icon::Download.view(15.0, p.on_accent()).into()
        };
        let dl_label = if props.wv2_downloading {
            so::WV2_BTN_DOWNLOADING
        } else {
            so::WV2_BTN_DOWNLOAD
        };

        let actions = row![
            button(
                row![
                    dl_icon,
                    text(dl_label)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .padding([9, 16])
            .on_press_maybe((!props.wv2_downloading).then_some(OnboardingMsg::DownloadWebView2))
            .style(theme::primary_btn(p)),
            button(
                row![
                    Icon::Refresh.view(15.0, p.text_primary),
                    text(so::WV2_BTN_RECHECK)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([9, 14])
            .on_press(OnboardingMsg::RecheckWebView2)
            .style(theme::subtle_btn(p)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let manual_link = button(
            row![
                Icon::ExternalLink.view(14.0, p.text_secondary),
                text(so::WV2_BTN_OPEN_PAGE)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .on_press(OnboardingMsg::OpenWebView2Page)
        .style(theme::ghost_btn(p, false));

        container(
            column![
                row![
                    container(Icon::Alert.view(18.0, p.warning))
                        .width(Length::Fixed(36.0))
                        .height(Length::Fixed(36.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
                    column![
                        text(so::WV2_MISSING_TITLE)
                            .font(theme::FONT_SEMIBOLD)
                            .size(theme::TEXT_BODY)
                            .color(p.text_primary),
                        text(so::WV2_MISSING_DESC)
                            .size(theme::TEXT_META)
                            .color(p.text_secondary),
                    ]
                    .spacing(4)
                    .width(Fill),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                actions,
                manual_link,
            ]
            .spacing(12),
        )
        .width(Fill)
        .padding([16, 18])
        .style(theme::pill_badge_style(p.warning_soft, p.warning, p.text_primary))
        .into()
    };

    let mut content = column![heading, status_block].spacing(18);

    if let Some((ok, msg)) = props.wv2_notice {
        let (bg, border, fg, icon) = if *ok {
            (p.accent_soft, p.accent, p.accent, Icon::Check)
        } else {
            (p.danger_soft, p.danger, p.danger, Icon::Alert)
        };
        content = content.push(
            container(
                row![
                    icon.view(15.0, fg),
                    text(msg.as_str()).size(theme::TEXT_META).color(fg),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([10, 14])
            .style(theme::pill_badge_style(bg, border, fg)),
        );
    }

    content.into()
}

fn view_step_game_data<'a>(
    props: &OnboardingViewProps<'a>,
    p_head: Palette,
    p: Palette,
) -> Element<'a, OnboardingMsg> {
    let heading = column![
        text(so::DATA_TITLE)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_PAGE_TITLE - 2.0)
            .color(p_head.text_primary),
        text(so::DATA_SUBTITLE)
            .size(theme::TEXT_BODY)
            .color(p_head.text_secondary),
    ]
    .spacing(6);

    let mut list = column![].spacing(10);
    for (idx, g) in props.games.iter().enumerate() {
        let hov = props.game_hover.get(idx).copied().unwrap_or(0.0);
        list = list.push(view_game_card_enhanced(p, idx, g, hov, props.reduced));
    }

    let mut col = column![heading, list].spacing(16);

    let active_downloads = props
        .games
        .iter()
        .filter(|g| g.downloading && !g.dl_closing)
        .count();
    let ready_count = props.games.iter().filter(|g| g.installed).count();
    if active_downloads > 0 {
        let cnt = active_downloads.to_string();
        col = col.push(
            container(
                row![
                    Icon::Download.view(15.0, p.accent),
                    text(strings::fmt(so::DATA_BG_NOTE, &[("count", &cnt)]))
                        .size(theme::TEXT_META)
                        .color(p.accent),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([10, 14])
            .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
        );
    } else if ready_count > 0 {
        col = col.push(
            container(
                row![
                    Icon::Check.view(15.0, p.success),
                    text(so::DATA_ALL_READY_NOTE)
                        .size(theme::TEXT_META)
                        .color(p.success),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([10, 14])
            .style(theme::pill_badge_style(p.success_soft, p.success, p.success)),
        );
    }

    col.into()
}

fn view_game_card_enhanced<'a>(
    p: Palette,
    idx: usize,
    g: &'a GameCardState,
    hover_t: f32,
    reduced: bool,
) -> Element<'a, OnboardingMsg> {
    let accent = p.game_color(g.game_id);
    let hov = if reduced { 0.0 } else { hover_t.clamp(0.0, 1.2) };

    let poster_raw = image(g.poster.clone())
        .width(Length::Fixed(52.0))
        .height(Length::Fixed(52.0))
        .border_radius(10.0)
        .opacity(p.bg_surface.a)
        .content_fit(ContentFit::Cover);
    let poster_inner: Element<'a, OnboardingMsg> = if hov > 0.002 {
        MotionBox::new(poster_raw)
            .scale(1.0 + 0.05 * hov)
            .clip(true)
            .into()
    } else {
        poster_raw.into()
    };
    let poster = container(poster_inner)
        .padding(2)
        .style(theme::poster_frame_style(p, accent));

    let status_text: Option<String> = if g.downloading {
        Some(g.progress_msg.clone())
    } else if g.installed {
        None
    } else if let Some(ref ver) = g.detected_version {
        Some(strings::fmt(so::DATA_STATUS_NOT_INSTALLED, &[("version", ver)]))
    } else {
        Some(so::DATA_STATUS_NOT_INSTALLED_UNKNOWN.to_string())
    };

    let mut info = column![
        text(g.display_name)
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_BODY)
            .color(p.text_primary),
    ]
    .spacing(3)
    .width(Fill);

    if let Some(status_str) = status_text {
        info = info.push(
            text(status_str)
                .size(theme::TEXT_META)
                .color(if g.downloading {
                    accent
                } else {
                    p.text_secondary
                }),
        );
    }

    if g.downloading {
        let pct = g.progress_spring.value.clamp(0.0, 100.0);
        info = info.push(
            row![
                progress_bar(0.0..=100.0, pct).girth(5.0),
                text(format!("{}%", g.progress_pct.clamp(0, 100)))
                    .font(theme::FONT_CODE)
                    .size(12)
                    .color(p.text_secondary),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
    }

    let action: Element<'a, OnboardingMsg> = if g.downloading {
        button(
            text(so::DATA_BTN_CANCEL)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META),
        )
        .padding([7, 13])
        .on_press(OnboardingMsg::CancelDownloadGame(g.game_id.to_string()))
        .style(theme::danger_btn(p))
        .into()
    } else if g.installed {
        container(
            row![
                Icon::Check.view(14.0, p.success),
                text(strings::fmt(
                    so::DATA_STATUS_READY,
                    &[("version", &g.installed_version)],
                ))
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.success),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .style(theme::pill_badge_style(p.success_soft, p.success, p.success))
        .into()
    } else {
        button(
            row![
                Icon::Download.view(15.0, p.text_primary),
                text(so::DATA_BTN_DOWNLOAD)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([8, 14])
        .on_press(OnboardingMsg::StartDownloadGame(g.game_id.to_string()))
        .style(theme::subtle_btn(p))
        .into()
    };

    let inner_row = row![poster, info, action]
        .spacing(14)
        .align_y(Alignment::Center);
    let lifted_inner: Element<'a, OnboardingMsg> = if hov > 0.002 {
        MotionBox::new(inner_row).offset(0.0, -2.0 * hov).into()
    } else {
        inner_row.into()
    };

    let border_col = if g.installed || g.downloading || hov > 0.05 {
        Color {
            a: (0.40 + 0.45 * hov).min(0.9) * accent.a,
            ..accent
        }
    } else {
        p.border
    };
    let bg_col = if hov > 0.05 {
        theme::lerp_color(p.bg_elevated, p.bg_hover, hov.min(1.0))
    } else {
        p.bg_elevated
    };

    let card = container(lifted_inner)
        .width(Fill)
        .padding([12, 14])
        .style(move |_| container::Style {
            background: Some(bg_col.into()),
            text_color: Some(p.text_primary),
            border: iced::Border {
                color: border_col,
                width: if g.installed || g.downloading || hov > 0.05 {
                    1.25
                } else {
                    1.0
                },
                radius: 11.0.into(),
            },
            ..Default::default()
        });

    mouse_area(card)
        .on_enter(OnboardingMsg::HoverGame(idx, true))
        .on_exit(OnboardingMsg::HoverGame(idx, false))
        .into()
}

fn view_step_bot<'a>(
    props: &OnboardingViewProps<'a>,
    p_head: Palette,
    p: Palette,
) -> Element<'a, OnboardingMsg> {
    let heading = column![
        text(so::BOT_TITLE)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_PAGE_TITLE - 2.0)
            .color(p_head.text_primary),
        text(so::BOT_SUBTITLE)
            .size(theme::TEXT_BODY)
            .color(p_head.text_secondary),
    ]
    .spacing(6);

    let mut col = column![heading].spacing(16);

    if !props.bot_dirty && !props.existing_bot_user.trim().is_empty() {
        col = col.push(
            container(
                row![
                    Icon::Check.view(15.0, p.success),
                    text(strings::fmt(
                        so::BOT_EXISTING_SAVED,
                        &[("user", props.existing_bot_user.trim())],
                    ))
                    .size(theme::TEXT_META)
                    .color(p.success),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([10, 14])
            .style(theme::pill_badge_style(p.success_soft, p.success, p.success)),
        );
    }

    let form = column![
        column![
            text(ss::BOT_USER_LABEL)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_CONTROL)
                .color(p.text_primary),
            text_input(ss::BOT_USER_PLACEHOLDER, props.bot_user)
                .on_input(OnboardingMsg::BotUserChanged)
                .padding([10, 12])
                .size(theme::TEXT_BODY)
                .style(theme::input_style(p)),
        ]
        .spacing(6),
        column![
            text(ss::BOT_PASS_LABEL)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_CONTROL)
                .color(p.text_primary),
            text_input(ss::BOT_PASS_PLACEHOLDER, props.bot_password)
                .secure(true)
                .on_input(OnboardingMsg::BotPasswordChanged)
                .padding([10, 12])
                .size(theme::TEXT_BODY)
                .style(theme::input_style(p)),
        ]
        .spacing(6),
    ]
    .spacing(12);

    let verify_icon: Element<'a, OnboardingMsg> = if props.bot_verifying {
        spinner(15.0, p.accent, props.spinner_angle, props.reduced, props.pulse_alpha)
    } else {
        Icon::Key.view(15.0, p.text_primary).into()
    };

    let can_verify = !props.bot_verifying
        && !props.bot_user.trim().is_empty()
        && !props.bot_password.trim().is_empty();

    let verify_row = row![
        button(
            row![
                verify_icon,
                text(if props.bot_verifying {
                    ss::BTN_VERIFYING_BOT
                } else {
                    ss::BTN_VERIFY_BOT
                })
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 16])
        .on_press_maybe(can_verify.then_some(OnboardingMsg::VerifyBot))
        .style(theme::subtle_btn(p)),
        button(
            row![
                Icon::Book.view(15.0, p.accent),
                text(ss::BTN_BOT_GUIDE)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL)
                    .color(p.accent),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 13])
        .on_press(OnboardingMsg::OpenBotGuide)
        .style(theme::ghost_btn(p, false)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    col = col.push(form).push(verify_row);

    let has_typed_bot = !props.bot_user.trim().is_empty() || !props.bot_password.trim().is_empty();
    if props.bot_verified {
        let ok_box = container(
            row![
                Icon::Check.view(15.0, p.success),
                text(so::BOT_VERIFIED_OK)
                    .size(theme::TEXT_META)
                    .color(p.success),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([10, 14])
        .style(theme::pill_badge_style(p.success_soft, p.success, p.success));
        col = col.push(ok_box);
    } else if let Some((ok, msg)) = props.bot_status {
        let (bg, border, fg, icon) = if *ok {
            (p.success_soft, p.success, p.success, Icon::Check)
        } else {
            (p.danger_soft, p.danger, p.danger, Icon::Alert)
        };
        col = col.push(
            container(
                row![
                    icon.view(15.0, fg),
                    text(msg.as_str()).size(theme::TEXT_META).color(fg),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([10, 14])
            .style(theme::pill_badge_style(bg, border, fg)),
        );
    } else if props.bot_dirty && has_typed_bot {
        col = col.push(
            container(
                row![
                    Icon::Alert.view(15.0, p.warning),
                    text(so::BOT_UNVERIFIED_WARN)
                        .size(theme::TEXT_META)
                        .color(p.warning),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([10, 14])
            .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
        );
    }

    col.into()
}

// ============================================================================
// Procedural Canvas Primitives (0% idle CPU — redraws only on state/spring change)
// ============================================================================

struct OnboardingAuraCanvas {
    accent: Color,
    secondary: Color,
    is_light: bool,
    alpha: f32,
    centered: bool,
}

impl canvas::Program<OnboardingMsg> for OnboardingAuraCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let cx = if self.centered { w * 0.5 } else { w * 0.5 };
        let cy = if self.centered { h * 0.44 } else { h * 0.42 };
        let base_r = w.min(h) * if self.centered { 0.36 } else { 0.46 };

        let glow_mul = if self.is_light { 0.06 } else { 0.085 } * self.alpha;
        let ring_mul = if self.is_light { 0.14 } else { 0.16 } * self.alpha;

        // Soft layered atmospheric halo (primary & secondary)
        for (radius_mul, a_mul, col, ox, oy) in [
            (1.25, 0.35, self.accent, -w * 0.08, -h * 0.06),
            (0.95, 0.55, self.accent, -w * 0.04, -h * 0.03),
            (1.10, 0.35, self.secondary, w * 0.12, h * 0.10),
            (0.65, 0.70, self.accent, 0.0, 0.0),
        ] {
            let c = Point::new(cx + ox, cy + oy);
            let circle = Path::circle(c, base_r * radius_mul);
            frame.fill(
                &circle,
                Color {
                    a: glow_mul * a_mul,
                    ..col
                },
            );
        }

        // Crisp concentric orbital rings
        for (radius_mul, stroke_a) in [(0.62, 1.0), (0.98, 0.65), (1.36, 0.35)] {
            let ring = Path::circle(Point::new(cx, cy), base_r * radius_mul);
            frame.stroke(
                &ring,
                Stroke::default()
                    .with_width(1.0)
                    .with_color(Color {
                        a: ring_mul * stroke_a,
                        ..self.accent
                    }),
            );
        }

        // Subtle orbital nodes
        let nodes = [
            (0.62_f32, -0.55_f32, 3.0_f32, self.accent),
            (0.98, 2.35, 3.5, self.secondary),
            (1.36, 0.65, 2.5, self.accent),
        ];
        for (rmul, angle, nr, col) in nodes {
            let r = base_r * rmul;
            let pt = Point::new(cx + r * angle.cos(), cy + r * angle.sin());
            frame.fill(
                &Path::circle(pt, nr),
                Color {
                    a: (ring_mul * 3.0).min(0.85),
                    ..col
                },
            );
        }

        vec![frame.into_geometry()]
    }
}

struct StepperProgressBar {
    fraction: f32,
    track_color: Color,
    fill_color: Color,
}

impl canvas::Program<OnboardingMsg> for StepperProgressBar {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let h = bounds.height.max(2.0);
        let r = h * 0.5;

        let track = Path::rounded_rectangle(Point::ORIGIN, Size::new(bounds.width, h), r.into());
        frame.fill(
            &track,
            Color {
                a: 0.45 * self.track_color.a,
                ..self.track_color
            },
        );

        let fill_w = (bounds.width * self.fraction.clamp(0.0, 1.0)).max(h);
        let fill = Path::rounded_rectangle(Point::ORIGIN, Size::new(fill_w, h), r.into());
        frame.fill(&fill, self.fill_color);

        vec![frame.into_geometry()]
    }
}
