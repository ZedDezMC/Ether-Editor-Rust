use iced::widget::{
    button, column, container, image, pick_list, row, scrollable, space, text, text_input, toggler,
};
use iced::{Alignment, ContentFit, Element, Fill, Length};

use ether_core::credits;
use ether_core::settings::{AppSettingsConfig, MotionPreference};
use ether_core::strings::{self, app as sa, common as sc, settings as ss};
use ether_core::theme::AppTheme;
use ether_core::updater::ReleaseCheckResult;

use crate::anim::ModalAnim;
use crate::icons::Icon;
use crate::motion_box::{MotionBox, sliding_pill_bar, spinner};
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    System,
    FandomBot,
    Credits,
}

#[derive(Debug, Clone)]
pub enum SettingsMsg {
    SwitchTab(SettingsTab),
    FontFamilyChanged(String),
    FontSizeChanged(String),
    LineHeightChanged(String),
    UpdateIntervalChanged(String),
    AutoScanToggled(bool),
    AutoSaveIntervalChanged(String),
    AutoSaveOnTypeToggled(bool),
    DiscordRpcToggled(bool),
    ToggleTheme,
    UiScaleChanged(String),
    MotionPreferenceChanged(String),
    BotUserChanged(String),
    BotPasswordChanged(String),
    VerifyBotPassword,
    CheckAppUpdate,
    ApplyAppUpdate,
    OpenReleasesPage,
    OpenExternalUrl(&'static str),
    OpenOnboarding,
    OpenBotGuide,
    SaveAndClose,
    Close,
}

const FONT_FAMILIES: &[&str] = &[
    "Google Sans Code",
    "Google Sans Flex",
    "JetBrains Mono",
    "Cascadia Code",
    "Fira Code",
    "Consolas",
    "Inter",
    "Segoe UI",
    "Bahnschrift",
];

const FONT_SIZES: &[&str] = &[
    "12",
    "13",
    ss::OPT_FONT_SIZE_DEFAULT,
    "15",
    "16",
    "18",
    "20",
    "22",
];

const LINE_HEIGHTS: &[&str] = &[
    "1.2",
    "1.3",
    "1.4",
    "1.5",
    ss::OPT_LINE_HEIGHT_DEFAULT,
    "1.8",
];

const UPDATE_INTERVALS: &[&str] = &[
    ss::OPT_UPDATE_20M,
    ss::OPT_UPDATE_30M_DEFAULT,
    ss::OPT_UPDATE_60M,
    ss::OPT_UPDATE_90M,
    ss::OPT_UPDATE_120M,
];

const AUTO_SAVE_INTERVALS: &[&str] = &[
    ss::OPT_AUTOSAVE_5M_DEFAULT,
    ss::OPT_AUTOSAVE_10M,
    ss::OPT_AUTOSAVE_15M,
    ss::OPT_AUTOSAVE_25M,
    ss::OPT_AUTOSAVE_40M,
    ss::OPT_AUTOSAVE_OFF,
];

pub(crate) const UI_SCALES: &[&str] = &[
    ss::OPT_UI_SCALE_AUTO,
    "90%",
    "95%",
    ss::OPT_UI_SCALE_DEFAULT,
    "105%",
    "110%",
    "115%",
    "120%",
    "125%",
    "135%",
    "150%",
];

pub fn format_ui_scale_label(scale: f32) -> String {
    if !scale.is_finite() || scale <= 0.0 {
        return ss::OPT_UI_SCALE_AUTO.to_string();
    }
    let pct = (scale * 100.0).round() as i32;
    if pct == 100 {
        ss::OPT_UI_SCALE_DEFAULT.to_string()
    } else {
        format!("{pct}%")
    }
}

pub fn parse_ui_scale_label(label: &str) -> f32 {
    if label == ss::OPT_UI_SCALE_AUTO || label.eq_ignore_ascii_case("auto") {
        return 0.0;
    }
    let digits: String = label.chars().take_while(|c| c.is_ascii_digit()).collect();
    let pct = digits.parse::<f32>().unwrap_or(100.0);
    (pct / 100.0).clamp(0.75, 1.6)
}

const MOTION_PREFERENCES: &[&str] = &[
    ss::OPT_MOTION_SYSTEM,
    ss::OPT_MOTION_FULL,
    ss::OPT_MOTION_REDUCED,
];

pub fn format_motion_label(pref: MotionPreference) -> String {
    match pref {
        MotionPreference::System => ss::OPT_MOTION_SYSTEM.to_string(),
        MotionPreference::Full => ss::OPT_MOTION_FULL.to_string(),
        MotionPreference::Reduced => ss::OPT_MOTION_REDUCED.to_string(),
    }
}

pub fn parse_motion_label(label: &str) -> MotionPreference {
    if label == ss::OPT_MOTION_FULL {
        MotionPreference::Full
    } else if label == ss::OPT_MOTION_REDUCED {
        MotionPreference::Reduced
    } else {
        MotionPreference::System
    }
}

#[allow(clippy::too_many_arguments)]
pub fn view_settings_modal<'a>(
    p: Palette,
    app_logo: image::Handle,
    modal_anim: ModalAnim,
    reduced: bool,
    tab_pill_pos: f32,
    credits_stagger: [f32; 4],
    spinner_angle: f32,
    pulse_alpha: f32,
    app_theme: AppTheme,
    tab: SettingsTab,
    cfg: &'a AppSettingsConfig,
    bot_verifying: bool,
    bot_status: Option<&'a (bool, String)>,
    checking_app_update: bool,
    applying_app_update: bool,
    update_result: Option<&'a Result<ReleaseCheckResult, String>>,
) -> Element<'a, SettingsMsg> {
    let alpha = modal_anim.alpha();
    let p_fade = p.with_alpha(alpha);
    let header = row![
        Icon::Settings.view(19.0, p_fade.accent),
        text(ss::MODAL_TITLE)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_MODAL_TITLE)
            .color(p_fade.text_primary),
        space::horizontal(),
        button(Icon::Close.view(17.0, p_fade.text_secondary))
            .on_press(SettingsMsg::Close)
            .padding(7)
            .style(theme::ghost_btn(p_fade, false)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let tabs_row = row![
        button(
            row![
                Icon::Settings.view(
                    15.0,
                    if tab == SettingsTab::System { p_fade.accent } else { p_fade.text_secondary }
                ),
                text(ss::TAB_SYSTEM)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(iced::FillPortion(1))
        .padding([8, 14])
        .on_press(SettingsMsg::SwitchTab(SettingsTab::System))
        .style(theme::pill_tab_btn(p_fade, tab == SettingsTab::System)),
        button(
            row![
                Icon::Key.view(
                    15.0,
                    if tab == SettingsTab::FandomBot { p_fade.accent } else { p_fade.text_secondary }
                ),
                text(ss::TAB_BOT)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(iced::FillPortion(1))
        .padding([8, 14])
        .on_press(SettingsMsg::SwitchTab(SettingsTab::FandomBot))
        .style(theme::pill_tab_btn(p_fade, tab == SettingsTab::FandomBot)),
        button(
            row![
                Icon::Sparkles.view(
                    15.0,
                    if tab == SettingsTab::Credits { p_fade.accent } else { p_fade.text_secondary }
                ),
                text(ss::TAB_CREDITS)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(iced::FillPortion(1))
        .padding([8, 14])
        .on_press(SettingsMsg::SwitchTab(SettingsTab::Credits))
        .style(theme::pill_tab_btn(p_fade, tab == SettingsTab::Credits)),
    ]
    .width(Length::Fixed(490.0))
    .align_y(Alignment::Center);

    let tabs = container(sliding_pill_bar(p_fade, 3, tab_pill_pos, 7.0, tabs_row))
        .width(Length::Fixed(490.0))
        .height(Length::Fixed(38.0));

    let body: Element<'a, SettingsMsg> = match tab {
        SettingsTab::System => view_system_tab(
            p_fade,
            app_theme,
            cfg,
            checking_app_update,
            applying_app_update,
            update_result,
            spinner_angle,
            reduced,
            pulse_alpha,
        ),
        SettingsTab::FandomBot => view_bot_tab(
            p_fade,
            cfg,
            bot_verifying,
            bot_status,
            spinner_angle,
            reduced,
            pulse_alpha,
        ),
        SettingsTab::Credits => view_credits_tab(p_fade, app_logo, credits_stagger, reduced),
    };

    let footer = row![
        text(ss::FOOTER_DPAPI_NOTE)
            .size(theme::TEXT_META)
            .color(p_fade.text_secondary),
        space::horizontal(),
        button(text(sc::CANCEL).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
            .padding([8, 16])
            .on_press(SettingsMsg::Close)
            .style(theme::subtle_btn(p_fade)),
        button(text(ss::BTN_SAVE_CHANGES).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL))
            .padding([8, 18])
            .on_press(SettingsMsg::SaveAndClose)
            .style(theme::primary_btn(p_fade)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let dialog = container(
        column![
            container(header).padding([12, 18]),
            container(tabs).padding([0, 18]),
            space::vertical().height(8),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p_fade)),
            scrollable(container(body).padding([12, 18]))
                .height(Length::Fixed(540.0))
                .direction(theme::thin_v_scroll())
                .style(theme::thin_scrollable(p_fade)),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p_fade)),
            container(footer).padding([10, 18]),
        ],
    )
    .width(Length::Fixed(740.0))
    .style(theme::modal_style(p_fade));

    let animated_dialog: Element<'a, SettingsMsg> = MotionBox::new(dialog)
        .scale(modal_anim.scale(reduced))
        .offset(0.0, modal_anim.offset_y(12.0, reduced))
        .into();

    container(
        column![
            space::vertical().height(Fill),
            animated_dialog,
            space::vertical().height(Fill),
        ]
        .width(Fill)
        .align_x(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .style(theme::backdrop_style(p_fade))
    .into()
}

#[allow(clippy::too_many_arguments)]
fn view_system_tab<'a>(
    p: Palette,
    app_theme: AppTheme,
    cfg: &'a AppSettingsConfig,
    checking_app_update: bool,
    applying_app_update: bool,
    update_result: Option<&'a Result<ReleaseCheckResult, String>>,
    spinner_angle: f32,
    reduced: bool,
    pulse_alpha: f32,
) -> Element<'a, SettingsMsg> {
    let fonts: Vec<String> = FONT_FAMILIES.iter().map(|s| (*s).to_string()).collect();
    let sizes: Vec<String> = FONT_SIZES.iter().map(|s| (*s).to_string()).collect();
    let heights: Vec<String> = LINE_HEIGHTS.iter().map(|s| (*s).to_string()).collect();
    let rc_intervals: Vec<String> = UPDATE_INTERVALS.iter().map(|s| (*s).to_string()).collect();
    let save_intervals: Vec<String> = AUTO_SAVE_INTERVALS.iter().map(|s| (*s).to_string()).collect();
    let ui_scales: Vec<String> = UI_SCALES.iter().map(|s| (*s).to_string()).collect();
    let motion_opts: Vec<String> = MOTION_PREFERENCES.iter().map(|s| (*s).to_string()).collect();

    let sel_font = fonts
        .iter()
        .find(|f| f.eq_ignore_ascii_case(cfg.clean_font_family()))
        .cloned()
        .or_else(|| Some(cfg.clean_font_family().to_string()));

    let theme_label = match app_theme {
        AppTheme::Dark => ss::THEME_DARK,
        AppTheme::Light => ss::THEME_LIGHT,
    };

    column![
        setting_row(
            p,
            ss::ROW_APPEARANCE_TITLE,
            ss::ROW_APPEARANCE_DESC,
            row![
                button(
                    row![
                        match app_theme {
                            AppTheme::Dark => Icon::Moon.view(15.0, p.accent),
                            AppTheme::Light => Icon::Sun.view(15.0, p.warning),
                        },
                        text(theme_label).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([7, 13])
                .on_press(SettingsMsg::ToggleTheme)
                .style(theme::subtle_btn(p)),
                pick_list(
                    ui_scales,
                    Some(format_ui_scale_label(cfg.effective_ui_scale())),
                    SettingsMsg::UiScaleChanged
                )
                .width(Length::Fixed(155.0))
                .text_size(theme::TEXT_CONTROL)
                .style(theme::pick_list_style(p)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        ),
        setting_row(
            p,
            ss::ROW_MOTION_TITLE,
            ss::ROW_MOTION_DESC,
            pick_list(
                motion_opts,
                Some(format_motion_label(cfg.motion_preference)),
                SettingsMsg::MotionPreferenceChanged
            )
            .width(Length::Fixed(210.0))
            .text_size(theme::TEXT_CONTROL)
            .style(theme::pick_list_style(p))
            .into(),
        ),
        setting_row(
            p,
            ss::ROW_FONT_TITLE,
            ss::ROW_FONT_DESC,
            pick_list(fonts, sel_font, SettingsMsg::FontFamilyChanged)
                .width(Length::Fixed(210.0))
                .text_size(theme::TEXT_CONTROL)
                .style(theme::pick_list_style(p))
                .into(),
        ),
        setting_row(
            p,
            ss::ROW_FONT_SIZE_TITLE,
            ss::ROW_FONT_SIZE_DESC,
            row![
                pick_list(sizes, Some(cfg.font_size.clone()), SettingsMsg::FontSizeChanged)
                    .width(Length::Fixed(145.0))
                    .text_size(theme::TEXT_CONTROL)
                    .style(theme::pick_list_style(p)),
                pick_list(heights, Some(cfg.line_height.clone()), SettingsMsg::LineHeightChanged)
                    .width(Length::Fixed(145.0))
                    .text_size(theme::TEXT_CONTROL)
                    .style(theme::pick_list_style(p)),
            ]
            .spacing(8)
            .into(),
        ),
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        setting_row(
            p,
            ss::ROW_AUTOSAVE_TITLE,
            ss::ROW_AUTOSAVE_DESC,
            row![
                pick_list(
                    save_intervals,
                    Some(cfg.auto_save_interval.clone()),
                    SettingsMsg::AutoSaveIntervalChanged
                )
                .width(Length::Fixed(170.0))
                .text_size(theme::TEXT_CONTROL)
                .style(theme::pick_list_style(p)),
                toggler(cfg.auto_save_on_type)
                    .label(ss::TOGGLE_SAVE_ON_TYPE)
                    .on_toggle(SettingsMsg::AutoSaveOnTypeToggled)
                    .size(20)
                    .text_size(theme::TEXT_CONTROL)
                    .style(theme::toggler_style(p)),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into(),
        ),
        setting_row(
            p,
            ss::ROW_RECENT_TITLE,
            ss::ROW_RECENT_DESC,
            row![
                toggler(cfg.auto_scan_recent)
                    .on_toggle(SettingsMsg::AutoScanToggled)
                    .size(20)
                    .style(theme::toggler_style(p)),
                pick_list(
                    rc_intervals,
                    Some(cfg.update_interval.clone()),
                    SettingsMsg::UpdateIntervalChanged
                )
                .width(Length::Fixed(185.0))
                .text_size(theme::TEXT_CONTROL)
                .style(theme::pick_list_style(p)),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into(),
        ),
        setting_row(
            p,
            ss::ROW_DISCORD_TITLE,
            ss::ROW_DISCORD_DESC,
            toggler(cfg.enable_discord_rpc)
                .on_toggle(SettingsMsg::DiscordRpcToggled)
                .size(20)
                .style(theme::toggler_style(p))
                .into(),
        ),
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        view_updater_section(
            p,
            checking_app_update,
            applying_app_update,
            update_result,
            spinner_angle,
            reduced,
            pulse_alpha,
        ),
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        setting_row(
            p,
            ss::ROW_ONBOARDING_TITLE,
            ss::ROW_ONBOARDING_DESC,
            button(
                row![
                    Icon::Sparkles.view(15.0, p.accent),
                    text(ss::BTN_OPEN_ONBOARDING)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 13])
            .on_press(SettingsMsg::OpenOnboarding)
            .style(theme::subtle_btn(p))
            .into(),
        ),
    ]
    .spacing(16)
    .into()
}

fn view_updater_section<'a>(
    p: Palette,
    checking: bool,
    applying: bool,
    result: Option<&'a Result<ReleaseCheckResult, String>>,
    spinner_angle: f32,
    reduced: bool,
    pulse_alpha: f32,
) -> Element<'a, SettingsMsg> {
    let check_label = if checking {
        ss::BTN_CHECKING_UPDATE
    } else {
        ss::BTN_CHECK_UPDATE
    };

    let check_icon: Element<'a, SettingsMsg> = if checking {
        spinner(15.0, p.accent, spinner_angle, reduced, pulse_alpha)
    } else {
        Icon::Refresh.view(15.0, p.text_primary).into()
    };

    let controls = row![
        button(
            row![
                check_icon,
                text(check_label).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 13])
        .on_press_maybe((!checking && !applying).then_some(SettingsMsg::CheckAppUpdate))
        .style(theme::subtle_btn(p)),
        button(
            row![
                Icon::ExternalLink.view(15.0, p.text_secondary),
                text(ss::BTN_GITHUB).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .on_press(SettingsMsg::OpenReleasesPage)
        .style(theme::ghost_btn(p, false)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let updater_desc = strings::fmt(
        ss::ROW_UPDATER_DESC,
        &[("version", env!("CARGO_PKG_VERSION"))],
    );
    let mut section = column![row![
        column![
            text(ss::ROW_UPDATER_TITLE)
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_BODY)
                .color(p.text_primary),
            text(updater_desc)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
        ]
        .spacing(3)
        .width(Fill),
        controls,
    ]
    .spacing(16)
    .align_y(Alignment::Center)]
    .spacing(8);

    if let Some(res) = result {
        match res {
            Ok(info) => {
                if info.has_newer {
                    let mut banner_row = row![
                        Icon::Download.view(15.0, p.accent),
                        text(strings::fmt(
                            ss::UPDATE_AVAILABLE,
                            &[("latest", &info.latest_tag), ("current", &info.current_version)],
                        ))
                        .size(theme::TEXT_META)
                        .color(p.accent)
                        .width(Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center);

                    if info.zip_download_url.is_some() {
                        banner_row = banner_row.push(
                            button(
                                text(if applying {
                                    ss::BTN_APPLYING_ZIP
                                } else {
                                    ss::BTN_APPLY_ZIP
                                })
                                .font(theme::FONT_MEDIUM)
                                .size(theme::TEXT_META),
                            )
                            .padding([6, 12])
                            .on_press_maybe((!applying).then_some(SettingsMsg::ApplyAppUpdate))
                            .style(theme::primary_btn(p)),
                        );
                    }
                    section = section.push(
                        container(banner_row)
                            .padding([9, 13])
                            .width(Fill)
                            .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
                    );
                } else {
                    let latest = if info.latest_tag.is_empty() {
                        "v1.0.0"
                    } else {
                        &info.latest_tag
                    };
                    section = section.push(
                        container(
                            row![
                                Icon::Check.view(15.0, p.success),
                                text(strings::fmt(ss::UPDATE_UP_TO_DATE, &[("latest", latest)]))
                                    .size(theme::TEXT_META)
                                    .color(p.success),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        )
                        .padding([9, 13])
                        .width(Fill)
                        .style(theme::pill_badge_style(p.success_soft, p.success, p.success)),
                    );
                }
            }
            Err(err) => {
                section = section.push(
                    container(
                        row![
                            Icon::Alert.view(15.0, p.warning),
                            text(err.as_str()).size(theme::TEXT_META).color(p.warning),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([9, 13])
                    .width(Fill)
                    .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
                );
            }
        }
    }

    section.into()
}

fn view_bot_tab<'a>(
    p: Palette,
    cfg: &'a AppSettingsConfig,
    bot_verifying: bool,
    bot_status: Option<&'a (bool, String)>,
    spinner_angle: f32,
    reduced: bool,
    pulse_alpha: f32,
) -> Element<'a, SettingsMsg> {
    let validation = if cfg.bot_user.is_empty() && cfg.bot_password.is_empty() {
        None
    } else {
        cfg.validate_bot_credentials().err()
    };

    let mut col = column![
        text(ss::BOT_INTRO)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary),
        column![
            text(ss::BOT_USER_LABEL)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
            text_input(ss::BOT_USER_PLACEHOLDER, &cfg.bot_user)
                .on_input(SettingsMsg::BotUserChanged)
                .padding([9, 12])
                .size(theme::TEXT_BODY)
                .style(theme::input_style(p)),
        ]
        .spacing(6),
        column![
            text(ss::BOT_PASS_LABEL)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
            text_input(ss::BOT_PASS_PLACEHOLDER, &cfg.bot_password)
                .secure(true)
                .on_input(SettingsMsg::BotPasswordChanged)
                .padding([9, 12])
                .size(theme::TEXT_BODY)
                .style(theme::input_style(p)),
        ]
        .spacing(6),
    ]
    .spacing(14);

    if let Some(err) = validation {
        col = col.push(
            container(
                row![
                    Icon::Alert.view(15.0, p.warning),
                    text(err).size(theme::TEXT_META).color(p.warning),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([9, 13])
            .width(Fill)
            .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
        );
    }

    let verify_label = if bot_verifying {
        ss::BTN_VERIFYING_BOT
    } else {
        ss::BTN_VERIFY_BOT
    };
    let verify_icon: Element<'a, SettingsMsg> = if bot_verifying {
        spinner(15.0, p.accent, spinner_angle, reduced, pulse_alpha)
    } else {
        Icon::Key.view(15.0, p.text_primary).into()
    };
    let mut verify_btn = button(
        row![
            verify_icon,
            text(verify_label).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([9, 15])
    .style(theme::subtle_btn(p));
    if !bot_verifying {
        verify_btn = verify_btn.on_press(SettingsMsg::VerifyBotPassword);
    }

    let guide_btn = button(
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
    .on_press(SettingsMsg::OpenBotGuide)
    .style(theme::ghost_btn(p, false));

    col = col.push(
        row![verify_btn, guide_btn, space::horizontal()]
            .spacing(10)
            .align_y(Alignment::Center),
    );

    if let Some((ok, msg)) = bot_status {
        let (bg, col_c, icon) = if *ok {
            (p.success_soft, p.success, Icon::Check)
        } else {
            (p.danger_soft, p.danger, Icon::Alert)
        };
        col = col.push(
            container(
                row![
                    icon.view(14.0, col_c),
                    text(msg.as_str()).size(12).color(col_c),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([9, 12])
            .width(Fill)
            .style(theme::pill_badge_style(bg, col_c, col_c)),
        );
    }

    col.into()
}

fn view_credits_tab<'a>(
    p: Palette,
    app_logo: image::Handle,
    stagger: [f32; 4],
    reduced: bool,
) -> Element<'a, SettingsMsg> {
    let wrap_stagger = |el: Element<'a, SettingsMsg>, t: f32| -> Element<'a, SettingsMsg> {
        if !reduced && t < 0.998 {
            MotionBox::new(el)
                .offset(0.0, (1.0 - t) * 10.0)
                .into()
        } else {
            el
        }
    };

    let p0 = p.with_alpha(stagger[0]);
    let ver_str = strings::fmt(
        ss::CREDITS_VERSION_LABEL,
        &[("version", env!("CARGO_PKG_VERSION"))],
    );
    let hero = container(
        row![
            container(
                image(app_logo)
                    .width(Length::Fixed(38.0))
                    .height(Length::Fixed(38.0))
                    .opacity(p0.bg_surface.a)
                    .content_fit(ContentFit::Contain),
            )
            .width(Length::Fixed(48.0))
            .height(Length::Fixed(48.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(theme::subpanel_style(p0)),
            column![
                row![
                    text(sa::NAME)
                        .font(theme::FONT_BOLD)
                        .size(theme::TEXT_MODAL_TITLE)
                        .color(p0.text_primary),
                    container(
                        text(ver_str)
                            .font(theme::FONT_SEMIBOLD)
                            .size(12)
                            .color(p0.accent),
                    )
                    .padding([2, 8])
                    .style(theme::pill_badge_style(p0.accent_soft, p0.accent, p0.accent)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(credits::SUBTITLE)
                    .size(theme::TEXT_META)
                    .color(p0.text_secondary),
            ]
            .spacing(4)
            .width(Fill),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([12, 14])
    .style(theme::subpanel_style(p0));

    let mut col = column![wrap_stagger(hero.into(), stagger[0])].spacing(16);

    for (gidx, grp) in credits::GROUPS.iter().enumerate() {
        let st = stagger.get(gidx + 1).copied().unwrap_or(1.0);
        let pg = p.with_alpha(st);

        let mut rows_col = column![].spacing(0);
        for (iidx, item) in grp.items.iter().enumerate() {
            if iidx > 0 {
                rows_col = rows_col.push(
                    container(space::vertical().height(1))
                        .width(Fill)
                        .style(theme::divider_style(pg)),
                );
            }
            let mut title_line = row![
                text(item.name)
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_BODY)
                    .color(pg.text_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if !item.role.is_empty() {
                title_line = title_line.push(
                    container(
                        text(item.role)
                            .font(theme::FONT_MEDIUM)
                            .size(11.5)
                            .color(pg.accent),
                    )
                    .padding([2, 8])
                    .style(theme::pill_badge_style(pg.accent_soft, pg.accent, pg.accent)),
                );
            }

            let mut left = column![title_line].spacing(4).width(Fill);
            if !item.note.is_empty() {
                left = left.push(
                    text(item.note)
                        .size(theme::TEXT_META)
                        .color(pg.text_secondary),
                );
            }

            let mut links_row = row![].spacing(6).align_y(Alignment::Center);
            for link in item.links {
                links_row = links_row.push(
                    button(
                        row![
                            Icon::ExternalLink.view(12.5, pg.text_secondary),
                            text(link.label)
                                .font(theme::FONT_MEDIUM)
                                .size(12.5)
                                .color(pg.text_primary),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 10])
                    .on_press(SettingsMsg::OpenExternalUrl(link.url))
                    .style(theme::subtle_btn(pg)),
                );
            }

            rows_col = rows_col.push(
                container(
                    row![left, links_row]
                        .spacing(12)
                        .align_y(Alignment::Center),
                )
                .width(Fill)
                .padding([11, 14]),
            );
        }

        let section = column![
            text(grp.title)
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_CONTROL)
                .color(pg.text_secondary),
            container(rows_col)
                .width(Fill)
                .style(theme::subpanel_style(pg)),
        ]
        .spacing(7);

        col = col.push(wrap_stagger(section.into(), st));
    }

    let p_last = p.with_alpha(stagger[3]);
    let mut bottom = column![].spacing(12);
    if !credits::DISCLAIMER.is_empty() {
        bottom = bottom.push(
            container(
                column![
                    row![
                        Icon::Alert.view(14.0, p_last.text_muted),
                        text(ss::CREDITS_DISCLAIMER_TITLE)
                            .font(theme::FONT_SEMIBOLD)
                            .size(theme::TEXT_META)
                            .color(p_last.text_secondary),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                    text(credits::DISCLAIMER)
                        .size(theme::TEXT_META)
                        .color(p_last.text_muted),
                ]
                .spacing(6),
            )
            .width(Fill)
            .padding([11, 14])
            .style(theme::subpanel_style(p_last)),
        );
    }

    let mut links_footer = row![].spacing(8).align_y(Alignment::Center);
    if !credits::REPO_URL.is_empty() {
        links_footer = links_footer.push(
            button(
                row![
                    Icon::ExternalLink.view(14.0, p_last.text_primary),
                    text(ss::BTN_GITHUB)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 13])
            .on_press(SettingsMsg::OpenExternalUrl(credits::REPO_URL))
            .style(theme::subtle_btn(p_last)),
        );
    }
    if !credits::LICENSE_URL.is_empty() {
        links_footer = links_footer.push(
            button(
                row![
                    Icon::Book.view(14.0, p_last.text_secondary),
                    text(ss::CREDITS_BTN_LICENSE)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 13])
            .on_press(SettingsMsg::OpenExternalUrl(credits::LICENSE_URL))
            .style(theme::ghost_btn(p_last, false)),
        );
    }
    bottom = bottom.push(links_footer);

    col = col.push(wrap_stagger(bottom.into(), stagger[3]));
    col.into()
}

fn setting_row<'a>(
    p: Palette,
    title: &'static str,
    subtitle: &'static str,
    control: Element<'a, SettingsMsg>,
) -> Element<'a, SettingsMsg> {
    row![
        column![
            text(title)
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_BODY)
                .color(p.text_primary),
            text(subtitle)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
        ]
        .spacing(3)
        .width(Fill),
        control,
    ]
    .spacing(16)
    .align_y(Alignment::Center)
    .into()
}
