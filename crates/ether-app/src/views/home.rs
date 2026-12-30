use std::collections::BTreeMap;

use chrono::{Datelike, Local, NaiveDate};
use iced::widget::{
    button, canvas, column, container, image, mouse_area, progress_bar, row, scrollable, space,
    text, text_input,
};
use iced::{Alignment, ContentFit, Element, Fill, FillPortion, Length};

use ether_core::calendar::CalendarEventItem;
use ether_core::converter::GameWikiStats;
use ether_core::history::RecentFileRecord;
use ether_core::paths::format_bytes;
use ether_core::project::StorageStats;
use ether_core::strings::{self, common as sc, home as sh, tooltips as stip};

use crate::anim::Spring;
use crate::icons::Icon;
use crate::motion_box::{MotionBox, spinner};
use crate::theme::{self, Palette, parse_hex_color};
use crate::views::chart::GrowthChart;

#[derive(Debug, Clone)]
pub struct GameCardState {
    pub game_id: &'static str,
    pub display_name: &'static str,
    pub short_name: &'static str,
    pub poster: image::Handle,
    pub installed: bool,
    pub installed_version: String,
    pub detected_version: Option<String>,
    pub has_update: bool,
    pub size_bytes: u64,
    pub downloading: bool,
    pub dl_closing: bool,
    pub progress_pct: i32,
    pub progress_msg: String,
    pub dl_spring: Spring,
    pub progress_spring: Spring,
}

#[derive(Debug, Clone)]
pub enum HomeMsg {
    OpenGameTranslate(String),
    StartDownloadGame(String),
    CancelDownloadGame(String),
    AskDeleteGame(String),
    HoverGame(usize, bool),
    CheckGitUpdates,
    SelectChartGame(String),
    #[allow(dead_code)]
    RefreshStats,
    #[allow(dead_code)]
    RefreshCalendar,
    #[allow(dead_code)]
    CalendarPrevMonth,
    #[allow(dead_code)]
    CalendarNextMonth,
    CalendarToday,
    CalendarFilterGame(String),
    CalendarSelectDate(NaiveDate),
    RecentSearchChanged(String),
    OpenRecentFile(String),
    StartRenameFile(String, String),
    RenameInputChanged(String),
    ConfirmRenameFile,
    CancelRenameFile,
    AskDeleteFile(String, String),
}

pub struct HomeViewProps<'a> {
    pub palette: Palette,
    pub games: &'a [GameCardState],
    pub checking_updates: bool,
    pub stats: &'a BTreeMap<String, GameWikiStats>,
    pub stats_loading: bool,
    pub selected_chart_game: &'a str,
    pub calendar_events: &'a [CalendarEventItem],
    pub calendar_loading: bool,
    pub calendar_failed: bool,
    pub calendar_year: i32,
    pub calendar_month: u32,
    pub calendar_selected_date: NaiveDate,
    pub calendar_filter: &'a str,
    pub recent_files: &'a [RecentFileRecord],
    pub recent_search: &'a str,
    pub renaming_path: Option<&'a str>,
    pub rename_draft: &'a str,
    pub storage: &'a StorageStats,
    // Motion
    pub reduced: bool,
    pub spinner_angle: f32,
    pub pulse_alpha: f32,
    pub game_stagger: [f32; 3],
    pub game_hover: [f32; 3],
    pub recent_stagger: f32,
    pub calendar_stagger: [f32; 3],
    pub growth_stagger: f32,
    pub chart_reveal: f32,
    pub chart_points: [f32; 5],
    pub calendar_slide: f32,
    pub calendar_dir: f32,
    pub calendar_day_pop: f32,
}

pub fn view_home<'a>(props: HomeViewProps<'a>) -> Element<'a, HomeMsg> {
    let p = props.palette;

    let ready_count = props.games.iter().filter(|g| g.installed).count();
    let total_size_str = format_bytes(props.storage.total_bytes);
    let ready_str = ready_count.to_string();

    let _ = props.checking_updates;

    // Top row: concise section header + Storage summary
    let header = row![
        column![
            text(sh::PAGE_TITLE)
                .font(theme::FONT_BOLD)
                .size(theme::TEXT_PAGE_TITLE)
                .color(p.text_primary),
            text(sh::PAGE_SUBTITLE)
                .size(theme::TEXT_BODY)
                .color(p.text_secondary),
        ]
        .spacing(4),
        space::horizontal(),
        container(
            row![
                Icon::Database.view(14.0, p.success),
                text(strings::fmt(
                    sh::STORAGE_SUMMARY,
                    &[("size", &total_size_str), ("ready", &ready_str)],
                ))
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .style(theme::subpanel_style(p)),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // 1. Game Data List (3 Horizontal Cards stacked vertically in Region 1: Top-Left)
    let mut cards_col = column![].spacing(8);
    for (idx, g) in props.games.iter().enumerate() {
        let st = props.game_stagger.get(idx).copied().unwrap_or(1.0);
        let hov = props.game_hover.get(idx).copied().unwrap_or(0.0);
        let card = view_game_card(p.with_alpha(st), idx, g, hov, props.reduced);
        let card_el: Element<'a, HomeMsg> = if !props.reduced && st < 0.998 {
            MotionBox::new(card)
                .offset(0.0, (1.0 - st) * 14.0)
                .scale(0.97 + 0.03 * st)
                .into()
        } else {
            card
        };
        cards_col = cards_col.push(card_el);
    }

    // 2. 4-Region 2x2 Grid:
    //    Region 1 (Top-Left): Vertical Game Cards | Region 2 (Top-Right): 3-row Calendar
    //    Region 4 (Bottom-Left): Recent Files     | Region 3 (Bottom-Right): Growth Chart
    let recent_raw = view_recent_and_storage_panel(
        p.with_alpha(props.recent_stagger),
        props.recent_files,
        props.recent_search,
        props.renaming_path,
        props.rename_draft,
        props.storage,
    );
    let recent_panel: Element<'a, HomeMsg> = if !props.reduced && props.recent_stagger < 0.998 {
        MotionBox::new(recent_raw)
            .offset(0.0, (1.0 - props.recent_stagger) * 12.0)
            .into()
    } else {
        recent_raw
    };

    let left_col = column![cards_col, recent_panel]
        .spacing(12)
        .width(FillPortion(6))
        .height(Fill);

    let cal_panel = view_calendar_panel(
        p,
        props.calendar_events,
        props.calendar_loading,
        props.calendar_failed,
        props.calendar_year,
        props.calendar_month,
        props.calendar_selected_date,
        props.calendar_filter,
        props.reduced,
        props.spinner_angle,
        props.pulse_alpha,
        props.calendar_stagger,
        props.calendar_slide,
        props.calendar_dir,
        props.calendar_day_pop,
    );

    let growth_raw = view_growth_panel(
        p.with_alpha(props.growth_stagger),
        props.stats,
        props.stats_loading,
        props.selected_chart_game,
        props.chart_reveal,
        props.chart_points,
        props.reduced,
        props.spinner_angle,
        props.pulse_alpha,
    );
    let growth_panel: Element<'a, HomeMsg> = if !props.reduced && props.growth_stagger < 0.998 {
        MotionBox::new(growth_raw)
            .offset(0.0, (1.0 - props.growth_stagger) * 12.0)
            .into()
    } else {
        growth_raw
    };

    let right_col = column![cal_panel, growth_panel]
        .spacing(12)
        .width(FillPortion(4))
        .height(Fill);

    let main_grid = row![left_col, right_col]
        .spacing(12)
        .height(Fill)
        .align_y(Alignment::Start);

    container(
        column![header, main_grid]
            .spacing(12)
            .padding([12, 20])
            .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .into()
}

fn view_game_card<'a>(
    p: Palette,
    idx: usize,
    g: &'a GameCardState,
    hover_t: f32,
    reduced: bool,
) -> Element<'a, HomeMsg> {
    let accent = p.game_color(g.game_id);
    let hov = if reduced { 0.0 } else { hover_t.clamp(0.0, 1.2) };

    let frame_accent = if g.installed {
        accent
    } else {
        iced::Color { a: 0.35, ..p.border_strong }
    };
    let poster: Element<'a, HomeMsg> = {
        let img = image(g.poster.clone())
            .width(Length::Fixed(62.0))
            .height(Length::Fixed(62.0))
            .content_fit(ContentFit::Cover)
            .border_radius(12.0)
            .opacity(if g.installed { p.bg_surface.a } else { 0.42_f32 * p.bg_surface.a });
        let inner_img: Element<'a, HomeMsg> = if hov > 0.002 {
            MotionBox::new(img)
                .scale(1.0 + 0.045 * hov)
                .clip(true)
                .into()
        } else {
            img.into()
        };
        container(inner_img)
            .padding(1.5)
            .style(theme::poster_frame_style(p, frame_accent))
            .into()
    };

    let status_pill = if g.installed {
        let mut status_txt = strings::fmt(
            sh::STATUS_INSTALLED,
            &[("version", &g.installed_version)],
        );
        if g.size_bytes > 0 {
            status_txt.push_str(" · ");
            status_txt.push_str(&format_bytes(g.size_bytes));
        }
        container(
            row![
                Icon::Check.view(13.0, p.success),
                text(status_txt)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .color(p.success),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .style(theme::pill_badge_style(p.success_soft, p.success, p.success))
    } else {
        container(
            text(sh::STATUS_NOT_INSTALLED)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
        )
        .padding([4, 10])
        .style(theme::pill_badge_style(p.bg_elevated, p.border_strong, p.text_secondary))
    };

    let mut meta_row = row![status_pill].spacing(8).align_y(Alignment::Center);
    if g.has_update {
        if let Some(ref det) = g.detected_version {
            meta_row = meta_row.push(
                container(
                    text(strings::fmt(sh::BADGE_NEW_VERSION, &[("version", det)]))
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_META)
                        .color(p.warning),
                )
                .padding([4, 10])
                .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
            );
        }
    }

    let title_row = text(g.display_name)
        .font(theme::FONT_BOLD)
        .size(theme::TEXT_SECTION_TITLE)
        .color(p.text_primary);

    if g.downloading {
        let ease = g.dl_spring.value.clamp(0.0, 1.0);
        let display_pct = g.progress_spring.value.clamp(0.0, 100.0);
        let dl_msg = if g.progress_msg == sh::DOWNLOADING_CANCELLING {
            sh::DOWNLOADING_CANCELLING
        } else {
            fun_download_status(g.progress_pct)
        };
        let top_row = row![
            title_row,
            space::horizontal(),
            text(format!("{}%", display_pct.round() as i32))
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_META)
                .color(iced::Color { a: ease * p.accent.a, ..accent }),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let progress_row = column![
            progress_bar(0.0..=100.0, display_pct).girth(1.5 + 4.0 * ease),
            text(dl_msg).size(theme::TEXT_META).color(iced::Color {
                a: ease * p.text_secondary.a,
                ..p.text_secondary
            }),
        ]
        .spacing(8)
        .width(Fill);

        let info_col = column![top_row, progress_row]
            .spacing(6)
            .width(Fill);

        let cancel_btn = theme::with_tooltip(
            button(Icon::Close.view(15.0, p.text_primary))
                .padding([8, 10])
                .on_press(HomeMsg::CancelDownloadGame(g.game_id.to_string()))
                .style(theme::danger_btn(p)),
            stip::GAME_CANCEL_DOWNLOAD,
            iced::widget::tooltip::Position::Top,
            p,
        );

        let inner = container(
            row![poster, info_col, cancel_btn]
                .spacing(12)
                .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .width(Fill)
        .style(theme::card_style(p));

        mouse_area(inner)
            .on_enter(HomeMsg::HoverGame(idx, true))
            .on_exit(HomeMsg::HoverGame(idx, false))
            .into()
    } else {
        let btn_translate = theme::with_tooltip(
            button(Icon::Translate.view(
                15.0,
                if g.installed {
                    p.on_accent()
                } else {
                    p.text_muted
                },
            ))
            .padding([8, 10])
            .on_press_maybe(
                g.installed
                    .then_some(HomeMsg::OpenGameTranslate(g.game_id.to_string())),
            )
            .style(theme::primary_btn(p)),
            stip::GAME_OPEN_TRANSLATE,
            iced::widget::tooltip::Position::Top,
            p,
        );

        let mut right_actions = row![btn_translate]
            .spacing(6)
            .align_y(Alignment::Center);

        if g.installed {
            let update_tip = if g.has_update {
                stip::GAME_UPDATE
            } else {
                stip::GAME_UP_TO_DATE
            };
            let btn_update = theme::with_tooltip(
                button(Icon::ArrowUp.view(
                    15.0,
                    if g.has_update {
                        p.warning
                    } else {
                        p.text_muted
                    },
                ))
                .padding([8, 10])
                .on_press_maybe(
                    g.has_update
                        .then_some(HomeMsg::StartDownloadGame(g.game_id.to_string())),
                )
                .style(theme::subtle_btn(p)),
                update_tip,
                iced::widget::tooltip::Position::Top,
                p,
            );

            let btn_delete = theme::with_tooltip(
                button(Icon::Trash.view(15.0, p.danger))
                    .padding([8, 10])
                    .on_press(HomeMsg::AskDeleteGame(g.game_id.to_string()))
                    .style(theme::ghost_btn(p, false)),
                stip::GAME_DELETE,
                iced::widget::tooltip::Position::Top,
                p,
            );

            right_actions = right_actions.push(btn_update).push(btn_delete);
        } else {
            let btn_download = theme::with_tooltip(
                button(Icon::Download.view(15.0, p.text_primary))
                    .padding([8, 10])
                    .on_press(HomeMsg::StartDownloadGame(g.game_id.to_string()))
                    .style(theme::subtle_btn(p)),
                stip::GAME_DOWNLOAD,
                iced::widget::tooltip::Position::Top,
                p,
            );

            right_actions = right_actions.push(btn_download);
        }

        let info_col = column![title_row, meta_row]
            .spacing(8)
            .width(Fill);

        let card_inner = row![poster, info_col, right_actions]
            .spacing(12)
            .align_y(Alignment::Center);
        let lifted_inner: Element<'a, HomeMsg> = if hov > 0.002 {
            MotionBox::new(card_inner).offset(0.0, -2.0 * hov).into()
        } else {
            card_inner.into()
        };

        let card_btn = button(lifted_inner)
            .padding([10, 14])
            .width(Fill)
            .on_press_maybe(
                g.installed
                    .then_some(HomeMsg::OpenGameTranslate(g.game_id.to_string())),
            )
            .style(theme::card_btn_style(p));

        mouse_area(card_btn)
            .on_enter(HomeMsg::HoverGame(idx, true))
            .on_exit(HomeMsg::HoverGame(idx, false))
            .into()
    }
}

#[allow(clippy::too_many_arguments)]
fn view_growth_panel<'a>(
    p: Palette,
    stats: &'a BTreeMap<String, GameWikiStats>,
    loading: bool,
    selected_game: &'a str,
    chart_reveal: f32,
    chart_points: [f32; 5],
    reduced: bool,
    spinner_angle: f32,
    pulse_alpha: f32,
) -> Element<'a, HomeMsg> {
    let tab_btn = |id: &'static str, label: &'static str| {
        let active = selected_game == id;
        button(text(label).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
            .padding([6, 13])
            .on_press(HomeMsg::SelectChartGame(id.to_string()))
            .style(theme::segmented_tab_btn(p, active))
    };

    let header = row![
        Icon::Chart.view(18.0, p.game_color(selected_game)),
        text(sh::GROWTH_TITLE)
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_SECTION_TITLE)
            .color(p.text_primary),
        space::horizontal(),
        tab_btn("genshin", sc::GAME_GENSHIN_SHORT),
        tab_btn("hsr", sc::GAME_HSR_SHORT),
        tab_btn("zzz", sc::GAME_ZZZ_SHORT),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let active_stat = stats.get(selected_game);
    let accent = p.game_color(selected_game);

    let metrics_and_chart: Element<'a, HomeMsg> = if let Some(st) = active_stat {
        let badge_text = if st.growth_badge.is_empty() {
            let cnt_s = st.growth_articles.to_string();
            strings::fmt(sh::GROWTH_BADGE_FALLBACK, &[("count", &cnt_s)])
        } else {
            st.growth_badge.clone()
        };

        let metrics_strip = row![
            metric_cell(p, sh::GROWTH_METRIC_ARTICLES_VI, format_number(st.vi.articles), accent),
            metric_cell(p, sh::GROWTH_METRIC_EDITS, format_number(st.vi.edits), p.text_primary),
            metric_cell(p, sh::GROWTH_METRIC_IMAGES, format_number(st.vi.images), p.text_primary),
            metric_cell(
                p,
                sh::GROWTH_METRIC_ACTIVE_USERS,
                format_number(st.vi.active_users),
                p.success
            ),
            space::horizontal(),
            container(
                text(badge_text)
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_META)
                    .color(p.success),
            )
            .padding([5, 12])
            .style(theme::pill_badge_style(p.success_soft, p.success, p.success)),
        ]
        .spacing(28)
        .align_y(Alignment::Center);

        let chart_widget = canvas(GrowthChart {
            points: st.chart_points.clone(),
            dates: st.chart_dates.clone(),
            max_value: st.chart_max_value,
            accent,
            palette: p,
            reveal_progress: chart_reveal,
            point_scales: chart_points,
        })
        .width(Fill)
        .height(Fill);

        let footer_note = container(
            text(sh::GROWTH_FOOTER)
                .size(theme::TEXT_META)
                .color(p.text_muted),
        )
        .width(Fill)
        .align_x(Alignment::Center);

        column![metrics_strip, chart_widget, footer_note]
            .spacing(8)
            .height(Fill)
            .into()
    } else if loading {
        container(
            row![
                spinner(16.0, accent, spinner_angle, reduced, pulse_alpha),
                text(sh::GROWTH_LOADING)
                    .size(theme::TEXT_BODY)
                    .color(iced::Color {
                        a: p.text_secondary.a * pulse_alpha,
                        ..p.text_secondary
                    }),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([40, 0])
        .width(Fill)
        .align_x(Alignment::Center)
        .into()
    } else {
        container(
            text(sh::GROWTH_EMPTY)
                .size(theme::TEXT_BODY)
                .color(p.text_secondary),
        )
        .padding([40, 0])
        .width(Fill)
        .align_x(Alignment::Center)
        .into()
    };

    container(column![header, metrics_and_chart].spacing(12).height(Fill))
        .padding([16, 20])
        .width(Fill)
        .height(Fill)
        .style(theme::card_style(p))
        .into()
}

fn metric_cell<'a>(
    p: Palette,
    label: &'static str,
    value: String,
    value_color: iced::Color,
) -> Element<'a, HomeMsg> {
    column![
        text(value)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_KPI)
            .color(value_color),
        text(label)
            .font(theme::FONT_MEDIUM)
            .size(theme::TEXT_META)
            .color(p.text_secondary),
    ]
    .spacing(3)
    .into()
}

fn view_recent_and_storage_panel<'a>(
    p: Palette,
    recent_files: &'a [RecentFileRecord],
    search: &'a str,
    renaming_path: Option<&'a str>,
    rename_draft: &'a str,
    storage: &'a StorageStats,
) -> Element<'a, HomeMsg> {
    let header = row![
        Icon::File.view(18.0, p.accent),
        text(sh::RECENT_HEADING)
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_SECTION_TITLE)
            .color(p.text_primary),
        space::horizontal(),
        text_input(sh::RECENT_FILTER_PLACEHOLDER, search)
            .on_input(HomeMsg::RecentSearchChanged)
            .width(Length::Fixed(230.0))
            .padding([7, 11])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let q = search.trim().to_lowercase();
    let filtered: Vec<&RecentFileRecord> = recent_files
        .iter()
        .filter(|f| q.is_empty() || f.file_name.to_lowercase().contains(&q))
        .collect();

    let mut list_col = column![].spacing(6);
    if !filtered.is_empty() {
        for rec in filtered.iter().take(12) {
            let is_renaming = renaming_path == Some(rec.path.as_str());
            if is_renaming {
                let edit_row = row![
                    text_input(sh::RECENT_RENAME_PLACEHOLDER, rename_draft)
                        .on_input(HomeMsg::RenameInputChanged)
                        .on_submit(HomeMsg::ConfirmRenameFile)
                        .padding([7, 10])
                        .size(theme::TEXT_BODY)
                        .style(theme::input_style(p)),
                    button(Icon::Check.view(15.0, p.success))
                        .padding([7, 10])
                        .on_press(HomeMsg::ConfirmRenameFile)
                        .style(theme::subtle_btn(p)),
                    button(Icon::Close.view(15.0, p.text_secondary))
                        .padding([7, 10])
                        .on_press(HomeMsg::CancelRenameFile)
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(6)
                .align_y(Alignment::Center);
                list_col = list_col.push(edit_row);
            } else {
                let ext = if rec.file_type.is_empty() {
                    "JSON"
                } else {
                    rec.file_type.as_str()
                };
                let badge_col = match ext {
                    "JSON" => p.warning,
                    "WIKI" | "MEDIAWIKI" => p.accent,
                    _ => p.text_secondary,
                };
                let item_row = row![
                    button(
                        row![
                            container(
                                text(ext)
                                    .font(theme::FONT_SEMIBOLD)
                                    .size(theme::TEXT_META)
                                    .color(badge_col),
                            )
                            .padding([3, 8])
                            .style(theme::pill_badge_style(p.bg_elevated, p.border, badge_col)),
                            container(
                                text(&rec.file_name)
                                    .font(theme::FONT_MEDIUM)
                                    .size(theme::TEXT_BODY)
                                    .color(p.text_primary)
                                    .wrapping(text::Wrapping::None),
                            )
                            .width(Fill)
                            .clip(true),
                            text(&rec.project)
                                .size(theme::TEXT_META)
                                .color(p.text_secondary),
                            text(&rec.modified_time)
                                .size(theme::TEXT_META)
                                .color(p.text_secondary),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .width(Fill)
                    .padding([8, 10])
                    .on_press(HomeMsg::OpenRecentFile(rec.path.clone()))
                    .style(theme::ghost_btn(p, false)),
                    theme::with_tooltip(
                        button(Icon::Edit.view(15.0, p.text_secondary))
                            .padding([7, 8])
                            .on_press(HomeMsg::StartRenameFile(
                                rec.path.clone(),
                                rec.file_name.clone(),
                            ))
                            .style(theme::ghost_btn(p, false)),
                        stip::FILE_RENAME,
                        iced::widget::tooltip::Position::Top,
                        p,
                    ),
                    theme::with_tooltip(
                        button(Icon::Trash.view(15.0, p.danger))
                            .padding([7, 8])
                            .on_press(HomeMsg::AskDeleteFile(
                                rec.path.clone(),
                                rec.file_name.clone(),
                            ))
                            .style(theme::ghost_btn(p, false)),
                        stip::FILE_DELETE,
                        iced::widget::tooltip::Position::Top,
                        p,
                    ),
                ]
                .spacing(4)
                .align_y(Alignment::Center);
                list_col = list_col.push(item_row);
            }
        }
    }

    let _ = storage;

    let recent_body: Element<'a, HomeMsg> = if filtered.is_empty() {
        container(
            column![
                Icon::File.view(32.0, p.text_muted),
                text(if recent_files.is_empty() {
                    sh::RECENT_EMPTY_DISK
                } else {
                    sh::RECENT_EMPTY_SEARCH
                })
                .size(theme::TEXT_BODY)
                .color(p.text_secondary),
            ]
            .spacing(10)
            .align_x(Alignment::Center),
        )
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else {
        scrollable(list_col)
            .height(Fill)
            .direction(theme::thin_v_scroll())
            .style(theme::thin_scrollable(p))
            .into()
    };

    container(
        column![
            header,
            recent_body,
        ]
        .spacing(12),
    )
    .padding([18, 20])
    .width(Fill)
    .height(Fill)
    .style(theme::card_style(p))
    .into()
}

#[allow(clippy::too_many_arguments)]
fn view_calendar_panel<'a>(
    p: Palette,
    events: &'a [CalendarEventItem],
    loading: bool,
    failed: bool,
    year: i32,
    month: u32,
    selected_date: NaiveDate,
    filter_game: &'a str,
    reduced: bool,
    spinner_angle: f32,
    pulse_alpha: f32,
    week_stagger: [f32; 3],
    cal_slide: f32,
    cal_dir: f32,
    day_pop: f32,
) -> Element<'a, HomeMsg> {
    let today = Local::now().date_naive();

    let month_s = format!("{month:02}");
    let year_s = year.to_string();
    let header = row![
        Icon::Calendar.view(18.0, p.accent),
        text(strings::fmt(
            sh::CALENDAR_TITLE,
            &[("month", &month_s), ("year", &year_s)],
        ))
        .font(theme::FONT_SEMIBOLD)
        .size(theme::TEXT_SECTION_TITLE)
        .color(p.text_primary),
        space::horizontal(),
        button(text(sc::TODAY).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([6, 12])
            .on_press(HomeMsg::CalendarToday)
            .style(theme::subtle_btn(p)),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let fbtn = |id: &'static str, lbl: &'static str| {
        button(text(lbl).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([6, 12])
            .on_press(HomeMsg::CalendarFilterGame(id.to_string()))
            .style(theme::segmented_tab_btn(p, filter_game.eq_ignore_ascii_case(id)))
    };

    let filter_row = row![
        fbtn("all", sc::ALL),
        fbtn("genshin", sc::GAME_GENSHIN_SHORT),
        fbtn("hsr", sc::GAME_HSR_SHORT),
        fbtn("zzz", sc::GAME_ZZZ_SHORT),
    ]
    .spacing(6);

    // Weekday headers (T2..CN)
    let mut dow_row = row![].spacing(5);
    for lbl in [
        sh::CAL_DOW_MON,
        sh::CAL_DOW_TUE,
        sh::CAL_DOW_WED,
        sh::CAL_DOW_THU,
        sh::CAL_DOW_FRI,
        sh::CAL_DOW_SAT,
        sh::CAL_DOW_SUN,
    ] {
        dow_row = dow_row.push(
            container(
                text(lbl)
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_META)
                    .color(p.text_secondary),
            )
            .width(FillPortion(1))
            .align_x(Alignment::Center),
        );
    }

    // Build fixed 3x7 grid anchored on today (last week, current week, next week)
    let _ = selected_date;
    let offset_from_mon = today.weekday().num_days_from_monday() as i64;
    let grid_start = today - chrono::Duration::days(offset_from_mon + 7);

    let mut grid_col = column![dow_row].spacing(5);
    for week in 0..3 {
        let mut week_row = row![].spacing(5);
        for dow in 0..7 {
            let day = grid_start + chrono::Duration::days(week * 7 + dow);
            let in_month = day.month() == month;
            let is_today = day == today;
            let is_sel = day == selected_date;

            let day_events: Vec<&CalendarEventItem> = events
                .iter()
                .filter(|e| e.matches_date(day))
                .collect();

            let mut dots = row![].height(Length::Fixed(8.0)).spacing(4).align_y(Alignment::Center);
            for ev in day_events.iter().take(3) {
                let col = if is_sel {
                    theme::hex(0x09, 0x0d, 0x14)
                } else {
                    parse_hex_color(&ev.badge_color, p.accent)
                };
                dots = dots.push(
                    container(space::horizontal())
                        .width(Length::Fixed(6.0))
                        .height(Length::Fixed(6.0))
                        .style(theme::pill_badge_style(col, col, col)),
                );
            }

            let day_label = if day.day() == 1 {
                format!("1/{}", day.month())
            } else {
                day.day().to_string()
            };

            let cell_body = column![
                text(day_label)
                    .font(if is_sel || is_today { theme::FONT_BOLD } else { theme::FONT_MEDIUM })
                    .size(theme::TEXT_BODY),
                dots,
            ]
            .spacing(3)
            .align_x(Alignment::Center);

            let cell_btn: Element<'a, HomeMsg> = button(
                container(cell_body)
                    .width(Fill)
                    .height(Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .width(FillPortion(1))
            .height(Length::Fixed(56.0))
            .padding(2)
            .on_press(HomeMsg::CalendarSelectDate(day))
            .style(theme::calendar_day_btn(p, in_month, is_today, is_sel))
            .into();

            if is_sel && !reduced && (day_pop - 1.0).abs() > 0.002 {
                week_row = week_row.push(
                    container(MotionBox::new(cell_btn).scale(day_pop))
                        .width(FillPortion(1))
                        .height(Length::Fixed(56.0)),
                );
            } else {
                week_row = week_row.push(cell_btn);
            }
        }
        let wst = week_stagger.get(week as usize).copied().unwrap_or(1.0);
        let week_el: Element<'a, HomeMsg> = if !reduced && wst < 0.998 {
            MotionBox::new(week_row)
                .offset(0.0, (1.0 - wst) * 10.0)
                .into()
        } else {
            week_row.into()
        };
        grid_col = grid_col.push(week_el);
    }

    let grid_view: Element<'a, HomeMsg> = if !reduced && (cal_slide - 1.0).abs() > 0.002 {
        MotionBox::new(grid_col)
            .offset((1.0 - cal_slide) * cal_dir * 16.0, 0.0)
            .clip(true)
            .into()
    } else {
        grid_col.into()
    };

    // Selected-day event agenda
    let selected_events: Vec<&CalendarEventItem> = events
        .iter()
        .filter(|e| e.matches_date(selected_date))
        .collect();

    let sel_date_s = selected_date.format("%d/%m/%Y").to_string();
    let ev_cnt_s = selected_events.len().to_string();
    let agenda_header = row![
        text(strings::fmt(sh::CALENDAR_SELECTED_DATE, &[("date", &sel_date_s)]))
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_BODY)
            .color(p.text_primary),
        space::horizontal(),
        text(strings::fmt(sh::CALENDAR_EVENTS_COUNT, &[("count", &ev_cnt_s)]))
            .font(theme::FONT_MEDIUM)
            .size(theme::TEXT_META)
            .color(p.text_secondary),
    ];

    let mut agenda_col = column![].spacing(9);
    if loading && events.is_empty() {
        agenda_col = agenda_col.push(
            row![
                spinner(14.0, p.accent, spinner_angle, reduced, pulse_alpha),
                text(sh::CALENDAR_LOADING)
                    .size(theme::TEXT_BODY)
                    .color(iced::Color {
                        a: p.text_secondary.a * pulse_alpha,
                        ..p.text_secondary
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    } else if failed && events.is_empty() {
        agenda_col = agenda_col.push(
            text(sh::CALENDAR_FETCH_FAILED)
                .size(theme::TEXT_BODY)
                .color(p.danger),
        );
    } else if selected_events.is_empty() {
        agenda_col = agenda_col.push(
            text(sh::CALENDAR_EMPTY_DAY)
                .size(theme::TEXT_BODY)
                .color(p.text_secondary),
        );
    } else {
        for ev in selected_events {
            let dot_col = parse_hex_color(&ev.badge_color, p.accent);
            agenda_col = agenda_col.push(
                container(
                    row![
                        container(space::horizontal())
                            .width(Length::Fixed(8.0))
                            .height(Length::Fixed(8.0))
                            .style(theme::pill_badge_style(dot_col, dot_col, dot_col)),
                        text(&ev.title)
                            .font(theme::FONT_SEMIBOLD)
                            .size(theme::TEXT_BODY)
                            .color(p.text_primary)
                            .width(Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .width(Fill)
                .style(theme::subpanel_style(p)),
            );
        }
    }

    container(
        column![
            header,
            filter_row,
            grid_view,
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
            agenda_header,
            scrollable(agenda_col)
                .height(Length::Fixed(44.0))
                .style(theme::thin_scrollable(p)),
        ]
        .spacing(8),
    )
    .padding([12, 16])
    .width(Fill)
    .style(theme::card_style(p))
    .into()
}

fn fun_download_status(pct: i32) -> &'static str {
    match pct {
        ..=15 => sh::DL_FUN_STEP_1,
        16..=35 => sh::DL_FUN_STEP_2,
        36..=55 => sh::DL_FUN_STEP_3,
        56..=72 => sh::DL_FUN_STEP_4,
        73..=87 => sh::DL_FUN_STEP_5,
        88..=99 => sh::DL_FUN_STEP_6,
        _ => sh::DL_FUN_STEP_7,
    }
}

fn format_number(n: i32) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}
