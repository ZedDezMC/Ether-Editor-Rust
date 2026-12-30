use iced::widget::{
    button, column, container, row, scrollable, space, text, text_editor, text_input,
};
use iced::{Alignment, Element, Fill, Length};

use ether_core::database::PaginatedSearchResult;
use ether_core::session::LookupFlag;
use ether_core::strings::{self, common as sc, lookup as sl};

use crate::icons::Icon;
use crate::motion_box::{MotionBox, sliding_pill_bar};
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupTab {
    Database,
    Glossary,
    BulkPrompt,
}

#[derive(Debug, Clone)]
pub enum LookupMsg {
    SwitchTab(LookupTab),
    // Tab 1: SQLite DB Lookup + Sequential Lookup Flags
    DbQueryChanged(String),
    DbSearchSubmit,
    DbGameFilter(String),
    DbColumnFilter(String),
    DbToggleCaseSensitive,
    DbPrevPage,
    DbNextPage,
    CopyText(String),
    PinDbToGlossary { en: String, vi: String },
    FlagInputChanged(String),
    AddLookupFlag,
    SelectLookupFlag(usize),
    ToggleLookupFlagDone(usize),
    RemoveLookupFlag(usize),
    PrevLookupFlag,
    NextLookupFlag,
    // Tab 2: Priority Glossary CRUD
    GlossaryCategoryFilter(String),
    GlossarySearchChanged(String),
    GlossaryNewEnChanged(String),
    GlossaryNewViChanged(String),
    GlossaryNewCatChanged(String),
    GlossaryAddTerm,
    GlossaryRemoveTerm { category: String, source: String },
    // Tab 3: Bulk Prose Prompt
    BulkPromptTemplateAction(text_editor::Action),
    BulkResetTemplate,
    BulkGenerateAndCopy,
    BulkAiRun,
    BulkAiCancel,
    BulkPasteAction(text_editor::Action),
    BulkApplyPastedOutput,
    OpenHomeForDownload,
}

pub struct LookupDrawerProps<'a> {
    pub palette: Palette,
    pub active_tab: LookupTab,
    // DB
    pub db_query: &'a str,
    pub db_game: &'a str,
    pub db_column: &'a str,
    pub db_case_sensitive: bool,
    pub db_page: usize,
    pub db_result: &'a PaginatedSearchResult,
    pub game_db_available: bool,
    pub available_games: [bool; 3],
    // Flags
    pub flags: &'a [LookupFlag],
    pub active_flag_index: i32,
    pub flag_input: &'a str,
    // Glossary
    pub glossary_category: &'a str,
    pub glossary_search: &'a str,
    pub glossary_items: &'a [(String, String, String)], // (category, en, vi)
    pub glossary_new_en: &'a str,
    pub glossary_new_vi: &'a str,
    pub glossary_new_cat: &'a str,
    // Bulk Prompt
    pub prose_count: usize,
    pub bulk_prompt_template: &'a text_editor::Content,
    pub bulk_paste_output: &'a text_editor::Content,
    pub bulk_ai_running: bool,
    pub bulk_ai_progress: Option<(usize, usize)>,
    // Motion
    pub tab_pill_pos: f32,
    pub flag_pop: f32,
    pub glossary_pop: f32,
    pub reduced: bool,
}

pub fn view_lookup_drawer<'a>(props: LookupDrawerProps<'a>) -> Element<'a, LookupMsg> {
    let p = props.palette;

    let tbtn = |tab: LookupTab, lbl: &'static str| {
        button(
            container(text(lbl).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                .width(Fill)
                .align_x(Alignment::Center),
        )
        .width(iced::FillPortion(1))
        .padding([6, 6])
        .on_press(LookupMsg::SwitchTab(tab))
        .style(theme::pill_tab_btn(p, props.active_tab == tab))
    };

    let tabs_row = row![
        tbtn(LookupTab::Database, sl::TAB_DB),
        tbtn(LookupTab::Glossary, sl::TAB_GLOSSARY),
        tbtn(LookupTab::BulkPrompt, sl::TAB_BULK),
    ]
    .width(Fill)
    .align_y(Alignment::Center);

    let tabs = container(sliding_pill_bar(p, 3, props.tab_pill_pos, 7.0, tabs_row))
        .width(Fill)
        .height(Length::Fixed(34.0));

    let body: Element<'a, LookupMsg> = match props.active_tab {
        LookupTab::Database => view_db_tab(&props),
        LookupTab::Glossary => view_glossary_tab(&props),
        LookupTab::BulkPrompt => view_bulk_tab(&props),
    };

    container(
        column![
            container(tabs).padding([10, 12]),
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
            container(body).padding([12, 14]).height(Fill),
        ]
        .height(Fill),
    )
    .width(Length::Fixed(420.0))
    .height(Fill)
    .style(theme::rail_style(p))
    .into()
}

fn view_db_tab<'a>(props: &LookupDrawerProps<'a>) -> Element<'a, LookupMsg> {
    let p = props.palette;
    let total_pages = ((props.db_result.total_count.max(0) as usize).div_ceil(20)).max(1);

    let gbtn = |id: &'static str, lbl: &'static str| {
        let enabled = match id {
            "genshin" => props.available_games[0],
            "hsr" => props.available_games[1],
            "zzz" => props.available_games[2],
            _ => props.available_games.iter().any(|&v| v),
        };
        let active = props.db_game.eq_ignore_ascii_case(id);
        button(
            text(lbl)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(if enabled {
                    if active { p.accent } else { p.text_secondary }
                } else {
                    p.text_muted
                }),
        )
        .padding([5, 9])
        .on_press_maybe(enabled.then_some(LookupMsg::DbGameFilter(id.to_string())))
        .style(theme::segmented_tab_btn(p, active))
    };

    let cbtn = |id: &'static str, lbl: &'static str| {
        button(text(lbl).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([5, 9])
            .on_press(LookupMsg::DbColumnFilter(id.to_string()))
            .style(theme::segmented_tab_btn(
                p,
                props.db_column.eq_ignore_ascii_case(id),
            ))
    };

    let search_row = row![
        text_input(sl::DB_PLACEHOLDER, props.db_query)
            .on_input(LookupMsg::DbQueryChanged)
            .on_submit(LookupMsg::DbSearchSubmit)
            .padding([8, 11])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
        button(text("Aa").font(theme::FONT_SEMIBOLD).size(theme::TEXT_META))
            .padding([7, 9])
            .on_press(LookupMsg::DbToggleCaseSensitive)
            .style(theme::ghost_btn(p, props.db_case_sensitive)),
        button(Icon::Search.view(16.0, p.on_accent()))
            .padding([8, 11])
            .on_press(LookupMsg::DbSearchSubmit)
            .style(theme::primary_btn(p)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut game_row = row![].spacing(4);
    let installed_cnt = props.available_games.iter().filter(|&&v| v).count();
    if installed_cnt > 0 {
        if installed_cnt > 1 {
            game_row = game_row.push(gbtn("all", sc::ALL));
        }
        if props.available_games[0] {
            game_row = game_row.push(gbtn("genshin", sc::GAME_GENSHIN_SHORT));
        }
        if props.available_games[1] {
            game_row = game_row.push(gbtn("hsr", sc::GAME_HSR_SHORT));
        }
        if props.available_games[2] {
            game_row = game_row.push(gbtn("zzz", sc::GAME_ZZZ_SHORT));
        }
    }

    let mut filters = column![].spacing(5);
    if installed_cnt > 0 {
        filters = filters.push(game_row);
    }
    filters = filters.push(
        row![
            cbtn("All", sl::COL_ALL),
            cbtn("En", sl::COL_EN),
            cbtn("Vi", sl::COL_VI),
            cbtn("ID", sl::COL_ID),
        ]
        .spacing(4),
    );

    // Sequential Lookup Flags (1, 2, 3...)
    let fcnt = props.flags.len().to_string();
    let mut flags_col = column![
        row![
            Icon::Flag.view(14.0, p.warning),
            text(strings::fmt(sl::FLAGS_HEADER, &[("count", &fcnt)]))
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
            space::horizontal(),
            button(Icon::ChevronLeft.view(14.0, p.text_secondary))
                .padding([4, 7])
                .on_press_maybe((!props.flags.is_empty()).then_some(LookupMsg::PrevLookupFlag))
                .style(theme::ghost_btn(p, false)),
            button(Icon::ChevronRight.view(14.0, p.text_secondary))
                .padding([4, 7])
                .on_press_maybe((!props.flags.is_empty()).then_some(LookupMsg::NextLookupFlag))
                .style(theme::ghost_btn(p, false)),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
        row![
            text_input(sl::FLAGS_PLACEHOLDER, props.flag_input)
                .on_input(LookupMsg::FlagInputChanged)
                .on_submit(LookupMsg::AddLookupFlag)
                .padding([7, 10])
                .size(theme::TEXT_META)
                .style(theme::input_style(p)),
            button(Icon::Plus.view(14.0, p.text_primary))
                .padding([7, 10])
                .on_press(LookupMsg::AddLookupFlag)
                .style(theme::subtle_btn(p)),
        ]
        .spacing(6),
    ]
    .spacing(6);

    if !props.flags.is_empty() {
        let mut frow = row![].spacing(4);
        let last_idx = props.flags.len().saturating_sub(1);
        for (idx, fl) in props.flags.iter().enumerate() {
            let is_act = idx as i32 == props.active_flag_index;
            let col_c = if fl.is_done {
                p.success
            } else if is_act {
                p.accent
            } else {
                p.warning
            };
            let line_hint = if fl.lines.is_empty() {
                String::new()
            } else {
                format!(
                    " (L{})",
                    fl.lines
                        .iter()
                        .take(2)
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            };
            let chip: Element<'a, LookupMsg> = row![
                button(
                    text(format!("#{} {}{line_hint}", idx + 1, fl.phrase))
                        .size(10)
                        .color(col_c),
                )
                .padding([3, 7])
                .on_press(LookupMsg::SelectLookupFlag(idx))
                .style(theme::ghost_btn(p, is_act)),
                button(Icon::Check.view(10.0, if fl.is_done { p.success } else { p.text_muted }))
                    .padding([3, 4])
                    .on_press(LookupMsg::ToggleLookupFlagDone(idx))
                    .style(theme::ghost_btn(p, false)),
                button(Icon::Close.view(10.0, p.text_muted))
                    .padding([3, 4])
                    .on_press(LookupMsg::RemoveLookupFlag(idx))
                    .style(theme::ghost_btn(p, false)),
            ]
            .spacing(1)
            .into();

            if idx == last_idx && !props.reduced && (props.flag_pop - 1.0).abs() > 0.002 {
                frow = frow.push(
                    MotionBox::new(chip)
                        .scale(0.86 + 0.14 * props.flag_pop)
                        .offset(0.0, (1.0 - props.flag_pop) * -6.0),
                );
            } else {
                frow = frow.push(chip);
            }
        }
        flags_col = flags_col.push(
            scrollable(frow)
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::new().width(3).scroller_width(3),
                ))
                .style(theme::thin_scrollable(p)),
        );
    }

    // Results list
    let mut res_list = column![].spacing(7);
    if props.db_result.items.is_empty() {
        res_list = res_list.push(
            text(if props.db_query.trim().is_empty() {
                sl::DB_EMPTY_IDLE
            } else {
                sl::DB_EMPTY_NO_MATCH
            })
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary),
        );
    } else {
        for rec in &props.db_result.items {
            let primary_en = if !rec.name_en.is_empty() {
                &rec.name_en
            } else {
                &rec.description_en
            };
            let primary_vi = if !rec.name_vi.is_empty() {
                &rec.name_vi
            } else {
                &rec.description_vi
            };
            let gcol = p.game_color(&rec.game_id);

            let mut item_col = column![
                row![
                    container(text(rec.game_id.to_uppercase()).font(theme::FONT_SEMIBOLD).size(12).color(gcol))
                        .padding([2, 6])
                        .style(theme::pill_badge_style(p.bg_elevated, gcol, gcol)),
                    text(format!("#{}", rec.item_id)).size(theme::TEXT_META).color(p.text_muted),
                    space::horizontal(),
                    button(
                        row![Icon::Copy.view(13.0, p.text_secondary), text(sl::BTN_COPY_VI).size(theme::TEXT_META)]
                            .spacing(4)
                            .align_y(Alignment::Center),
                    )
                    .padding([3, 7])
                    .on_press(LookupMsg::CopyText(primary_vi.clone()))
                    .style(theme::ghost_btn(p, false)),
                    button(text(sl::BTN_PIN_GLOSSARY).size(theme::TEXT_META))
                        .padding([3, 7])
                        .on_press(LookupMsg::PinDbToGlossary {
                            en: primary_en.clone(),
                            vi: primary_vi.clone(),
                        })
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
                text(primary_en).size(theme::TEXT_META).color(p.text_secondary),
                text(primary_vi).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL).color(p.text_primary),
            ]
            .spacing(4);

            if !rec.description_vi.is_empty() && rec.description_vi != *primary_vi {
                item_col = item_col.push(
                    text(&rec.description_vi)
                        .size(11)
                        .color(p.text_muted),
                );
            }

            res_list = res_list.push(
                container(item_col)
                    .padding([9, 10])
                    .width(Fill)
                    .style(theme::subpanel_style(p)),
            );
        }
    }

    let tot_s = props.db_result.total_count.to_string();
    let pg_s = props.db_page.to_string();
    let tpg_s = total_pages.to_string();
    let pager = row![
        text(strings::fmt(
            sl::PAGER_SUMMARY,
            &[("total", &tot_s), ("page", &pg_s), ("pages", &tpg_s)],
        ))
        .size(theme::TEXT_META)
        .color(p.text_secondary),
        space::horizontal(),
        button(Icon::ChevronLeft.view(15.0, p.text_secondary))
            .padding([5, 9])
            .on_press_maybe((props.db_page > 1).then_some(LookupMsg::DbPrevPage))
            .style(theme::ghost_btn(p, false)),
        button(Icon::ChevronRight.view(15.0, p.text_secondary))
            .padding([5, 9])
            .on_press_maybe((props.db_page < total_pages).then_some(LookupMsg::DbNextPage))
            .style(theme::ghost_btn(p, false)),
    ]
    .align_y(Alignment::Center);

    let mut out_col = column![search_row, filters].spacing(8).height(Fill);
    if !props.game_db_available {
        out_col = out_col.push(
            container(
                row![
                    Icon::Alert.view(14.0, p.warning),
                    text(sl::BANNER_MISSING_DB)
                        .size(theme::TEXT_META)
                        .color(p.text_primary)
                        .width(Fill),
                    button(text(sl::BTN_DOWNLOAD_DATA).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                        .padding([3, 9])
                        .on_press(LookupMsg::OpenHomeForDownload)
                        .style(theme::subtle_btn(p)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([6, 10])
            .style(move |_| container::Style {
                background: Some(p.warning_soft.into()),
                ..Default::default()
            }),
        );
    }
    out_col
        .push(
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
        )
        .push(flags_col)
        .push(
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
        )
        .push(
            scrollable(res_list)
                .height(Fill)
                .direction(theme::thin_v_scroll())
                .style(theme::thin_scrollable(p)),
        )
        .push(pager)
        .into()
}

fn view_glossary_tab<'a>(props: &LookupDrawerProps<'a>) -> Element<'a, LookupMsg> {
    let p = props.palette;

    let cbtn = |id: &'static str, lbl: &'static str| {
        button(text(lbl).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([5, 9])
            .on_press(LookupMsg::GlossaryCategoryFilter(id.to_string()))
            .style(theme::segmented_tab_btn(
                p,
                props.glossary_category.eq_ignore_ascii_case(id),
            ))
    };

    let cat_row = row![
        cbtn("all", sc::ALL),
        cbtn("global", sl::GLOSSARY_CAT_GLOBAL),
        cbtn("hsr", sc::GAME_HSR_SHORT),
        cbtn("genshin", sc::GAME_GI_BADGE),
        cbtn("zzz", sc::GAME_ZZZ_SHORT),
    ]
    .spacing(5);

    let add_form = container(
        column![
            text(sl::GLOSSARY_FORM_TITLE)
                .font(theme::FONT_MEDIUM)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
            text_input(sl::GLOSSARY_EN_PLACEHOLDER, props.glossary_new_en)
                .on_input(LookupMsg::GlossaryNewEnChanged)
                .padding([7, 10])
                .size(theme::TEXT_CONTROL)
                .style(theme::input_style(p)),
            text_input(sl::GLOSSARY_VI_PLACEHOLDER, props.glossary_new_vi)
                .on_input(LookupMsg::GlossaryNewViChanged)
                .on_submit(LookupMsg::GlossaryAddTerm)
                .padding([7, 10])
                .size(theme::TEXT_CONTROL)
                .style(theme::input_style(p)),
            row![
                text(sl::GLOSSARY_GROUP_LABEL).size(theme::TEXT_META).color(p.text_secondary),
                button(text(props.glossary_new_cat).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                    .padding([5, 10])
                    .on_press(LookupMsg::GlossaryNewCatChanged(
                        match props.glossary_new_cat {
                            "global" => "hsr",
                            "hsr" => "genshin",
                            "genshin" => "zzz",
                            _ => "global",
                        }
                        .to_string()
                    ))
                    .style(theme::subtle_btn(p)),
                space::horizontal(),
                button(text(sl::GLOSSARY_BTN_ADD_SAVE).font(theme::FONT_SEMIBOLD).size(theme::TEXT_META))
                    .padding([6, 13])
                    .on_press(LookupMsg::GlossaryAddTerm)
                    .style(theme::primary_btn(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(7),
    )
    .padding([11, 12])
    .width(Fill)
    .style(theme::subpanel_style(p));

    let search = text_input(sl::GLOSSARY_FILTER_PLACEHOLDER, props.glossary_search)
        .on_input(LookupMsg::GlossarySearchChanged)
        .padding([7, 10])
        .size(theme::TEXT_CONTROL)
        .style(theme::input_style(p));

    let mut list = column![].spacing(6);
    if props.glossary_items.is_empty() {
        list = list.push(text(sl::GLOSSARY_EMPTY).size(theme::TEXT_CONTROL).color(p.text_secondary));
    } else {
        for (idx, (cat, en, vi)) in props.glossary_items.iter().enumerate() {
            let card: Element<'a, LookupMsg> = container(
                row![
                    column![
                        row![
                            text(cat.to_uppercase()).font(theme::FONT_SEMIBOLD).size(12).color(p.accent),
                            text(en).size(theme::TEXT_META).color(p.text_secondary),
                        ]
                        .spacing(6),
                        text(vi).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL).color(p.text_primary),
                    ]
                    .spacing(3)
                    .width(Fill),
                    button(Icon::Copy.view(14.0, p.text_secondary))
                        .padding(5)
                        .on_press(LookupMsg::CopyText(vi.clone()))
                        .style(theme::ghost_btn(p, false)),
                    button(Icon::Trash.view(14.0, p.danger))
                        .padding(5)
                        .on_press(LookupMsg::GlossaryRemoveTerm {
                            category: cat.clone(),
                            source: en.clone(),
                        })
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding([8, 10])
            .width(Fill)
            .style(theme::subpanel_style(p))
            .into();

            if idx == 0 && !props.reduced && (props.glossary_pop - 1.0).abs() > 0.002 {
                list = list.push(
                    MotionBox::new(card)
                        .scale(0.92 + 0.08 * props.glossary_pop)
                        .offset(0.0, (1.0 - props.glossary_pop) * -8.0),
                );
            } else {
                list = list.push(card);
            }
        }
    }

    column![
        cat_row,
        add_form,
        search,
        scrollable(list)
            .height(Fill)
            .direction(theme::thin_v_scroll())
            .style(theme::thin_scrollable(p)),
    ]
    .spacing(9)
    .height(Fill)
    .into()
}

fn view_bulk_tab<'a>(props: &LookupDrawerProps<'a>) -> Element<'a, LookupMsg> {
    let p = props.palette;
    let pcnt = props.prose_count.to_string();
    let ai_action: Element<'a, LookupMsg> = if props.bulk_ai_running {
        let (cur, total) = props.bulk_ai_progress.unwrap_or((1, 1));
        let cs = cur.to_string();
        let ts = total.to_string();
        row![
            container(
                text(strings::fmt(sl::BULK_AI_PROGRESS, &[("cur", &cs), ("total", &ts)]))
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .color(p.accent),
            )
            .width(Fill)
            .padding([8, 10])
            .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
            button(
                text(sl::BULK_AI_BTN_CANCEL)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META),
            )
            .padding([8, 12])
            .on_press(LookupMsg::BulkAiCancel)
            .style(theme::danger_btn(p)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        button(
            row![
                Icon::Sparkles.view(15.0, p.on_accent()),
                text(strings::fmt(sl::BULK_AI_BTN_RUN, &[("count", &pcnt)]))
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([9, 13])
        .on_press(LookupMsg::BulkAiRun)
        .style(theme::primary_btn(p))
        .into()
    };

    column![
        row![
            text(sl::BULK_TEMPLATE_TITLE).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL).color(p.text_primary),
            space::horizontal(),
            button(text(sc::DEFAULT_LABEL).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                .padding([4, 9])
                .on_press(LookupMsg::BulkResetTemplate)
                .style(theme::ghost_btn(p, false)),
        ]
        .align_y(Alignment::Center),
        text_editor(props.bulk_prompt_template)
            .on_action(LookupMsg::BulkPromptTemplateAction)
            .height(Length::Fixed(140.0))
            .padding([8, 10])
            .size(theme::TEXT_META)
            .style(theme::text_editor_style(p)),
        ai_action,
        container(
            row![
                Icon::Alert.view(13.0, p.warning),
                text(ether_core::strings::core_ai::ACCURACY_WARNING)
                    .size(theme::TEXT_META)
                    .color(p.warning),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .width(Fill)
        .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
        button(
            row![
                Icon::Copy.view(15.0, p.text_primary),
                text(strings::fmt(sl::BULK_BTN_COPY_PROMPT, &[("count", &pcnt)]))
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([8, 13])
        .on_press(LookupMsg::BulkGenerateAndCopy)
        .style(theme::subtle_btn(p)),
        container(space::vertical().height(1))
            .width(Fill)
            .style(theme::divider_style(p)),
        text(sl::BULK_PASTE_TITLE).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL).color(p.text_primary),
        text_editor(props.bulk_paste_output)
            .placeholder(sl::BULK_PASTE_PLACEHOLDER)
            .on_action(LookupMsg::BulkPasteAction)
            .height(Fill)
            .padding([8, 10])
            .size(theme::TEXT_CONTROL)
            .style(theme::text_editor_style(p)),
        button(
            row![
                Icon::Check.view(15.0, p.text_primary),
                text(sl::BULK_BTN_APPLY_PASTE).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([9, 13])
        .on_press(LookupMsg::BulkApplyPastedOutput)
        .style(theme::subtle_btn(p)),
    ]
    .spacing(8)
    .height(Fill)
    .into()
}
