use iced::widget::{
    button, column, container, mouse_area, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Fill, FillPortion, Length};

use ether_core::assistant::AssistantScan;

use crate::icons::Icon;
use crate::theme::{self, Palette, parse_hex_color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssistantTab {
    Auto,
    Interwiki,
    Prose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoBlock {
    Wikilinks,
    Infobox,
    Templates,
    AutoRules,
}

#[derive(Debug, Clone)]
pub struct DraggingPill {
    pub en: String,
    pub vi: String,
    pub word_count: usize,
}

#[derive(Debug, Clone)]
pub enum AssistantMsg {
    SwitchTab(AssistantTab),
    Rescan,
    ToggleDrawer,
    ToggleBlock(AutoBlock),
    ToggleRefsSection,
    // Edits
    WikilinkDraftChanged(usize, String),
    InfoboxDraftChanged(usize, String),
    TemplateDraftChanged(usize, String),
    AutoRuleDraftChanged(usize, String),
    InterwikiToggle(usize),
    InterwikiTitleChanged(usize, String),
    InterwikiNewLangChanged(String),
    InterwikiNewTitleChanged(String),
    InterwikiAdd,
    RefDraftChanged(usize, String),
    ProseDraftChanged(usize, String),
    // Apply & Revert per block or global
    ApplyWikilinks,
    RevertWikilinks,
    ApplyInfobox,
    RevertInfobox,
    ApplyTemplates,
    RevertTemplates,
    ApplyAutoRules,
    RevertAutoRules,
    ApplyInterwiki,
    RevertInterwiki,
    ApplyRefs,
    RevertRefs,
    ApplyProse,
    RevertProse,
    ApplyAll,
    RevertAll,
    // Pure-Iced Drag-and-Drop Wikilink Pill + Click Insert (1..=15 words)
    StartDragPill { en: String, vi: String },
    DropPillOnProse(usize),
    QuickInsertPill { prose_idx: usize, en: String, vi: String },
    CancelDragPill,
    AdjustDragWordCount(isize),
    // Lookup bridge
    LookupTerm(String),
    PinLookupFlag(String),
}

pub struct AssistantViewProps<'a> {
    pub palette: Palette,
    pub active_tab: AssistantTab,
    pub scan: &'a AssistantScan,
    pub drawer_open: bool,
    pub open_wikilinks: bool,
    pub open_infobox: bool,
    pub open_templates: bool,
    pub open_auto_rules: bool,
    pub open_refs: bool,
    pub has_backup_wikilink: bool,
    pub has_backup_infobox: bool,
    pub has_backup_template: bool,
    pub has_backup_auto: bool,
    pub has_backup_interwiki: bool,
    pub has_backup_ref: bool,
    pub has_backup_prose: bool,
    pub has_backup_global: bool,
    pub new_iw_lang: &'a str,
    pub new_iw_title: &'a str,
    pub dragging_pill: Option<&'a DraggingPill>,
}

pub fn view_assistant<'a>(props: AssistantViewProps<'a>) -> Element<'a, AssistantMsg> {
    let p = props.palette;

    let auto_total = props.scan.wikilinks.len()
        + props.scan.infobox.len()
        + props.scan.templates.len()
        + props.scan.auto_rules.len();
    let iw_total = props.scan.interwiki.len();
    let prose_total = props.scan.prose.len() + props.scan.refs.len();

    let tab_btn = |tab: AssistantTab, label: String| {
        let active = props.active_tab == tab;
        button(text(label).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
            .padding([7, 13])
            .on_press(AssistantMsg::SwitchTab(tab))
            .style(theme::segmented_tab_btn(p, active))
    };

    let mut header = row![
        Icon::Sparkles.view(17.0, p.accent),
        tab_btn(AssistantTab::Auto, format!("Tự động ({auto_total})")),
        tab_btn(AssistantTab::Interwiki, format!("Interwiki ({iw_total})")),
        tab_btn(
            AssistantTab::Prose,
            format!("Văn bản thường ({prose_total})"),
        ),
        space::horizontal(),
        button(
            row![
                Icon::Refresh.view(15.0, p.text_secondary),
                text("Quét lại").font(theme::FONT_MEDIUM).size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .on_press(AssistantMsg::Rescan)
        .style(theme::subtle_btn(p)),
        button(
            row![
                Icon::Check.view(15.0, theme::hex(0x09, 0x0d, 0x14)),
                text("Áp dụng tất cả").font(theme::FONT_SEMIBOLD).size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 13])
        .on_press(AssistantMsg::ApplyAll)
        .style(theme::primary_btn(p)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if props.has_backup_global {
        header = header.push(
            button(text("Hoàn tác tất cả").font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                .padding([7, 12])
                .on_press(AssistantMsg::RevertAll)
                .style(theme::subtle_btn(p)),
        );
    }

    header = header.push(
        button(
            row![
                Icon::Book.view(15.0, if props.drawer_open { p.accent } else { p.text_secondary }),
                text("Tra cứu").font(theme::FONT_MEDIUM).size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .on_press(AssistantMsg::ToggleDrawer)
        .style(theme::ghost_btn(p, props.drawer_open)),
    );

    let header_bar = container(header)
        .width(Fill)
        .padding([8, 14])
        .style(theme::chrome_bar_style(p));

    let body: Element<'a, AssistantMsg> = match props.active_tab {
        AssistantTab::Auto => view_auto_tab(&props),
        AssistantTab::Interwiki => view_interwiki_tab(&props),
        AssistantTab::Prose => view_prose_tab(&props),
    };

    column![
        header_bar,
        scrollable(container(body).padding([14, 16]).width(Fill))
            .width(Fill)
            .height(Fill)
            .style(theme::thin_scrollable(p)),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn view_auto_tab<'a>(props: &AssistantViewProps<'a>) -> Element<'a, AssistantMsg> {
    let p = props.palette;
    let scan = props.scan;

    let mut col = column![].spacing(14);

    // 1. Wikilinks Block
    let wl_manual = scan
        .wikilinks
        .iter()
        .filter(|w| !w.matched_db && w.draft_vi.trim().is_empty())
        .count();
    let wl_matched = scan.wikilinks.len() - wl_manual;
    col = col.push(collapsible_block(
        p,
        format!("Wikilinks ({}) · Cần nhập tay: {wl_manual} · Đã khớp: {wl_matched}", scan.wikilinks.len()),
        props.open_wikilinks,
        AssistantMsg::ToggleBlock(AutoBlock::Wikilinks),
        AssistantMsg::ApplyWikilinks,
        props.has_backup_wikilink.then_some(AssistantMsg::RevertWikilinks),
        view_wikilinks_content(p, scan),
    ));

    // 2. Infobox Block
    let ib_manual = scan
        .infobox
        .iter()
        .filter(|i| !i.matched_db && i.draft_vi.trim().is_empty())
        .count();
    let ib_matched = scan.infobox.len() - ib_manual;
    col = col.push(collapsible_block(
        p,
        format!("Tham số Infobox ({}) · Cần nhập tay: {ib_manual} · Đã khớp: {ib_matched}", scan.infobox.len()),
        props.open_infobox,
        AssistantMsg::ToggleBlock(AutoBlock::Infobox),
        AssistantMsg::ApplyInfobox,
        props.has_backup_infobox.then_some(AssistantMsg::RevertInfobox),
        view_infobox_content(p, scan),
    ));

    // 3. Templates Block (5-column table)
    let tp_manual = scan
        .templates
        .iter()
        .filter(|t| !t.matched_db && t.draft_vi.trim().is_empty())
        .count();
    let tp_matched = scan.templates.len() - tp_manual;
    col = col.push(collapsible_block(
        p,
        format!("Bản mẫu Templates ({}) · Cần nhập tay: {tp_manual} · Đã khớp: {tp_matched}", scan.templates.len()),
        props.open_templates,
        AssistantMsg::ToggleBlock(AutoBlock::Templates),
        AssistantMsg::ApplyTemplates,
        props.has_backup_template.then_some(AssistantMsg::RevertTemplates),
        view_templates_table(p, scan),
    ));

    // 4. Auto Rules Block
    let ar_manual = scan
        .auto_rules
        .iter()
        .filter(|a| !a.matched_db && a.draft_vi.trim().is_empty())
        .count();
    let ar_matched = scan.auto_rules.len() - ar_manual;
    col = col.push(collapsible_block(
        p,
        format!("Quy tắc tự động ({}) · Cần nhập tay: {ar_manual} · Đã khớp: {ar_matched}", scan.auto_rules.len()),
        props.open_auto_rules,
        AssistantMsg::ToggleBlock(AutoBlock::AutoRules),
        AssistantMsg::ApplyAutoRules,
        props.has_backup_auto.then_some(AssistantMsg::RevertAutoRules),
        view_auto_rules_content(p, scan),
    ));

    col.into()
}

fn collapsible_block<'a>(
    p: Palette,
    title: String,
    is_open: bool,
    on_toggle: AssistantMsg,
    on_apply: AssistantMsg,
    on_revert: Option<AssistantMsg>,
    body: Element<'a, AssistantMsg>,
) -> Element<'a, AssistantMsg> {
    let mut header = row![
        button(
            row![
                text(if is_open { "▾" } else { "▸" }).size(14).color(p.accent),
                text(title).font(theme::FONT_SEMIBOLD).size(theme::TEXT_BODY).color(p.text_primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([5, 7])
        .on_press(on_toggle)
        .style(theme::ghost_btn(p, false)),
        space::horizontal(),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if let Some(rev) = on_revert {
        header = header.push(
            button(text("Hoàn tác").font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                .padding([6, 11])
                .on_press(rev)
                .style(theme::subtle_btn(p)),
        );
    }

    header = header.push(
        button(text("Áp dụng khối").font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([6, 12])
            .on_press(on_apply)
            .style(theme::subtle_btn(p)),
    );

    let mut card = column![header].spacing(10);
    if is_open {
        card = card.push(
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
        );
        card = card.push(body);
    }

    container(card)
        .padding([12, 14])
        .width(Fill)
        .style(theme::card_style(p))
        .into()
}

fn view_wikilinks_content<'a>(p: Palette, scan: &'a AssistantScan) -> Element<'a, AssistantMsg> {
    if scan.wikilinks.is_empty() {
        return text("Không phát hiện [[Wikilink]] nào trong bài.")
            .size(12)
            .color(p.text_muted)
            .into();
    }

    // Split into manual-needed first, then matched DB
    let mut col = column![].spacing(6);
    for (group_title, is_manual) in [("Cần nhập tay", true), ("Đã khớp CSDL / Từ điển", false)] {
        let items: Vec<(usize, &ether_core::assistant::WikilinkEntry)> = scan
            .wikilinks
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                let needs = !w.matched_db && w.draft_vi.trim().is_empty();
                needs == is_manual
            })
            .collect();
        if items.is_empty() {
            continue;
        }
        col = col.push(
            text(format!("{group_title} ({})", items.len()))
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_META)
                .color(if is_manual { p.warning } else { p.success }),
        );
        for (idx, w) in items {
            let status_col = if w.applied {
                p.success
            } else if w.matched_db {
                p.accent
            } else {
                p.warning
            };
            col = col.push(
                row![
                    container(text(format!("×{}", w.occurrences)).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(status_col))
                        .padding([3, 8])
                        .style(theme::pill_badge_style(p.bg_elevated, p.border, status_col)),
                    text(&w.target)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_primary)
                        .width(FillPortion(4)),
                    text_input("Nhập tên tiếng Việt...", &w.draft_vi)
                        .on_input(move |v| AssistantMsg::WikilinkDraftChanged(idx, v))
                        .width(FillPortion(5))
                        .padding([7, 11])
                        .size(theme::TEXT_CONTROL)
                        .style(theme::input_style(p)),
                    button(Icon::Search.view(15.0, p.text_secondary))
                        .padding([7, 9])
                        .on_press(AssistantMsg::LookupTerm(w.target.clone()))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
            );
        }
    }
    col.into()
}

fn view_infobox_content<'a>(p: Palette, scan: &'a AssistantScan) -> Element<'a, AssistantMsg> {
    if scan.infobox.is_empty() {
        return text("Không có tham số Infobox cần dịch.")
            .size(12)
            .color(p.text_muted)
            .into();
    }
    let mut col = column![].spacing(6);
    for (idx, ib) in scan.infobox.iter().enumerate() {
        col = col.push(
            row![
                text(format!("L{}", ib.line_number))
                    .size(theme::TEXT_META)
                    .color(p.text_muted)
                    .width(Length::Fixed(42.0)),
                text(&ib.key)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL)
                    .color(p.accent)
                    .width(Length::Fixed(125.0)),
                text(&ib.source_val)
                    .size(theme::TEXT_CONTROL)
                    .color(p.text_secondary)
                    .width(FillPortion(4)),
                text_input("Bản dịch VI...", &ib.draft_vi)
                    .on_input(move |v| AssistantMsg::InfoboxDraftChanged(idx, v))
                    .width(FillPortion(5))
                    .padding([7, 11])
                    .size(theme::TEXT_CONTROL)
                    .style(theme::input_style(p)),
                button(Icon::Search.view(15.0, p.text_secondary))
                    .padding([7, 9])
                    .on_press(AssistantMsg::LookupTerm(ib.source_val.clone()))
                    .style(theme::ghost_btn(p, false)),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        );
    }
    col.into()
}

/// 5-column table for non-infobox Templates (`Dòng | Bản mẫu | Tham số | Gốc EN | Bản dịch VI`).
fn view_templates_table<'a>(p: Palette, scan: &'a AssistantScan) -> Element<'a, AssistantMsg> {
    if scan.templates.is_empty() {
        return text("Không có tham số Bản mẫu ngoài Infobox cần dịch.")
            .size(12)
            .color(p.text_muted)
            .into();
    }

    let table_header = row![
        text("Dòng").size(11).color(p.text_muted).width(Length::Fixed(40.0)),
        text("Bản mẫu").size(11).color(p.text_muted).width(FillPortion(2)),
        text("Tham số").size(11).color(p.text_muted).width(FillPortion(2)),
        text("Gốc (EN)").size(11).color(p.text_muted).width(FillPortion(4)),
        text("Bản dịch (VI)").size(11).color(p.text_muted).width(FillPortion(5)),
    ]
    .spacing(8);

    let mut col = column![table_header].spacing(6);
    for (idx, t) in scan.templates.iter().enumerate() {
        col = col.push(
            row![
                text(format!("{}", t.line_number))
                    .size(11)
                    .color(p.text_muted)
                    .width(Length::Fixed(40.0)),
                text(&t.template_name)
                    .size(11)
                    .color(p.hsr)
                    .width(FillPortion(2)),
                text(&t.param_key)
                    .size(11)
                    .color(p.accent)
                    .width(FillPortion(2)),
                text(&t.source_val)
                    .size(12)
                    .color(p.text_secondary)
                    .width(FillPortion(4)),
                row![
                    text_input("Dịch VI...", &t.draft_vi)
                        .on_input(move |v| AssistantMsg::TemplateDraftChanged(idx, v))
                        .width(Fill)
                        .padding([5, 8])
                        .size(12)
                        .style(theme::input_style(p)),
                    button(Icon::Search.view(12.0, p.text_secondary))
                        .padding([5, 6])
                        .on_press(AssistantMsg::LookupTerm(t.source_val.clone()))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(4)
                .width(FillPortion(5)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    col.into()
}

fn view_auto_rules_content<'a>(p: Palette, scan: &'a AssistantScan) -> Element<'a, AssistantMsg> {
    if scan.auto_rules.is_empty() {
        return text("Không có dòng nào khớp Quy tắc tự động (Tiêu đề, Mục tiêu, Lời thoại, Bản mẫu).")
            .size(12)
            .color(p.text_muted)
            .into();
    }
    let mut col = column![].spacing(7);
    for (idx, ar) in scan.auto_rules.iter().enumerate() {
        let bcol = parse_hex_color(&ar.badge_color, p.accent);
        col = col.push(
            column![
                row![
                    text(format!("L{}", ar.line_number)).size(theme::TEXT_META).color(p.text_muted),
                    container(text(&ar.badge).font(theme::FONT_SEMIBOLD).size(theme::TEXT_META).color(bcol))
                        .padding([3, 9])
                        .style(theme::pill_badge_style(p.bg_elevated, bcol, bcol)),
                    text(&ar.source_text)
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_secondary)
                        .width(Fill),
                    button(Icon::Search.view(15.0, p.text_secondary))
                        .padding([5, 8])
                        .on_press(AssistantMsg::LookupTerm(ar.source_text.clone()))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                text_input("Nhập hoặc chỉnh bản dịch tiếng Việt...", &ar.draft_vi)
                    .on_input(move |v| AssistantMsg::AutoRuleDraftChanged(idx, v))
                    .padding([8, 11])
                    .size(theme::TEXT_CONTROL)
                    .style(theme::input_style(p)),
            ]
            .spacing(6),
        );
    }
    col.into()
}

fn view_interwiki_tab<'a>(props: &AssistantViewProps<'a>) -> Element<'a, AssistantMsg> {
    let p = props.palette;
    let mut action_row = row![
        text("Liên kết liên ngôn ngữ (Interwiki)").size(14).color(p.text_primary),
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if props.has_backup_interwiki {
        action_row = action_row.push(
            button(text("Hoàn tác").size(11))
                .padding([5, 10])
                .on_press(AssistantMsg::RevertInterwiki)
                .style(theme::subtle_btn(p)),
        );
    }
    action_row = action_row.push(
        button(text("Áp dụng Interwiki vào cuối bài").size(12))
            .padding([5, 12])
            .on_press(AssistantMsg::ApplyInterwiki)
            .style(theme::primary_btn(p)),
    );

    let add_row = row![
        text_input("Mã (vd: en, ja, ko, zhs)", props.new_iw_lang)
            .on_input(AssistantMsg::InterwikiNewLangChanged)
            .width(Length::Fixed(160.0))
            .padding([6, 9])
            .size(12)
            .style(theme::input_style(p)),
        text_input("Tên bài ở ngôn ngữ đó...", props.new_iw_title)
            .on_input(AssistantMsg::InterwikiNewTitleChanged)
            .on_submit(AssistantMsg::InterwikiAdd)
            .width(Fill)
            .padding([6, 9])
            .size(12)
            .style(theme::input_style(p)),
        button(
            row![Icon::Plus.view(12.0, p.text_primary), text("Thêm").size(12)]
                .spacing(4)
                .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .on_press(AssistantMsg::InterwikiAdd)
        .style(theme::subtle_btn(p)),
    ]
    .spacing(8);

    let mut list = column![].spacing(6);
    if props.scan.interwiki.is_empty() {
        list = list.push(
            text("Chưa tìm thấy {{Other Languages}} hoặc liên kết [[lang:...]] trong bài.")
                .size(12)
                .color(p.text_muted),
        );
    } else {
        for (idx, iw) in props.scan.interwiki.iter().enumerate() {
            list = list.push(
                row![
                    button(text(if iw.enabled { "✓" } else { " " }).size(11))
                        .width(Length::Fixed(26.0))
                        .padding([4, 6])
                        .on_press(AssistantMsg::InterwikiToggle(idx))
                        .style(theme::ghost_btn(p, iw.enabled)),
                    container(text(&iw.lang_code).font(theme::FONT_MEDIUM).size(11).color(p.accent))
                        .width(Length::Fixed(52.0))
                        .padding([3, 7])
                        .align_x(Alignment::Center)
                        .style(theme::pill_badge_style(p.bg_elevated, p.border, p.accent)),
                    text_input("Tiêu đề...", &iw.title)
                        .on_input(move |v| AssistantMsg::InterwikiTitleChanged(idx, v))
                        .width(Fill)
                        .padding([5, 9])
                        .size(12)
                        .style(theme::input_style(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
    }

    container(column![action_row, add_row, list].spacing(12))
        .padding([14, 16])
        .width(Fill)
        .style(theme::card_style(p))
        .into()
}

fn view_prose_tab<'a>(props: &AssistantViewProps<'a>) -> Element<'a, AssistantMsg> {
    let p = props.palette;
    let mut col = column![].spacing(14);

    // Floating active drag banner (pure-Iced drag-drop + mouse-wheel 1..=15 words)
    if let Some(drag) = props.dragging_pill {
        col = col.push(
            container(
                row![
                    Icon::Sparkles.view(14.0, p.accent),
                    text(format!(
                        "Đang kéo pill [[{}]] · Thay thế {} từ (cuộn chuột hoặc bấm −/+ để chỉnh 1..15, thả vào thẻ Prose bên dưới)",
                        drag.vi, drag.word_count
                    ))
                    .size(12)
                    .color(p.accent)
                    .width(Fill),
                    button(text("−").size(12))
                        .padding([2, 7])
                        .on_press(AssistantMsg::AdjustDragWordCount(-1))
                        .style(theme::subtle_btn(p)),
                    text(format!("{} từ", drag.word_count)).size(11).color(p.text_primary),
                    button(text("+").size(12))
                        .padding([2, 7])
                        .on_press(AssistantMsg::AdjustDragWordCount(1))
                        .style(theme::subtle_btn(p)),
                    button(Icon::Close.view(12.0, p.text_secondary))
                        .padding([3, 6])
                        .on_press(AssistantMsg::CancelDragPill)
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .width(Fill)
            .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
        );
    }

    // 1. <ref> tags card section
    if !props.scan.refs.is_empty() {
        let mut ref_list = column![].spacing(8);
        for (idx, r) in props.scan.refs.iter().enumerate() {
            ref_list = ref_list.push(
                column![
                    text(format!("<ref #{}> {}", r.index + 1, r.inner_en))
                        .size(12)
                        .color(p.text_secondary),
                    text_input("Bản dịch chú thích <ref>...", &r.draft_vi)
                        .on_input(move |v| AssistantMsg::RefDraftChanged(idx, v))
                        .padding([5, 9])
                        .size(12)
                        .style(theme::input_style(p)),
                ]
                .spacing(4),
            );
        }
        col = col.push(collapsible_block(
            p,
            format!("Chú thích <ref> ({})", props.scan.refs.len()),
            props.open_refs,
            AssistantMsg::ToggleRefsSection,
            AssistantMsg::ApplyRefs,
            props.has_backup_ref.then_some(AssistantMsg::RevertRefs),
            ref_list.into(),
        ));
    }

    // 2. Prose & Leftover Header
    let mut prose_hdr = row![
        text(format!(
            "Văn bản thường & Bảng/Chú thích ({})",
            props.scan.prose.len()
        ))
        .size(14)
        .color(p.text_primary),
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if props.has_backup_prose {
        prose_hdr = prose_hdr.push(
            button(text("Hoàn tác Prose").size(11))
                .padding([5, 10])
                .on_press(AssistantMsg::RevertProse)
                .style(theme::subtle_btn(p)),
        );
    }
    prose_hdr = prose_hdr.push(
        button(text("Áp dụng toàn bộ Prose").size(12))
            .padding([5, 12])
            .on_press(AssistantMsg::ApplyProse)
            .style(theme::primary_btn(p)),
    );
    col = col.push(prose_hdr);

    if props.scan.prose.is_empty() {
        col = col.push(
            container(
                text("Không phát hiện đoạn văn bản thường hoặc ô bảng nào cần dịch.")
                    .size(12)
                    .color(p.text_muted),
            )
            .padding([20, 16])
            .width(Fill)
            .style(theme::card_style(p)),
        );
    } else {
        let is_dragging = props.dragging_pill.is_some();
        for (idx, item) in props.scan.prose.iter().enumerate() {
            let mut card_col = column![
                row![
                    container(text(format!("[{}] L{}", idx + 1, item.line_number)).size(10).color(p.accent))
                        .padding([2, 7])
                        .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
                    container(text(&item.category).size(10).color(p.text_secondary))
                        .padding([2, 7])
                        .style(theme::pill_badge_style(p.bg_elevated, p.border, p.text_secondary)),
                    space::horizontal(),
                    button(
                        row![Icon::Flag.view(11.0, p.warning), text("Ghim cờ").size(10)]
                            .spacing(4)
                            .align_y(Alignment::Center),
                    )
                    .padding([3, 7])
                    .on_press(AssistantMsg::PinLookupFlag(
                        item.source_text.chars().take(48).collect()
                    ))
                    .style(theme::ghost_btn(p, false)),
                    button(Icon::Search.view(12.0, p.text_secondary))
                        .padding([3, 6])
                        .on_press(AssistantMsg::LookupTerm(item.source_text.clone()))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text(&item.source_text).size(12).color(p.text_secondary),
            ]
            .spacing(6);

            let vi_input = text_input("Nhập bản dịch tiếng Việt (hoặc thả pill vào đây)...", &item.draft_vi)
                .on_input(move |v| AssistantMsg::ProseDraftChanged(idx, v))
                .padding([7, 10])
                .size(13)
                .style(theme::input_style(p));

            let drop_target: Element<'a, AssistantMsg> = if is_dragging {
                mouse_area(
                    container(vi_input)
                        .width(Fill)
                        .padding(2)
                        .style(theme::pill_badge_style(p.accent_soft, p.accent, p.text_primary)),
                )
                .on_release(AssistantMsg::DropPillOnProse(idx))
                .into()
            } else {
                vi_input.into()
            };
            card_col = card_col.push(drop_target);

            // Per-line Wikilink Pill Tray (supports BOTH pure-Iced drag-drop AND quick 1-click insert!)
            if !item.pills.is_empty() {
                let mut pills_row = row![text("Pill:").size(11).color(p.text_muted)]
                    .spacing(6)
                    .align_y(Alignment::Center);
                for (en, vi) in &item.pills {
                    let drag_pill = mouse_area(
                        container(text(format!("[[{vi}]]")).size(11).color(p.accent))
                            .padding([3, 8])
                            .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
                    )
                    .on_press(AssistantMsg::StartDragPill {
                        en: en.clone(),
                        vi: vi.clone(),
                    });

                    let quick_btn = button(text("+").size(10))
                        .padding([2, 6])
                        .on_press(AssistantMsg::QuickInsertPill {
                            prose_idx: idx,
                            en: en.clone(),
                            vi: vi.clone(),
                        })
                        .style(theme::ghost_btn(p, false));

                    pills_row = pills_row.push(row![drag_pill, quick_btn].spacing(2).align_y(Alignment::Center));
                }
                card_col = card_col.push(
                    scrollable(pills_row)
                        .direction(scrollable::Direction::Horizontal(
                            scrollable::Scrollbar::new().width(3).scroller_width(3),
                        ))
                        .style(theme::thin_scrollable(p)),
                );
            }

            col = col.push(
                container(card_col)
                    .padding([11, 13])
                    .width(Fill)
                    .style(theme::card_style(p)),
            );
        }
    }

    col.into()
}
