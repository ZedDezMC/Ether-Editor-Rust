use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::{Datelike, Local, NaiveDate};
use iced::widget::{
    button, canvas, column, container, image, progress_bar, row, scrollable, space, text,
    text_input,
};
use iced::{Alignment, ContentFit, Element, Fill, FillPortion, Length};

use ether_core::calendar::CalendarEventItem;
use ether_core::converter::GameWikiStats;
use ether_core::history::RecentFileRecord;
use ether_core::paths::format_bytes;
use ether_core::project::StorageStats;
use ether_core::strings::{self, common as sc, home as sh};

use crate::icons::Icon;
use crate::theme::{self, Palette, parse_hex_color};
use crate::views::chart::GrowthChart;

#[derive(Debug, Clone)]
pub struct GameCardState {
    pub game_id: &'static str,
    pub display_name: &'static str,
    pub short_name: &'static str,
    pub poster_path: PathBuf,
    pub installed: bool,
    pub installed_version: String,
    pub detected_version: Option<String>,
    pub has_update: bool,
    pub downloading: bool,
    pub progress_pct: i32,
    pub progress_msg: String,
}

#[derive(Debug, Clone)]
pub enum HomeMsg {
    OpenGameTranslate(String),
    StartDownloadGame(String),
    CancelDownloadGame(String),
    AskDeleteGame(String),
    CheckGitUpdates,
    SelectChartGame(String),
    RefreshStats,
    RefreshCalendar,
    CalendarPrevMonth,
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
    pub calendar_year: i32,
    pub calendar_month: u32,
    pub calendar_selected_date: NaiveDate,
    pub calendar_filter: &'a str,
    pub recent_files: &'a [RecentFileRecord],
    pub recent_search: &'a str,
    pub renaming_path: Option<&'a str>,
    pub rename_draft: &'a str,
    pub storage: &'a StorageStats,
}

pub fn view_home<'a>(props: HomeViewProps<'a>) -> Element<'a, HomeMsg> {
    let p = props.palette;

    // Top row: concise section header + Check updates / Refresh actions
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
        button(
            row![
                Icon::Database.view(16.0, p.text_secondary),
                text(if props.checking_updates {
                    sh::BTN_CHECKING_GIT
                } else {
                    sh::BTN_CHECK_GIT
                })
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 15])
        .on_press_maybe((!props.checking_updates).then_some(HomeMsg::CheckGitUpdates))
        .style(theme::subtle_btn(p)),
        button(
            row![
                Icon::Refresh.view(16.0, p.text_secondary),
                text(sc::REFRESH).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 15])
        .on_press(HomeMsg::RefreshStats)
        .style(theme::subtle_btn(p)),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // 1. Game Data Strip (3 Horizontal Cards with Portrait Poster on Left)
    let mut cards_row = row![].spacing(16);
    for g in props.games {
        cards_row = cards_row.push(view_game_card(p, g));
    }

    // 2. Main 2-column grid (Left: Growth Chart + Recent Files & Storage | Right: Event Calendar)
    let left_col = column![
        view_growth_panel(
            p,
            props.stats,
            props.stats_loading,
            props.selected_chart_game
        ),
        view_recent_and_storage_panel(
            p,
            props.recent_files,
            props.recent_search,
            props.renaming_path,
            props.rename_draft,
            props.storage
        ),
    ]
    .spacing(18)
    .width(FillPortion(14));

    let right_col = view_calendar_panel(
        p,
        props.calendar_events,
        props.calendar_loading,
        props.calendar_year,
        props.calendar_month,
        props.calendar_selected_date,
        props.calendar_filter,
    );

    let main_grid = row![left_col, container(right_col).width(FillPortion(10))]
        .spacing(18)
        .align_y(Alignment::Start);

    let page = container(
        column![header, cards_row, main_grid]
            .spacing(18)
            .padding([20, 28]),
    )
    .max_width(1660.0)
    .width(Fill);

    scrollable(
        container(page)
            .width(Fill)
            .align_x(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .style(theme::thin_scrollable(p))
    .into()
}

fn view_game_card<'a>(p: Palette, g: &'a GameCardState) -> Element<'a, HomeMsg> {
    let accent = p.game_color(g.game_id);

    // Portrait poster (269x370 native ratio ~0.727) rendered at 96x132px so faces stay sharp and generous.
    let poster: Element<'a, HomeMsg> = if g.poster_path.is_file() {
        container(
            image(image::Handle::from_path(&g.poster_path))
                .width(Length::Fixed(96.0))
                .height(Length::Fixed(132.0))
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(96.0))
        .height(Length::Fixed(132.0))
        .clip(true)
        .style(theme::poster_frame_style(p, accent))
        .into()
    } else {
        container(
            text(g.short_name)
                .font(theme::FONT_BOLD)
                .size(20)
                .color(accent),
        )
        .width(Length::Fixed(96.0))
        .height(Length::Fixed(132.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::poster_frame_style(p, accent))
        .into()
    };

    let status_pill = if g.installed {
        container(
            row![
                Icon::Check.view(13.0, p.success),
                text(strings::fmt(
                    sh::STATUS_INSTALLED,
                    &[("version", &g.installed_version)],
                ))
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

    let action_area: Element<'a, HomeMsg> = if g.downloading {
        column![
            row![
                text(if g.progress_msg.is_empty() {
                    sh::DOWNLOADING_DEFAULT
                } else {
                    g.progress_msg.as_str()
                })
                .size(theme::TEXT_META)
                .color(p.text_secondary)
                .width(Fill),
                text(format!("{}%", g.progress_pct))
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_META)
                    .color(accent),
            ]
            .spacing(6),
            progress_bar(0.0..=100.0, g.progress_pct as f32).girth(8.0),
            row![
                space::horizontal(),
                button(text(sh::BTN_CANCEL_DOWNLOAD).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                    .padding([5, 12])
                    .on_press(HomeMsg::CancelDownloadGame(g.game_id.to_string()))
                    .style(theme::danger_btn(p)),
            ],
        ]
        .spacing(7)
        .into()
    } else {
        let dl_label = if !g.installed {
            sh::BTN_DOWNLOAD_DATA
        } else if g.has_update {
            sh::BTN_UPDATE_DATA
        } else {
            sh::BTN_REDOWNLOAD_DATA
        };

        let mut actions = row![
            button(
                row![
                    Icon::Translate.view(15.0, theme::hex(0x09, 0x0d, 0x14)),
                    text(sh::BTN_TRANSLATE_NOW).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 14])
            .on_press(HomeMsg::OpenGameTranslate(g.game_id.to_string()))
            .style(theme::primary_btn(p)),
            button(
                row![
                    Icon::Download.view(15.0, p.text_primary),
                    text(dl_label).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 13])
            .on_press(HomeMsg::StartDownloadGame(g.game_id.to_string()))
            .style(theme::subtle_btn(p)),
            space::horizontal(),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if g.installed {
            actions = actions.push(
                button(Icon::Trash.view(15.0, p.danger))
                    .padding([8, 9])
                    .on_press(HomeMsg::AskDeleteGame(g.game_id.to_string()))
                    .style(theme::ghost_btn(p, false)),
            );
        }

        actions.into()
    };

    let title_row = row![
        text(g.display_name)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_SECTION_TITLE)
            .color(p.text_primary),
        space::horizontal(),
        container(
            text(g.short_name)
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_META)
                .color(accent),
        )
        .padding([3, 9])
        .style(theme::pill_badge_style(
            p.bg_elevated,
            iced::Color { a: 0.5, ..accent },
            accent
        )),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let info_col = if g.downloading {
        column![title_row, meta_row, action_area]
            .spacing(8)
            .width(Fill)
    } else {
        column![title_row, meta_row, space::vertical(), action_area]
            .spacing(10)
            .width(Fill)
            .height(Length::Fixed(132.0))
    };

    container(
        row![poster, info_col]
            .spacing(16)
            .align_y(Alignment::Center),
    )
    .padding([16, 16])
    .width(FillPortion(1))
    .style(theme::card_style(p))
    .into()
}

fn view_growth_panel<'a>(
    p: Palette,
    stats: &'a BTreeMap<String, GameWikiStats>,
    loading: bool,
    selected_game: &'a str,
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
        })
        .width(Fill)
        .height(Length::Fixed(185.0));

        column![metrics_strip, chart_widget].spacing(14).into()
    } else if loading {
        container(
            text(sh::GROWTH_LOADING)
                .size(theme::TEXT_BODY)
                .color(p.text_secondary),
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

    container(column![header, metrics_and_chart].spacing(16))
        .padding([18, 20])
        .width(Fill)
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
        text(sh::RECENT_TITLE)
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
    if filtered.is_empty() {
        list_col = list_col.push(
            container(
                text(if recent_files.is_empty() {
                    sh::RECENT_EMPTY_DISK
                } else {
                    sh::RECENT_EMPTY_SEARCH
                })
                .size(theme::TEXT_BODY)
                .color(p.text_secondary),
            )
            .padding([20, 6]),
        );
    } else {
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
                            text(&rec.file_name)
                                .font(theme::FONT_MEDIUM)
                                .size(theme::TEXT_BODY)
                                .color(p.text_primary)
                                .width(Fill),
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
                    button(Icon::Edit.view(15.0, p.text_secondary))
                        .padding([7, 8])
                        .on_press(HomeMsg::StartRenameFile(
                            rec.path.clone(),
                            rec.file_name.clone(),
                        ))
                        .style(theme::ghost_btn(p, false)),
                    button(Icon::Trash.view(15.0, p.danger))
                        .padding([7, 8])
                        .on_press(HomeMsg::AskDeleteFile(
                            rec.path.clone(),
                            rec.file_name.clone(),
                        ))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(4)
                .align_y(Alignment::Center);
                list_col = list_col.push(item_row);
            }
        }
    }

    // Storage breakdown bar
    let total = storage.total_bytes.max(1) as f64;
    let db_p = ((storage.db_bytes as f64 / total) * 100.0).round() as u16;
    let tm_p = ((storage.text_map_bytes as f64 / total) * 100.0).round() as u16;
    let ca_p = ((storage.cache_bytes as f64 / total) * 100.0).round() as u16;

    let mut seg_bar = row![].height(Length::Fixed(8.0)).spacing(2);
    if db_p > 0 {
        seg_bar = seg_bar.push(
            container(space::horizontal())
                .width(FillPortion(db_p.max(1)))
                .height(Fill)
                .style(theme::pill_badge_style(p.accent, p.accent, p.accent)),
        );
    }
    if tm_p > 0 {
        seg_bar = seg_bar.push(
            container(space::horizontal())
                .width(FillPortion(tm_p.max(1)))
                .height(Fill)
                .style(theme::pill_badge_style(p.hsr, p.hsr, p.hsr)),
        );
    }
    if ca_p > 0 || (db_p == 0 && tm_p == 0) {
        seg_bar = seg_bar.push(
            container(space::horizontal())
                .width(FillPortion(ca_p.max(1)))
                .height(Fill)
                .style(theme::pill_badge_style(p.border_strong, p.border_strong, p.border_strong)),
        );
    }

    let db_sz = format_bytes(storage.db_bytes);
    let tm_sz = format_bytes(storage.text_map_bytes);
    let ca_sz = format_bytes(storage.cache_bytes);
    let tot_sz = format_bytes(storage.db_bytes + storage.text_map_bytes + storage.cache_bytes);
    let storage_footer = column![
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        row![
            text(strings::fmt(sh::STORAGE_DB, &[("size", &db_sz)]))
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.accent),
            text(strings::fmt(sh::STORAGE_TEXTMAP, &[("size", &tm_sz)]))
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.hsr),
            text(strings::fmt(sh::STORAGE_CACHE, &[("size", &ca_sz)]))
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
            space::horizontal(),
            text(strings::fmt(sh::STORAGE_TOTAL, &[("size", &tot_sz)]))
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_META)
                .color(p.text_primary),
        ]
        .spacing(16),
        seg_bar,
    ]
    .spacing(10);

    container(
        column![
            header,
            scrollable(list_col)
                .height(Length::Fixed(185.0))
                .style(theme::thin_scrollable(p)),
            storage_footer,
        ]
        .spacing(12),
    )
    .padding([18, 20])
    .width(Fill)
    .style(theme::card_style(p))
    .into()
}

fn view_calendar_panel<'a>(
    p: Palette,
    events: &'a [CalendarEventItem],
    loading: bool,
    year: i32,
    month: u32,
    selected_date: NaiveDate,
    filter_game: &'a str,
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
        button(Icon::ChevronLeft.view(16.0, p.text_secondary))
            .padding([6, 8])
            .on_press(HomeMsg::CalendarPrevMonth)
            .style(theme::ghost_btn(p, false)),
        button(text(sc::TODAY).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([6, 12])
            .on_press(HomeMsg::CalendarToday)
            .style(theme::subtle_btn(p)),
        button(Icon::ChevronRight.view(16.0, p.text_secondary))
            .padding([6, 8])
            .on_press(HomeMsg::CalendarNextMonth)
            .style(theme::ghost_btn(p, false)),
        button(Icon::Refresh.view(15.0, p.text_secondary))
            .padding([6, 8])
            .on_press(HomeMsg::RefreshCalendar)
            .style(theme::ghost_btn(p, false)),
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
    for lbl in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"] {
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

    // Build 6x7 monthly grid starting Monday
    let first_day = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(today);
    let offset_from_mon = first_day.weekday().num_days_from_monday() as i64;
    let grid_start = first_day - chrono::Duration::days(offset_from_mon);

    let mut grid_col = column![dow_row].spacing(5);
    for week in 0..6 {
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

            let mut dots = row![].spacing(4).align_y(Alignment::Center);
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

            let cell_body = column![
                text(format!("{}", day.day()))
                    .font(if is_sel || is_today { theme::FONT_BOLD } else { theme::FONT_MEDIUM })
                    .size(theme::TEXT_BODY),
                dots,
            ]
            .spacing(3)
            .align_x(Alignment::Center);

            week_row = week_row.push(
                button(
                    container(cell_body)
                        .width(Fill)
                        .height(Fill)
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center),
                )
                .width(FillPortion(1))
                .height(Length::Fixed(46.0))
                .padding(2)
                .on_press(HomeMsg::CalendarSelectDate(day))
                .style(theme::calendar_day_btn(p, in_month, is_today, is_sel)),
            );
        }
        grid_col = grid_col.push(week_row);
    }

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
            text(sh::CALENDAR_LOADING)
                .size(theme::TEXT_BODY)
                .color(p.text_secondary),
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
            let time_tag = if ev.time_formatted.is_empty() {
                ev.game_name.clone()
            } else {
                format!("{} · {}", ev.time_formatted, ev.game_name)
            };
            agenda_col = agenda_col.push(
                container(
                    column![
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
                        text(time_tag)
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_META)
                            .color(dot_col),
                        text(&ev.details)
                            .size(theme::TEXT_META)
                            .color(p.text_secondary),
                    ]
                    .spacing(4),
                )
                .padding([10, 12])
                .width(Fill)
                .style(theme::subpanel_style(p)),
            );
        }
    }

    container(
        column![
            header,
            filter_row,
            grid_col,
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
            agenda_header,
            scrollable(agenda_col)
                .height(Length::Fixed(160.0))
                .style(theme::thin_scrollable(p)),
        ]
        .spacing(12),
    )
    .padding([18, 20])
    .width(Fill)
    .style(theme::card_style(p))
    .into()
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
