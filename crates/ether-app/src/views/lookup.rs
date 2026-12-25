use iced::widget::{
    button, column, container, row, scrollable, space, text, text_editor, text_input,
};
use iced::{Alignment, Element, Fill, Length};

use ether_core::database::PaginatedSearchResult;
use ether_core::session::LookupFlag;

use crate::icons::Icon;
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
    CloseDrawer,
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
    BulkPasteAction(text_editor::Action),
    BulkApplyPastedOutput,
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
}

pub fn view_lookup_drawer<'a>(props: LookupDrawerProps<'a>) -> Element<'a, LookupMsg> {
    let p = props.palette;

    let tbtn = |tab: LookupTab, lbl: &'static str| {
        button(text(lbl).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([6, 11])
            .on_press(LookupMsg::SwitchTab(tab))
            .style(theme::segmented_tab_btn(p, props.active_tab == tab))
    };

    let header = row![
        tbtn(LookupTab::Database, "Tra CSDL"),
        tbtn(LookupTab::Glossary, "Từ điển"),
        tbtn(LookupTab::BulkPrompt, "Gom cụm"),
        space::horizontal(),
        button(Icon::Close.view(15.0, p.text_secondary))
            .padding(6)
            .on_press(LookupMsg::CloseDrawer)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let body: Element<'a, LookupMsg> = match props.active_tab {
        LookupTab::Database => view_db_tab(&props),
        LookupTab::Glossary => view_glossary_tab(&props),
        LookupTab::BulkPrompt => view_bulk_tab(&props),
    };

    container(
        column![
            container(header).padding([10, 12]),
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
        button(text(lbl).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([5, 9])
            .on_press(LookupMsg::DbGameFilter(id.to_string()))
            .style(theme::segmented_tab_btn(
                p,
                props.db_game.eq_ignore_ascii_case(id),
            ))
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
        text_input("Tra cứu CSDL SQLite...", props.db_query)
            .on_input(LookupMsg::DbQueryChanged)
            .on_submit(LookupMsg::DbSearchSubmit)
            .padding([8, 11])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
        button(text("Aa").font(theme::FONT_SEMIBOLD).size(theme::TEXT_META))
            .padding([7, 9])
            .on_press(LookupMsg::DbToggleCaseSensitive)
            .style(theme::ghost_btn(p, props.db_case_sensitive)),
        button(Icon::Search.view(16.0, theme::hex(0x09, 0x0d, 0x14)))
            .padding([8, 11])
            .on_press(LookupMsg::DbSearchSubmit)
            .style(theme::primary_btn(p)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let filters = column![
        row![
            gbtn("all", "Tất cả"),
            gbtn("genshin", "Genshin"),
            gbtn("hsr", "HSR"),
            gbtn("zzz", "ZZZ"),
        ]
        .spacing(4),
        row![
            cbtn("All", "Mọi cột"),
            cbtn("En", "Tiếng Anh"),
            cbtn("Vi", "Tiếng Việt"),
            cbtn("ID", "Item ID"),
        ]
        .spacing(4),
    ]
    .spacing(5);

    // Sequential Lookup Flags (1, 2, 3...)
    let mut flags_col = column![
        row![
            Icon::Flag.view(14.0, p.warning),
            text(format!("Cờ tra cứu tuần tự ({})", props.flags.len()))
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
            text_input("Ghim cụm từ cần tra...", props.flag_input)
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
            frow = frow.push(
                row![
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
                .spacing(1),
            );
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
                "Nhập thuật ngữ hoặc chọn cờ tra cứu để tìm trong db/bot_data.db."
            } else {
                "Không tìm thấy kết quả khớp trong CSDL ngoại tuyến."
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
                    container(text(rec.game_id.to_uppercase()).size(9).color(gcol))
                        .padding([1, 5])
                        .style(theme::pill_badge_style(p.bg_elevated, gcol, gcol)),
                    text(format!("#{}", rec.item_id)).size(10).color(p.text_muted),
                    space::horizontal(),
                    button(
                        row![Icon::Copy.view(11.0, p.text_secondary), text("Chép VI").size(10)]
                            .spacing(3)
                            .align_y(Alignment::Center),
                    )
                    .padding([2, 6])
                    .on_press(LookupMsg::CopyText(primary_vi.clone()))
                    .style(theme::ghost_btn(p, false)),
                    button(text("+ Từ điển").size(10))
                        .padding([2, 6])
                        .on_press(LookupMsg::PinDbToGlossary {
                            en: primary_en.clone(),
                            vi: primary_vi.clone(),
                        })
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
                text(primary_en).size(11).color(p.text_secondary),
                text(primary_vi).size(12).color(p.text_primary),
            ]
            .spacing(3);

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

    let pager = row![
        text(format!(
            "{} kết quả · Trang {}/{total_pages}",
            props.db_result.total_count, props.db_page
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

    column![
        search_row,
        filters,
        container(space::vertical().height(1))
            .width(Fill)
            .style(theme::divider_style(p)),
        flags_col,
        container(space::vertical().height(1))
            .width(Fill)
            .style(theme::divider_style(p)),
        scrollable(res_list)
            .height(Fill)
            .style(theme::thin_scrollable(p)),
        pager,
    ]
    .spacing(8)
    .height(Fill)
    .into()
}

fn view_glossary_tab<'a>(props: &LookupDrawerProps<'a>) -> Element<'a, LookupMsg> {
    let p = props.palette;

    let cbtn = |id: &'static str, lbl: &'static str| {
        button(text(lbl).size(10))
            .padding([3, 7])
            .on_press(LookupMsg::GlossaryCategoryFilter(id.to_string()))
            .style(theme::segmented_tab_btn(
                p,
                props.glossary_category.eq_ignore_ascii_case(id),
            ))
    };

    let cat_row = row![
        cbtn("all", "Tất cả"),
        cbtn("global", "Chung"),
        cbtn("hsr", "HSR"),
        cbtn("genshin", "GI"),
        cbtn("zzz", "ZZZ"),
    ]
    .spacing(4);

    let add_form = container(
        column![
            text("Thêm thuật ngữ ưu tiên (lưu priority_glossary.json)")
                .size(11)
                .color(p.text_secondary),
            text_input("Thuật ngữ nguồn (EN)...", props.glossary_new_en)
                .on_input(LookupMsg::GlossaryNewEnChanged)
                .padding([5, 8])
                .size(12)
                .style(theme::input_style(p)),
            text_input("Bản dịch chuẩn (VI)...", props.glossary_new_vi)
                .on_input(LookupMsg::GlossaryNewViChanged)
                .on_submit(LookupMsg::GlossaryAddTerm)
                .padding([5, 8])
                .size(12)
                .style(theme::input_style(p)),
            row![
                text("Nhóm:").size(11).color(p.text_muted),
                button(text(props.glossary_new_cat).size(11))
                    .padding([4, 8])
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
                button(text("Thêm & Lưu").size(11))
                    .padding([5, 11])
                    .on_press(LookupMsg::GlossaryAddTerm)
                    .style(theme::primary_btn(p)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(6),
    )
    .padding([10, 11])
    .width(Fill)
    .style(theme::subpanel_style(p));

    let search = text_input("Lọc từ điển...", props.glossary_search)
        .on_input(LookupMsg::GlossarySearchChanged)
        .padding([6, 9])
        .size(12)
        .style(theme::input_style(p));

    let mut list = column![].spacing(5);
    if props.glossary_items.is_empty() {
        list = list.push(text("Chưa có thuật ngữ khớp bộ lọc.").size(12).color(p.text_muted));
    } else {
        for (cat, en, vi) in props.glossary_items {
            list = list.push(
                container(
                    row![
                        column![
                            row![
                                text(cat.to_uppercase()).size(9).color(p.accent),
                                text(en).size(11).color(p.text_secondary),
                            ]
                            .spacing(6),
                            text(vi).size(12).color(p.text_primary),
                        ]
                        .spacing(2)
                        .width(Fill),
                        button(Icon::Copy.view(11.0, p.text_secondary))
                            .padding(4)
                            .on_press(LookupMsg::CopyText(vi.clone()))
                            .style(theme::ghost_btn(p, false)),
                        button(Icon::Trash.view(11.0, p.danger))
                            .padding(4)
                            .on_press(LookupMsg::GlossaryRemoveTerm {
                                category: cat.clone(),
                                source: en.clone(),
                            })
                            .style(theme::ghost_btn(p, false)),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding([7, 9])
                .width(Fill)
                .style(theme::subpanel_style(p)),
            );
        }
    }

    column![
        cat_row,
        add_form,
        search,
        scrollable(list).height(Fill).style(theme::thin_scrollable(p)),
    ]
    .spacing(8)
    .height(Fill)
    .into()
}

fn view_bulk_tab<'a>(props: &LookupDrawerProps<'a>) -> Element<'a, LookupMsg> {
    let p = props.palette;

    column![
        row![
            text("Mẫu Prompt hệ thống").size(12).color(p.text_primary),
            space::horizontal(),
            button(text("Mặc định").size(10))
                .padding([3, 8])
                .on_press(LookupMsg::BulkResetTemplate)
                .style(theme::ghost_btn(p, false)),
        ]
        .align_y(Alignment::Center),
        text_editor(props.bulk_prompt_template)
            .on_action(LookupMsg::BulkPromptTemplateAction)
            .height(Length::Fixed(130.0))
            .padding([7, 9])
            .size(11)
            .style(theme::text_editor_style(p)),
        button(
            row![
                Icon::Copy.view(13.0, theme::hex(0x09, 0x0d, 0x14)),
                text(format!("Tạo & Sao chép Prompt ({} đoạn Prose)", props.prose_count)).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([8, 12])
        .on_press(LookupMsg::BulkGenerateAndCopy)
        .style(theme::primary_btn(p)),
        container(space::vertical().height(1))
            .width(Fill)
            .style(theme::divider_style(p)),
        text("Dán kết quả dịch từ LLM ngoài ([1] ..., [2] ...)").size(12).color(p.text_primary),
        text_editor(props.bulk_paste_output)
            .placeholder("[1] Bản dịch dòng 1...\n[2] Bản dịch dòng 2...")
            .on_action(LookupMsg::BulkPasteAction)
            .height(Fill)
            .padding([7, 9])
            .size(12)
            .style(theme::text_editor_style(p)),
        button(
            row![
                Icon::Check.view(13.0, p.text_primary),
                text("Điền kết quả vào các thẻ Prose").size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([8, 12])
        .on_press(LookupMsg::BulkApplyPastedOutput)
        .style(theme::subtle_btn(p)),
    ]
    .spacing(8)
    .height(Fill)
    .into()
}
