use iced::widget::{button, column, container, pick_list, row, scrollable, space, text, text_input, toggler};
use iced::{Alignment, Element, Fill, Length};

use ether_core::settings::AppSettingsConfig;
use ether_core::strings::{self, common as sc, settings as ss};
use ether_core::theme::AppTheme;
use ether_core::updater::ReleaseCheckResult;

use crate::icons::Icon;
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    System,
    FandomBot,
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
    BotUserChanged(String),
    BotPasswordChanged(String),
    VerifyBotPassword,
    CheckAppUpdate,
    ApplyAppUpdate,
    OpenReleasesPage,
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

const UI_SCALES: &[&str] = &[
    "90%",
    ss::OPT_UI_SCALE_DEFAULT,
    "110%",
    "125%",
    "140%",
    "150%",
];

pub fn format_ui_scale_label(scale: f32) -> String {
    let pct = (scale * 100.0).round() as i32;
    if pct == 100 {
        ss::OPT_UI_SCALE_DEFAULT.to_string()
    } else {
        format!("{pct}%")
    }
}

pub fn parse_ui_scale_label(label: &str) -> f32 {
    let digits: String = label.chars().take_while(|c| c.is_ascii_digit()).collect();
    let pct = digits.parse::<f32>().unwrap_or(100.0);
    (pct / 100.0).clamp(0.85, 1.6)
}

#[allow(clippy::too_many_arguments)]
pub fn view_settings_modal<'a>(
    p: Palette,
    app_theme: AppTheme,
    tab: SettingsTab,
    cfg: &'a AppSettingsConfig,
    bot_verifying: bool,
    bot_status: Option<&'a (bool, String)>,
    checking_app_update: bool,
    applying_app_update: bool,
    update_result: Option<&'a Result<ReleaseCheckResult, String>>,
) -> Element<'a, SettingsMsg> {
    let header = row![
        Icon::Settings.view(19.0, p.accent),
        text(ss::MODAL_TITLE)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_MODAL_TITLE)
            .color(p.text_primary),
        space::horizontal(),
        button(Icon::Close.view(17.0, p.text_secondary))
            .on_press(SettingsMsg::Close)
            .padding(7)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let tabs = row![
        button(
            row![
                Icon::Settings.view(15.0, if tab == SettingsTab::System { p.accent } else { p.text_secondary }),
                text(ss::TAB_SYSTEM).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([8, 14])
        .on_press(SettingsMsg::SwitchTab(SettingsTab::System))
        .style(theme::segmented_tab_btn(p, tab == SettingsTab::System)),
        button(
            row![
                Icon::Key.view(15.0, if tab == SettingsTab::FandomBot { p.accent } else { p.text_secondary }),
                text(ss::TAB_BOT).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([8, 14])
        .on_press(SettingsMsg::SwitchTab(SettingsTab::FandomBot))
        .style(theme::segmented_tab_btn(p, tab == SettingsTab::FandomBot)),
    ]
    .spacing(8);

    let body: Element<'a, SettingsMsg> = match tab {
        SettingsTab::System => view_system_tab(
            p,
            app_theme,
            cfg,
            checking_app_update,
            applying_app_update,
            update_result,
        ),
        SettingsTab::FandomBot => view_bot_tab(p, cfg, bot_verifying, bot_status),
    };

    let footer = row![
        text(ss::FOOTER_DPAPI_NOTE)
            .size(theme::TEXT_META)
            .color(p.text_secondary),
        space::horizontal(),
        button(text(sc::CANCEL).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
            .padding([8, 16])
            .on_press(SettingsMsg::Close)
            .style(theme::subtle_btn(p)),
        button(text(ss::BTN_SAVE_CHANGES).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL))
            .padding([8, 18])
            .on_press(SettingsMsg::SaveAndClose)
            .style(theme::primary_btn(p)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let dialog = container(
        column![
            container(header).padding([16, 22]),
            container(tabs).padding([0, 22]),
            space::vertical().height(12),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
            scrollable(container(body).padding([18, 22]))
                .height(Length::Fixed(490.0))
                .style(theme::thin_scrollable(p)),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
            container(footer).padding([14, 22]),
        ],
    )
    .width(Length::Fixed(740.0))
    .style(theme::modal_style(p));

    container(
        column![
            space::vertical().height(Fill),
            dialog,
            space::vertical().height(Fill),
        ]
        .width(Fill)
        .align_x(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .style(theme::backdrop_style(p))
    .into()
}

fn view_system_tab<'a>(
    p: Palette,
    app_theme: AppTheme,
    cfg: &'a AppSettingsConfig,
    checking_app_update: bool,
    applying_app_update: bool,
    update_result: Option<&'a Result<ReleaseCheckResult, String>>,
) -> Element<'a, SettingsMsg> {
    let fonts: Vec<String> = FONT_FAMILIES.iter().map(|s| (*s).to_string()).collect();
    let sizes: Vec<String> = FONT_SIZES.iter().map(|s| (*s).to_string()).collect();
    let heights: Vec<String> = LINE_HEIGHTS.iter().map(|s| (*s).to_string()).collect();
    let rc_intervals: Vec<String> = UPDATE_INTERVALS.iter().map(|s| (*s).to_string()).collect();
    let save_intervals: Vec<String> = AUTO_SAVE_INTERVALS.iter().map(|s| (*s).to_string()).collect();
    let ui_scales: Vec<String> = UI_SCALES.iter().map(|s| (*s).to_string()).collect();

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
                .text_size(theme::TEXT_CONTROL),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        ),
        setting_row(
            p,
            ss::ROW_FONT_TITLE,
            ss::ROW_FONT_DESC,
            pick_list(fonts, sel_font, SettingsMsg::FontFamilyChanged)
                .width(Length::Fixed(210.0))
                .text_size(theme::TEXT_CONTROL)
                .into(),
        ),
        setting_row(
            p,
            ss::ROW_FONT_SIZE_TITLE,
            ss::ROW_FONT_SIZE_DESC,
            row![
                pick_list(sizes, Some(cfg.font_size.clone()), SettingsMsg::FontSizeChanged)
                    .width(Length::Fixed(145.0))
                    .text_size(theme::TEXT_CONTROL),
                pick_list(heights, Some(cfg.line_height.clone()), SettingsMsg::LineHeightChanged)
                    .width(Length::Fixed(145.0))
                    .text_size(theme::TEXT_CONTROL),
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
                .text_size(theme::TEXT_CONTROL),
                toggler(cfg.auto_save_on_type)
                    .label(ss::TOGGLE_SAVE_ON_TYPE)
                    .on_toggle(SettingsMsg::AutoSaveOnTypeToggled)
                    .size(20)
                    .text_size(theme::TEXT_CONTROL),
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
                    .size(20),
                pick_list(
                    rc_intervals,
                    Some(cfg.update_interval.clone()),
                    SettingsMsg::UpdateIntervalChanged
                )
                .width(Length::Fixed(185.0))
                .text_size(theme::TEXT_CONTROL),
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
                .into(),
        ),
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        view_updater_section(p, checking_app_update, applying_app_update, update_result),
    ]
    .spacing(16)
    .into()
}

fn view_updater_section<'a>(
    p: Palette,
    checking: bool,
    applying: bool,
    result: Option<&'a Result<ReleaseCheckResult, String>>,
) -> Element<'a, SettingsMsg> {
    let check_label = if checking {
        ss::BTN_CHECKING_UPDATE
    } else {
        ss::BTN_CHECK_UPDATE
    };

    let controls = row![
        button(
            row![
                Icon::Refresh.view(15.0, p.text_primary),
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
                        "v2.0.0"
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
    let mut verify_btn = button(
        row![
            Icon::Key.view(15.0, p.text_primary),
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

    col = col.push(row![verify_btn, space::horizontal()].align_y(Alignment::Center));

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
