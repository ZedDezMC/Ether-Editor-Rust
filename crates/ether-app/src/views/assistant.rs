use iced::Radians;
use iced::widget::{
    button, column, container, mouse_area, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Color, Element, Fill, FillPortion, Length};

use ether_core::assistant::AssistantScan;
use ether_core::strings::{self, assistant as sas, common as sc, translate as st};

use crate::icons::Icon;
use crate::motion_box::{MotionBox, sliding_pill_bar};
use crate::theme::{self, Palette, lerp_color, parse_hex_color};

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
    // Motion
    pub tab_pill_pos: f32,
    pub acc_wikilinks: f32,
    pub acc_infobox: f32,
    pub acc_templates: f32,
    pub acc_auto_rules: f32,
    pub acc_refs: f32,
    pub flash: Option<(&'a str, bool, f32)>,
    pub reduced: bool,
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
        button(
            container(text(label).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                .width(Fill)
                .align_x(Alignment::Center),
        )
        .width(FillPortion(1))
        .padding([6, 10])
        .on_press(AssistantMsg::SwitchTab(tab))
        .style(theme::pill_tab_btn(p, active))
    };

    let auto_s = auto_total.to_string();
    let iw_s = iw_total.to_string();
    let prose_s = prose_total.to_string();
    let tabs_row = row![
        tab_btn(AssistantTab::Auto, strings::fmt(sas::TAB_AUTO, &[("count", &auto_s)])),
        tab_btn(AssistantTab::Interwiki, strings::fmt(sas::TAB_INTERWIKI, &[("count", &iw_s)])),
        tab_btn(AssistantTab::Prose, strings::fmt(sas::TAB_PROSE, &[("count", &prose_s)])),
    ]
    .width(Length::Fixed(380.0))
    .align_y(Alignment::Center);

    let tabs_bar = container(sliding_pill_bar(p, 3, props.tab_pill_pos, 7.0, tabs_row))
        .width(Length::Fixed(380.0))
        .height(Length::Fixed(35.0));

    let mut header = row![
        Icon::Sparkles.view(17.0, p.accent),
        tabs_bar,
        space::horizontal(),
        button(
            row![
                Icon::Refresh.view(15.0, p.text_secondary),
                text(sas::BTN_RESCAN).font(theme::FONT_MEDIUM).size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 12])
        .on_press(AssistantMsg::Rescan)
        .style(theme::subtle_btn(p)),
        button(
            row![
                Icon::Check.view(15.0, p.on_accent()),
                text(sas::BTN_APPLY_ALL).font(theme::FONT_SEMIBOLD).size(theme::TEXT_META),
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
            button(text(sas::BTN_REVERT_ALL).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                .padding([7, 12])
                .on_press(AssistantMsg::RevertAll)
                .style(theme::subtle_btn(p)),
        );
    }

    header = header.push(
        button(
            row![
                Icon::Book.view(15.0, if props.drawer_open { p.accent } else { p.text_secondary }),
                text(st::BTN_LOOKUP).font(theme::FONT_MEDIUM).size(theme::TEXT_META),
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

    let fmt_blk = |tpl: &str, total: usize, manual: usize, matched: usize| {
        let t = total.to_string();
        let m = manual.to_string();
        let k = matched.to_string();
        strings::fmt(tpl, &[("total", &t), ("manual", &m), ("matched", &k)])
    };

    let flash_for = |key: &str| -> Option<(bool, f32)> {
        props.flash.and_then(|(tag, pos, inten)| {
            if tag == key || tag == "all" {
                Some((pos, inten))
            } else {
                None
            }
        })
    };

    // 1. Wikilinks Block
    let wl_manual = scan
        .wikilinks
        .iter()
        .filter(|w| !w.matched_db && w.draft_vi.trim().is_empty())
        .count();
    let wl_matched = scan.wikilinks.len() - wl_manual;
    col = col.push(collapsible_block(
        p,
        fmt_blk(sas::BLOCK_WIKILINKS, scan.wikilinks.len(), wl_manual, wl_matched),
        props.acc_wikilinks,
        flash_for("wikilinks"),
        props.reduced,
        AssistantMsg::ToggleBlock(AutoBlock::Wikilinks),
        AssistantMsg::ApplyWikilinks,
        props.has_backup_wikilink.then_some(AssistantMsg::RevertWikilinks),
        view_wikilinks_content(p.with_alpha(props.acc_wikilinks.clamp(0.0, 1.0)), scan),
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
        fmt_blk(sas::BLOCK_INFOBOX, scan.infobox.len(), ib_manual, ib_matched),
        props.acc_infobox,
        flash_for("infobox"),
        props.reduced,
        AssistantMsg::ToggleBlock(AutoBlock::Infobox),
        AssistantMsg::ApplyInfobox,
        props.has_backup_infobox.then_some(AssistantMsg::RevertInfobox),
        view_infobox_content(p.with_alpha(props.acc_infobox.clamp(0.0, 1.0)), scan),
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
        fmt_blk(sas::BLOCK_TEMPLATES, scan.templates.len(), tp_manual, tp_matched),
        props.acc_templates,
        flash_for("templates"),
        props.reduced,
        AssistantMsg::ToggleBlock(AutoBlock::Templates),
        AssistantMsg::ApplyTemplates,
        props.has_backup_template.then_some(AssistantMsg::RevertTemplates),
        view_templates_table(p.with_alpha(props.acc_templates.clamp(0.0, 1.0)), scan),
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
        fmt_blk(sas::BLOCK_AUTO_RULES, scan.auto_rules.len(), ar_manual, ar_matched),
        props.acc_auto_rules,
        flash_for("auto"),
        props.reduced,
        AssistantMsg::ToggleBlock(AutoBlock::AutoRules),
        AssistantMsg::ApplyAutoRules,
        props.has_backup_auto.then_some(AssistantMsg::RevertAutoRules),
        view_auto_rules_content(p.with_alpha(props.acc_auto_rules.clamp(0.0, 1.0)), scan),
    ));

    col.into()
}

#[allow(clippy::too_many_arguments)]
fn collapsible_block<'a>(
    p: Palette,
    title: String,
    open_t: f32,
    flash: Option<(bool, f32)>,
    reduced: bool,
    on_toggle: AssistantMsg,
    on_apply: AssistantMsg,
    on_revert: Option<AssistantMsg>,
    body: Element<'a, AssistantMsg>,
) -> Element<'a, AssistantMsg> {
    let t = open_t.clamp(0.0, 1.0);
    let chev_angle = if reduced {
        if t >= 0.5 { std::f32::consts::FRAC_PI_2 } else { 0.0 }
    } else {
        t * std::f32::consts::FRAC_PI_2
    };

    let mut header = row![
        button(
            row![
                Icon::ChevronRight
                    .view(14.0, p.accent)
                    .rotation(Radians(chev_angle)),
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
            button(text(sc::REVERT).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                .padding([6, 11])
                .on_press(rev)
                .style(theme::subtle_btn(p)),
        );
    }

    header = header.push(
        button(text(sas::BTN_APPLY_BLOCK).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([6, 12])
            .on_press(on_apply)
            .style(theme::subtle_btn(p)),
    );

    let mut card = column![header].spacing(10);
    if t > 0.02 {
        let p_body = p.with_alpha(t);
        let reveal_content = column![
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p_body)),
            body,
        ]
        .spacing(10);

        let animated_body: Element<'a, AssistantMsg> = if reduced || t >= 0.995 {
            reveal_content.into()
        } else {
            MotionBox::new(reveal_content)
                .offset(0.0, (1.0 - t) * -8.0)
                .clip(true)
                .into()
        };
        card = card.push(animated_body);
    }

    container(card)
        .padding([12, 14])
        .width(Fill)
        .style(move |th| {
            let mut st = theme::card_style(p)(th);
            if let Some((positive, inten)) = flash {
                let tint_col = if positive { p.success } else { p.warning };
                let soft_col = if positive { p.success_soft } else { p.warning_soft };
                let amt = (inten * 0.65).clamp(0.0, 0.75);
                let bg = lerp_color(p.bg_surface, Color { a: 1.0, ..soft_col }, amt * 0.45);
                st.background = Some(bg.into());
                st.border.color = lerp_color(p.border, tint_col, amt);
            }
            st
        })
        .into()
}

fn view_wikilinks_content<'a>(p: Palette, scan: &'a AssistantScan) -> Element<'a, AssistantMsg> {
    if scan.wikilinks.is_empty() {
        return text(sas::EMPTY_WIKILINKS)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary)
            .into();
    }

    // Split into manual-needed first, then matched DB
    let mut col = column![].spacing(6);
    for (group_title, is_manual) in [(sas::GROUP_MANUAL, true), (sas::GROUP_MATCHED, false)] {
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
                    text_input(sas::PLACEHOLDER_WIKILINK_VI, &w.draft_vi)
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
        return text(sas::EMPTY_INFOBOX)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary)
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
                text_input(sas::PLACEHOLDER_DRAFT_VI, &ib.draft_vi)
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
        return text(sas::EMPTY_TEMPLATES)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary)
            .into();
    }

    let table_header = row![
        text(sas::COL_LINE).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.text_secondary).width(Length::Fixed(48.0)),
        text(sas::COL_TEMPLATE).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.text_secondary).width(FillPortion(2)),
        text(sas::COL_PARAM).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.text_secondary).width(FillPortion(2)),
        text(sas::COL_SOURCE_EN).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.text_secondary).width(FillPortion(4)),
        text(sas::COL_TARGET_VI).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.text_secondary).width(FillPortion(5)),
    ]
    .spacing(8);

    let mut col = column![table_header].spacing(6);
    for (idx, t) in scan.templates.iter().enumerate() {
        col = col.push(
            row![
                text(format!("{}", t.line_number))
                    .size(theme::TEXT_META)
                    .color(p.text_muted)
                    .width(Length::Fixed(48.0)),
                text(&t.template_name)
                    .size(theme::TEXT_META)
                    .color(p.hsr)
                    .width(FillPortion(2)),
                text(&t.param_key)
                    .size(theme::TEXT_META)
                    .color(p.accent)
                    .width(FillPortion(2)),
                text(&t.source_val)
                    .size(theme::TEXT_CONTROL)
                    .color(p.text_secondary)
                    .width(FillPortion(4)),
                row![
                    text_input(sas::PLACEHOLDER_TEMPLATE_VI, &t.draft_vi)
                        .on_input(move |v| AssistantMsg::TemplateDraftChanged(idx, v))
                        .width(Fill)
                        .padding([6, 10])
                        .size(theme::TEXT_CONTROL)
                        .style(theme::input_style(p)),
                    button(Icon::Search.view(15.0, p.text_secondary))
                        .padding([6, 8])
                        .on_press(AssistantMsg::LookupTerm(t.source_val.clone()))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(5)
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
        return text(sas::EMPTY_AUTO_RULES)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary)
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
                text_input(sas::PLACEHOLDER_AUTO_VI, &ar.draft_vi)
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
        text(sas::INTERWIKI_TITLE)
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_SECTION_TITLE)
            .color(p.text_primary),
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if props.has_backup_interwiki {
        action_row = action_row.push(
            button(text(sc::REVERT).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                .padding([6, 12])
                .on_press(AssistantMsg::RevertInterwiki)
                .style(theme::subtle_btn(p)),
        );
    }
    action_row = action_row.push(
        button(text(sas::INTERWIKI_BTN_APPLY).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL))
            .padding([7, 14])
            .on_press(AssistantMsg::ApplyInterwiki)
            .style(theme::primary_btn(p)),
    );

    let add_row = row![
        text_input(sas::INTERWIKI_LANG_PLACEHOLDER, props.new_iw_lang)
            .on_input(AssistantMsg::InterwikiNewLangChanged)
            .width(Length::Fixed(190.0))
            .padding([7, 11])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
        text_input(sas::INTERWIKI_TITLE_PLACEHOLDER, props.new_iw_title)
            .on_input(AssistantMsg::InterwikiNewTitleChanged)
            .on_submit(AssistantMsg::InterwikiAdd)
            .width(Fill)
            .padding([7, 11])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
        button(
            row![Icon::Plus.view(14.0, p.text_primary), text(sc::ADD).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL)]
                .spacing(5)
                .align_y(Alignment::Center),
        )
        .padding([7, 13])
        .on_press(AssistantMsg::InterwikiAdd)
        .style(theme::subtle_btn(p)),
    ]
    .spacing(8);

    let mut list = column![].spacing(6);
    if props.scan.interwiki.is_empty() {
        list = list.push(
            text(sas::INTERWIKI_EMPTY)
                .size(theme::TEXT_CONTROL)
                .color(p.text_secondary),
        );
    } else {
        for (idx, iw) in props.scan.interwiki.iter().enumerate() {
            list = list.push(
                row![
                    button(text(if iw.enabled { "✓" } else { " " }).size(theme::TEXT_META))
                        .width(Length::Fixed(30.0))
                        .padding([5, 7])
                        .on_press(AssistantMsg::InterwikiToggle(idx))
                        .style(theme::ghost_btn(p, iw.enabled)),
                    container(text(&iw.lang_code).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.accent))
                        .width(Length::Fixed(58.0))
                        .padding([4, 8])
                        .align_x(Alignment::Center)
                        .style(theme::pill_badge_style(p.bg_elevated, p.border, p.accent)),
                    text_input(sas::INTERWIKI_ROW_PLACEHOLDER, &iw.title)
                        .on_input(move |v| AssistantMsg::InterwikiTitleChanged(idx, v))
                        .width(Fill)
                        .padding([7, 11])
                        .size(theme::TEXT_CONTROL)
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
        let wc = drag.word_count.to_string();
        col = col.push(
            container(
                row![
                    Icon::Sparkles.view(16.0, p.accent),
                    text(strings::fmt(
                        sas::DRAG_PILL_BANNER,
                        &[("vi", &drag.vi), ("count", &wc)],
                    ))
                    .size(theme::TEXT_CONTROL)
                    .color(p.accent)
                    .width(Fill),
                    button(text("−").size(14))
                        .padding([3, 9])
                        .on_press(AssistantMsg::AdjustDragWordCount(-1))
                        .style(theme::subtle_btn(p)),
                    text(strings::fmt(sas::DRAG_WORD_COUNT, &[("count", &wc)]))
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_META)
                        .color(p.text_primary),
                    button(text("+").size(14))
                        .padding([3, 9])
                        .on_press(AssistantMsg::AdjustDragWordCount(1))
                        .style(theme::subtle_btn(p)),
                    button(Icon::Close.view(14.0, p.text_secondary))
                        .padding([4, 7])
                        .on_press(AssistantMsg::CancelDragPill)
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([9, 13])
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
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_secondary),
                    text_input(sas::REFS_PLACEHOLDER, &r.draft_vi)
                        .on_input(move |v| AssistantMsg::RefDraftChanged(idx, v))
                        .padding([7, 11])
                        .size(theme::TEXT_CONTROL)
                        .style(theme::input_style(p)),
                ]
                .spacing(5),
            );
        }
        let rcnt = props.scan.refs.len().to_string();
        let ref_flash = props.flash.and_then(|(tag, pos, inten)| {
            if tag == "refs" || tag == "all" {
                Some((pos, inten))
            } else {
                None
            }
        });
        col = col.push(collapsible_block(
            p,
            strings::fmt(sas::REFS_BLOCK_TITLE, &[("count", &rcnt)]),
            props.acc_refs,
            ref_flash,
            props.reduced,
            AssistantMsg::ToggleRefsSection,
            AssistantMsg::ApplyRefs,
            props.has_backup_ref.then_some(AssistantMsg::RevertRefs),
            ref_list.into(),
        ));
    }

    // 2. Prose & Leftover Header
    let pcnt = props.scan.prose.len().to_string();
    let mut prose_hdr = row![
        text(strings::fmt(sas::PROSE_HEADER, &[("count", &pcnt)]))
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_SECTION_TITLE)
            .color(p.text_primary),
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if props.has_backup_prose {
        prose_hdr = prose_hdr.push(
            button(text(sas::PROSE_BTN_REVERT).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                .padding([6, 12])
                .on_press(AssistantMsg::RevertProse)
                .style(theme::subtle_btn(p)),
        );
    }
    prose_hdr = prose_hdr.push(
        button(text(sas::PROSE_BTN_APPLY).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL))
            .padding([7, 14])
            .on_press(AssistantMsg::ApplyProse)
            .style(theme::primary_btn(p)),
    );
    col = col.push(prose_hdr);

    if props.scan.prose.is_empty() {
        col = col.push(
            container(
                text(sas::PROSE_EMPTY)
                    .size(theme::TEXT_CONTROL)
                    .color(p.text_secondary),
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
                    container(text(format!("[{}] L{}", idx + 1, item.line_number)).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.accent))
                        .padding([3, 8])
                        .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
                    container(text(&item.category).size(theme::TEXT_META).color(p.text_secondary))
                        .padding([3, 8])
                        .style(theme::pill_badge_style(p.bg_elevated, p.border, p.text_secondary)),
                    space::horizontal(),
                    button(
                        row![Icon::Flag.view(13.0, p.warning), text(sas::PROSE_BTN_PIN_FLAG).font(theme::FONT_MEDIUM).size(theme::TEXT_META)]
                            .spacing(5)
                            .align_y(Alignment::Center),
                    )
                    .padding([4, 9])
                    .on_press(AssistantMsg::PinLookupFlag(
                        item.source_text.chars().take(48).collect()
                    ))
                    .style(theme::ghost_btn(p, false)),
                    button(Icon::Search.view(14.0, p.text_secondary))
                        .padding([4, 7])
                        .on_press(AssistantMsg::LookupTerm(item.source_text.clone()))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                text(&item.source_text).size(theme::TEXT_CONTROL).color(p.text_secondary),
            ]
            .spacing(7);

            let vi_input = text_input(sas::PROSE_PLACEHOLDER, &item.draft_vi)
                .on_input(move |v| AssistantMsg::ProseDraftChanged(idx, v))
                .padding([8, 11])
                .size(theme::TEXT_BODY)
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
                let mut pills_row = row![text(sas::PROSE_PILL_PREFIX).size(theme::TEXT_META).color(p.text_secondary)]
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
