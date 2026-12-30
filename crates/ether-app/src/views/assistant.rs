use iced::Radians;
use iced::widget::{
    button, column, container, mouse_area, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Color, Element, Fill, FillPortion, Length};

use ether_core::assistant::AssistantScan;
use ether_core::strings::{self, assistant as sas, common as sc};

use crate::icons::Icon;
use crate::motion_box::MotionBox;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssistantAiBlock {
    Wikilinks,
    Infobox,
    Templates,
    AutoRules,
    Refs,
    Prose,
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
    AutoLookupAll,
    ToggleBlock(AutoBlock),
    ToggleHideMatched(AutoBlock),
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
    // AI quick-translate for "Cần nhập tay" / empty draft items
    AiTranslateBlock(AssistantAiBlock),
    AiTranslateRow(AssistantAiBlock, usize),
    AiCancel,
    // Lookup bridge
    #[allow(dead_code)]
    LookupTerm(String),
    PinLookupFlag(String),
    OpenHomeForDownload,
}

pub struct AssistantViewProps<'a> {
    pub palette: Palette,
    pub active_tab: AssistantTab,
    pub scan: &'a AssistantScan,
    pub game_db_available: bool,
    pub scanning: bool,
    pub auto_lookup_loading: bool,
    pub hide_matched_wikilinks: bool,
    pub hide_matched_infobox: bool,
    pub hide_matched_templates: bool,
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
    pub ai_running: Option<(AssistantAiBlock, usize, usize)>,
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
        let top_bar_col = if active { p.accent } else { Color::TRANSPARENT };
        let btn = button(
            container(
                text(label)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL)
                    .color(if active { p.text_primary } else { p.text_secondary })
                    .wrapping(text::Wrapping::None),
            )
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        )
        .height(Length::Fixed(42.0))
        .padding([0, 8])
        .on_press(AssistantMsg::SwitchTab(tab))
        .style(move |_t: &iced::Theme, status: button::Status| button::Style {
            background: match status {
                button::Status::Hovered if !active => Some(p.bg_hover.into()),
                _ => None,
            },
            text_color: if active { p.text_primary } else { p.text_secondary },
            border: iced::Border::default(),
            ..Default::default()
        });
        let bottom_line = container(space::horizontal())
            .width(Fill)
            .height(Length::Fixed(2.0))
            .style(move |_| container::Style {
                background: Some(top_bar_col.into()),
                ..Default::default()
            });
        iced::widget::column![btn.width(Fill), bottom_line]
            .width(Length::Fixed(136.0))
            .spacing(0)
            .align_x(Alignment::Center)
    };

    let auto_s = auto_total.to_string();
    let iw_s = iw_total.to_string();
    let prose_s = prose_total.to_string();
    let tabs_row = row![
        tab_btn(AssistantTab::Auto, strings::fmt(sas::TAB_AUTO, &[("count", &auto_s)])),
        tab_btn(AssistantTab::Interwiki, strings::fmt(sas::TAB_INTERWIKI, &[("count", &iw_s)])),
        tab_btn(AssistantTab::Prose, strings::fmt(sas::TAB_PROSE, &[("count", &prose_s)])),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let _ = props.tab_pill_pos;
    let mut header = row![
        tabs_row,
        space::horizontal(),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if props.active_tab == AssistantTab::Auto {
        let lookup_label = if props.auto_lookup_loading {
            sas::BTN_AUTO_LOOKUP_LOADING
        } else {
            sas::BTN_AUTO_LOOKUP
        };
        header = header.push(
            button(
                row![
                    Icon::Search.view(14.5, p.accent),
                    text(lookup_label).font(theme::FONT_MEDIUM).size(theme::TEXT_META),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([7, 12])
            .on_press_maybe((!props.auto_lookup_loading).then_some(AssistantMsg::AutoLookupAll))
            .style(theme::subtle_btn(p)),
        );
    }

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
                Icon::Check.view(15.0, p.on_accent()),
                text(sas::BTN_APPLY_ALL).font(theme::FONT_SEMIBOLD).size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([7, 13])
        .on_press(AssistantMsg::ApplyAll)
        .style(theme::primary_btn(p)),
    );

    let header_bar = container(header)
        .width(Fill)
        .padding([0, 14])
        .style(theme::chrome_bar_style(p));

    let body: Element<'a, AssistantMsg> = match props.active_tab {
        AssistantTab::Auto => view_auto_tab(&props),
        AssistantTab::Interwiki => view_interwiki_tab(&props),
        AssistantTab::Prose => view_prose_tab(&props),
    };

    let mut body_col = column![
        header_bar,
        container(space::vertical().height(1))
            .width(Fill)
            .style(theme::divider_style(p)),
    ]
    .width(Fill)
    .height(Fill);

    if !props.game_db_available {
        body_col = body_col.push(
            container(
                row![
                    Icon::Alert.view(15.0, p.warning),
                    text(sas::BANNER_MISSING_DB)
                        .size(theme::TEXT_META)
                        .color(p.text_primary)
                        .width(Fill),
                    button(text(sas::BTN_DOWNLOAD_DATA).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
                        .padding([4, 10])
                        .on_press(AssistantMsg::OpenHomeForDownload)
                        .style(theme::subtle_btn(p)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([7, 14])
            .style(move |_| container::Style {
                background: Some(p.warning_soft.into()),
                ..Default::default()
            }),
        );
    }

    let scroll_area: Element<'a, AssistantMsg> = scrollable(container(body).padding([14, 16]).width(Fill))
        .width(Fill)
        .height(Fill)
        .direction(theme::thin_v_scroll())
        .style(theme::thin_scrollable(p))
        .into();

    let content_layer: Element<'a, AssistantMsg> = if props.scanning {
        let freeze_overlay = iced::widget::opaque(
            container(
                container(
                    row![
                        Icon::Refresh.view(16.0, p.accent),
                        text(sas::SCANNING_OVERLAY)
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_BODY)
                            .color(p.text_primary),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([12, 20])
                .style(theme::modal_style(p)),
            )
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(theme::backdrop_style(p)),
        );
        iced::widget::stack![scroll_area, freeze_overlay]
            .width(Fill)
            .height(Fill)
            .into()
    } else {
        scroll_area
    };

    body_col = body_col.push(content_layer);

    container(body_col)
    .width(Fill)
    .height(Fill)
    .style(move |_| container::Style {
        background: Some(p.bg_app.into()),
        ..Default::default()
    })
    .into()
}

fn view_auto_tab<'a>(props: &AssistantViewProps<'a>) -> Element<'a, AssistantMsg> {
    let p = props.palette;
    let scan = props.scan;

    let mut col = column![
        container(
            row![
                Icon::Alert.view(13.0, p.warning),
                text(ether_core::strings::core_ai::ACCURACY_WARNING)
                    .size(theme::TEXT_META)
                    .color(p.warning),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([7, 11])
        .width(Fill)
        .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
    ]
    .spacing(14);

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
        view_wikilinks_content(
            p.with_alpha(props.acc_wikilinks.clamp(0.0, 1.0)),
            scan,
            props.hide_matched_wikilinks,
            props.ai_running,
        ),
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
        view_infobox_content(
            p.with_alpha(props.acc_infobox.clamp(0.0, 1.0)),
            scan,
            props.hide_matched_infobox,
            props.ai_running,
        ),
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
        view_templates_table(
            p.with_alpha(props.acc_templates.clamp(0.0, 1.0)),
            scan,
            props.hide_matched_templates,
            props.ai_running,
        ),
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
        view_auto_rules_content(
            p.with_alpha(props.acc_auto_rules.clamp(0.0, 1.0)),
            scan,
            props.ai_running,
        ),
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
    _on_apply: AssistantMsg,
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

fn underline_input<'a>(
    p: Palette,
    input_id: String,
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> AssistantMsg + 'a,
) -> Element<'a, AssistantMsg> {
    let line_col = if value.trim().is_empty() {
        p.border_strong
    } else {
        p.border
    };
    column![
        text_input(placeholder, value)
            .id(iced::widget::Id::from(input_id))
            .on_input(on_input)
            .padding([5, 4])
            .size(theme::TEXT_CONTROL)
            .style(theme::underline_input_style(p)),
        container(space::vertical().height(1))
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(line_col.into()),
                ..Default::default()
            }),
    ]
    .spacing(0)
    .into()
}

fn ai_badge<'a>(p: Palette) -> Element<'a, AssistantMsg> {
    container(
        text(sas::AI_BADGE)
            .font(theme::FONT_SEMIBOLD)
            .size(10)
            .color(p.accent),
    )
    .padding([1, 5])
    .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent))
    .into()
}

fn ai_block_controls<'a>(
    p: Palette,
    block: AssistantAiBlock,
    empty_count: usize,
    ai_running: Option<(AssistantAiBlock, usize, usize)>,
) -> Element<'a, AssistantMsg> {
    match ai_running {
        Some((cur_blk, cur_chunk, total_chunks)) if cur_blk == block => {
            let label = if total_chunks > 0 {
                let cs = cur_chunk.to_string();
                let ts = total_chunks.to_string();
                strings::fmt(sas::AI_PROGRESS, &[("cur", &cs), ("total", &ts)])
            } else {
                sas::AI_BADGE.to_string()
            };
            row![
                container(
                    text(label)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_META)
                        .color(p.accent),
                )
                .padding([3, 8])
                .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent)),
                button(
                    text(sas::AI_BTN_CANCEL)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_META),
                )
                .padding([3, 8])
                .on_press(AssistantMsg::AiCancel)
                .style(theme::danger_btn(p)),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
        }
        other => {
            let cnt_s = empty_count.to_string();
            let enabled = other.is_none() && empty_count > 0;
            button(
                row![
                    Icon::Sparkles.view(12.0, if enabled { p.accent } else { p.text_muted }),
                    text(strings::fmt(sas::AI_BTN_BLOCK, &[("count", &cnt_s)]))
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_META)
                        .color(if enabled { p.accent } else { p.text_muted }),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([3, 8])
            .on_press_maybe(enabled.then_some(AssistantMsg::AiTranslateBlock(block)))
            .style(theme::subtle_btn(p))
            .into()
        }
    }
}

fn ai_row_btn<'a>(
    p: Palette,
    block: AssistantAiBlock,
    idx: usize,
    can_run: bool,
    ai_filled: bool,
) -> Element<'a, AssistantMsg> {
    let btn = button(Icon::Sparkles.view(13.0, if can_run { p.accent } else { p.text_muted }))
        .padding([3, 5])
        .on_press_maybe(can_run.then_some(AssistantMsg::AiTranslateRow(block, idx)))
        .style(theme::ghost_btn(p, false));
    let btn_tip = theme::with_tooltip(
        btn,
        sas::AI_BTN_ROW_TOOLTIP,
        iced::widget::tooltip::Position::Top,
        p,
    );
    if ai_filled {
        row![ai_badge(p), btn_tip]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
    } else {
        btn_tip
    }
}

fn group_header<'a>(
    p: Palette,
    title: &str,
    count: usize,
    is_manual: bool,
    hidden: bool,
    blk: AutoBlock,
    ai_ctrl: Option<Element<'a, AssistantMsg>>,
) -> Element<'a, AssistantMsg> {
    let mut r = row![
        text(format!("{title} ({count})"))
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_META)
            .color(if is_manual { p.warning } else { p.success }),
        space::horizontal(),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if let Some(ctrl) = ai_ctrl {
        r = r.push(ctrl);
    }

    if !is_manual {
        r = r.push(
            button(
                text(if hidden { sas::TOGGLE_SHOW_MATCHED } else { sas::TOGGLE_HIDE_MATCHED })
                    .size(theme::TEXT_META)
                    .color(p.text_muted),
            )
            .padding([2, 6])
            .on_press(AssistantMsg::ToggleHideMatched(blk))
            .style(theme::ghost_btn(p, false)),
        );
    }
    r.into()
}

fn line_badge<'a>(p: Palette, label: String, col: Color) -> Element<'a, AssistantMsg> {
    container(
        text(label)
            .font(theme::FONT_MEDIUM)
            .size(theme::TEXT_META)
            .color(col),
    )
    .padding([2, 7])
    .style(theme::pill_badge_style(p.bg_elevated, p.border, col))
    .into()
}

fn view_wikilinks_content<'a>(
    p: Palette,
    scan: &'a AssistantScan,
    hide_matched: bool,
    ai_running: Option<(AssistantAiBlock, usize, usize)>,
) -> Element<'a, AssistantMsg> {
    if scan.wikilinks.is_empty() {
        return text(sas::EMPTY_WIKILINKS)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary)
            .into();
    }

    let mut col = column![].spacing(6);
    for (group_title, is_manual) in [(sas::GROUP_MANUAL, true), (sas::GROUP_MATCHED, false)] {
        let items: Vec<(usize, &ether_core::assistant::WikilinkEntry)> = scan
            .wikilinks
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                let needs = !w.matched_db;
                needs == is_manual
            })
            .collect();
        if items.is_empty() {
            continue;
        }
        let ai_ctrl = is_manual.then(|| {
            let empty_cnt = items.iter().filter(|(_, w)| w.draft_vi.trim().is_empty()).count();
            ai_block_controls(p, AssistantAiBlock::Wikilinks, empty_cnt, ai_running)
        });
        col = col.push(group_header(
            p,
            group_title,
            items.len(),
            is_manual,
            hide_matched,
            AutoBlock::Wikilinks,
            ai_ctrl,
        ));
        if !is_manual && hide_matched {
            continue;
        }
        col = col.push(
            row![
                text(sas::COL_OCCURRENCES).size(theme::TEXT_META).color(p.text_muted).width(Length::Fixed(48.0)),
                text(sas::COL_SOURCE_EN).size(theme::TEXT_META).color(p.text_muted).width(FillPortion(4)),
                text(sas::COL_TARGET_VI).size(theme::TEXT_META).color(p.text_muted).width(FillPortion(5)),
            ]
            .spacing(10),
        );
        for (idx, w) in items {
            let status_col = if w.applied {
                p.success
            } else if w.matched_db {
                p.accent
            } else {
                p.warning
            };
            let mut input_row = row![
                container(underline_input(
                    p,
                    format!("asst_wl_{idx}"),
                    sas::PLACEHOLDER_WIKILINK_VI,
                    &w.draft_vi,
                    move |v| AssistantMsg::WikilinkDraftChanged(idx, v),
                ))
                .width(Fill),
            ]
            .spacing(4)
            .align_y(Alignment::Center);
            if is_manual {
                let can_run = ai_running.is_none() && w.draft_vi.trim().is_empty();
                input_row = input_row.push(ai_row_btn(p, AssistantAiBlock::Wikilinks, idx, can_run, w.ai_filled));
            }
            col = col.push(
                row![
                    container(line_badge(p, format!("×{}", w.occurrences), status_col))
                        .width(Length::Fixed(48.0)),
                    text(&w.target)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_primary)
                        .width(FillPortion(4)),
                    container(input_row).width(FillPortion(5)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
    }
    col.into()
}

fn view_infobox_content<'a>(
    p: Palette,
    scan: &'a AssistantScan,
    hide_matched: bool,
    ai_running: Option<(AssistantAiBlock, usize, usize)>,
) -> Element<'a, AssistantMsg> {
    if scan.infobox.is_empty() {
        return text(sas::EMPTY_INFOBOX)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary)
            .into();
    }
    let mut col = column![].spacing(6);
    for (group_title, is_manual) in [(sas::GROUP_MANUAL, true), (sas::GROUP_MATCHED, false)] {
        let items: Vec<(usize, &ether_core::assistant::InfoboxEntry)> = scan
            .infobox
            .iter()
            .enumerate()
            .filter(|(_, ib)| {
                let needs = !ib.matched_db;
                needs == is_manual
            })
            .collect();
        if items.is_empty() {
            continue;
        }
        let ai_ctrl = is_manual.then(|| {
            let empty_cnt = items.iter().filter(|(_, ib)| ib.draft_vi.trim().is_empty()).count();
            ai_block_controls(p, AssistantAiBlock::Infobox, empty_cnt, ai_running)
        });
        col = col.push(group_header(
            p,
            group_title,
            items.len(),
            is_manual,
            hide_matched,
            AutoBlock::Infobox,
            ai_ctrl,
        ));
        if !is_manual && hide_matched {
            continue;
        }
        col = col.push(
            row![
                text(sas::COL_LINE).size(theme::TEXT_META).color(p.text_muted).width(Length::Fixed(48.0)),
                text(sas::COL_VAR).size(theme::TEXT_META).color(p.text_muted).width(Length::Fixed(125.0)),
                text(sas::COL_SOURCE_EN).size(theme::TEXT_META).color(p.text_muted).width(FillPortion(4)),
                text(sas::COL_TARGET_VI).size(theme::TEXT_META).color(p.text_muted).width(FillPortion(5)),
            ]
            .spacing(10),
        );
        for (idx, ib) in items {
            let badge_col = if ib.applied { p.success } else { p.accent };
            let mut input_row = row![
                container(underline_input(
                    p,
                    format!("asst_ib_{idx}"),
                    sas::PLACEHOLDER_DRAFT_VI,
                    &ib.draft_vi,
                    move |v| AssistantMsg::InfoboxDraftChanged(idx, v),
                ))
                .width(Fill),
            ]
            .spacing(4)
            .align_y(Alignment::Center);
            if is_manual {
                let can_run = ai_running.is_none() && ib.draft_vi.trim().is_empty();
                input_row = input_row.push(ai_row_btn(p, AssistantAiBlock::Infobox, idx, can_run, ib.ai_filled));
            }
            col = col.push(
                row![
                    container(line_badge(p, format!("#{}", ib.line_number), badge_col))
                        .width(Length::Fixed(48.0)),
                    text(&ib.key)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL)
                        .color(p.warning)
                        .width(Length::Fixed(125.0)),
                    text(&ib.source_val)
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_primary)
                        .width(FillPortion(4)),
                    container(input_row).width(FillPortion(5)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
    }
    col.into()
}

/// 4-column table for non-infobox Templates grouped by template name (`Dòng | Biến | Bản gốc | Bản dịch`).
fn view_templates_table<'a>(
    p: Palette,
    scan: &'a AssistantScan,
    hide_matched: bool,
    ai_running: Option<(AssistantAiBlock, usize, usize)>,
) -> Element<'a, AssistantMsg> {
    if scan.templates.is_empty() {
        return text(sas::EMPTY_TEMPLATES)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary)
            .into();
    }

    let mut col = column![].spacing(6);
    for (group_title, is_manual) in [(sas::GROUP_MANUAL, true), (sas::GROUP_MATCHED, false)] {
        let items: Vec<(usize, &ether_core::assistant::TemplateEntry)> = scan
            .templates
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                let needs = !t.matched_db;
                needs == is_manual
            })
            .collect();
        if items.is_empty() {
            continue;
        }
        let ai_ctrl = is_manual.then(|| {
            let empty_cnt = items.iter().filter(|(_, t)| t.draft_vi.trim().is_empty()).count();
            ai_block_controls(p, AssistantAiBlock::Templates, empty_cnt, ai_running)
        });
        col = col.push(group_header(
            p,
            group_title,
            items.len(),
            is_manual,
            hide_matched,
            AutoBlock::Templates,
            ai_ctrl,
        ));
        if !is_manual && hide_matched {
            continue;
        }
        let mut grouped: Vec<(&str, Vec<(usize, &ether_core::assistant::TemplateEntry)>)> = Vec::new();
        for (idx, t) in items {
            if let Some(pos) = grouped.iter().position(|(name, _)| *name == t.template_name.as_str()) {
                grouped[pos].1.push((idx, t));
            } else {
                grouped.push((t.template_name.as_str(), vec![(idx, t)]));
            }
        }
        for (tpl_name, tpl_items) in grouped {
            col = col.push(
                container(
                    row![
                        text(tpl_name)
                            .font(theme::FONT_SEMIBOLD)
                            .size(theme::TEXT_META)
                            .color(p.hsr),
                        text(format!("({})", tpl_items.len()))
                            .size(theme::TEXT_META)
                            .color(p.text_muted),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([4, 0]),
            );
            col = col.push(
                row![
                    text(sas::COL_LINE).size(theme::TEXT_META).color(p.text_muted).width(Length::Fixed(48.0)),
                    text(sas::COL_VAR).size(theme::TEXT_META).color(p.text_muted).width(Length::Fixed(125.0)),
                    text(sas::COL_SOURCE_EN).size(theme::TEXT_META).color(p.text_muted).width(FillPortion(4)),
                    text(sas::COL_TARGET_VI).size(theme::TEXT_META).color(p.text_muted).width(FillPortion(5)),
                ]
                .spacing(10),
            );
            for (idx, t) in tpl_items {
                let badge_col = if t.applied { p.success } else { p.accent };
                let mut input_row = row![
                    container(underline_input(
                        p,
                        format!("asst_tpl_{idx}"),
                        sas::PLACEHOLDER_TEMPLATE_VI,
                        &t.draft_vi,
                        move |v| AssistantMsg::TemplateDraftChanged(idx, v),
                    ))
                    .width(Fill),
                ]
                .spacing(4)
                .align_y(Alignment::Center);
                if is_manual {
                    let can_run = ai_running.is_none() && t.draft_vi.trim().is_empty();
                    input_row = input_row.push(ai_row_btn(p, AssistantAiBlock::Templates, idx, can_run, t.ai_filled));
                }
                col = col.push(
                    row![
                        container(line_badge(p, format!("#{}", t.line_number), badge_col))
                            .width(Length::Fixed(48.0)),
                        text(&t.param_key)
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_CONTROL)
                            .color(p.accent)
                            .width(Length::Fixed(125.0)),
                        text(&t.source_val)
                            .size(theme::TEXT_CONTROL)
                            .color(p.text_primary)
                            .width(FillPortion(4)),
                        container(input_row).width(FillPortion(5)),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                );
            }
        }
    }
    col.into()
}

fn view_auto_rules_content<'a>(
    p: Palette,
    scan: &'a AssistantScan,
    ai_running: Option<(AssistantAiBlock, usize, usize)>,
) -> Element<'a, AssistantMsg> {
    if scan.auto_rules.is_empty() {
        return text(sas::EMPTY_AUTO_RULES)
            .size(theme::TEXT_CONTROL)
            .color(p.text_secondary)
            .into();
    }
    let empty_cnt = scan
        .auto_rules
        .iter()
        .filter(|a| !a.matched_db && a.draft_vi.trim().is_empty())
        .count();
    let mut col = column![
        row![
            space::horizontal(),
            ai_block_controls(p, AssistantAiBlock::AutoRules, empty_cnt, ai_running),
        ]
        .align_y(Alignment::Center),
        row![
            text(sas::COL_LINE).size(theme::TEXT_META).color(p.text_muted).width(Length::Fixed(48.0)),
            text(sas::COL_TYPE).size(theme::TEXT_META).color(p.text_muted).width(Length::Fixed(125.0)),
            text(sas::COL_SOURCE_EN).size(theme::TEXT_META).color(p.text_muted).width(FillPortion(4)),
            text(sas::COL_TARGET_VI).size(theme::TEXT_META).color(p.text_muted).width(FillPortion(5)),
        ]
        .spacing(10),
    ]
    .spacing(6);
    for (idx, ar) in scan.auto_rules.iter().enumerate() {
        let bcol = parse_hex_color(&ar.badge_color, p.accent);
        let badge_col = if ar.applied { p.success } else { p.accent };
        let can_run = ai_running.is_none() && !ar.matched_db && ar.draft_vi.trim().is_empty();
        let mut input_row = row![
            container(underline_input(
                p,
                format!("asst_ar_{idx}"),
                sas::PLACEHOLDER_AUTO_VI,
                &ar.draft_vi,
                move |v| AssistantMsg::AutoRuleDraftChanged(idx, v),
            ))
            .width(Fill),
        ]
        .spacing(4)
        .align_y(Alignment::Center);
        if !ar.matched_db {
            input_row = input_row.push(ai_row_btn(p, AssistantAiBlock::AutoRules, idx, can_run, ar.ai_filled));
        }
        col = col.push(
            row![
                container(line_badge(p, format!("#{}", ar.line_number), badge_col))
                    .width(Length::Fixed(48.0)),
                container(
                    container(
                        text(&ar.badge)
                            .font(theme::FONT_SEMIBOLD)
                            .size(theme::TEXT_META)
                            .color(bcol),
                    )
                    .padding([3, 9])
                    .style(theme::pill_badge_style(p.bg_elevated, bcol, bcol)),
                )
                .width(Length::Fixed(125.0)),
                text(&ar.source_text)
                    .size(theme::TEXT_CONTROL)
                    .color(p.text_primary)
                    .width(FillPortion(4)),
                container(input_row).width(FillPortion(5)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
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
    let mut col = column![
        container(
            row![
                Icon::Alert.view(13.0, p.warning),
                text(ether_core::strings::core_ai::ACCURACY_WARNING)
                    .size(theme::TEXT_META)
                    .color(p.warning),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([7, 11])
        .width(Fill)
        .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
    ]
    .spacing(14);

    // Floating active drag banner (pure-Iced drag-drop + mouse-wheel 1..=15 words)
    if let Some(drag) = props.dragging_pill {
        let wc = drag.word_count.to_string();
        col = col.push(
            container(
                row![
                    Icon::Flag.view(15.0, p.accent),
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
        let ref_empty_cnt = props.scan.refs.iter().filter(|r| r.draft_vi.trim().is_empty()).count();
        let mut ref_list = column![
            row![
                space::horizontal(),
                ai_block_controls(p, AssistantAiBlock::Refs, ref_empty_cnt, props.ai_running),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(8);
        for (idx, r) in props.scan.refs.iter().enumerate() {
            let can_run = props.ai_running.is_none() && r.draft_vi.trim().is_empty();
            ref_list = ref_list.push(
                column![
                    text(format!("<ref #{}> {}", r.index + 1, r.inner_en))
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_secondary),
                    row![
                        text_input(sas::REFS_PLACEHOLDER, &r.draft_vi)
                            .on_input(move |v| AssistantMsg::RefDraftChanged(idx, v))
                            .padding([7, 11])
                            .size(theme::TEXT_CONTROL)
                            .style(theme::input_style(p))
                            .width(Fill),
                        ai_row_btn(p, AssistantAiBlock::Refs, idx, can_run, r.ai_filled),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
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
    let prose_empty_cnt = props.scan.prose.iter().filter(|p| p.draft_vi.trim().is_empty()).count();
    let mut prose_hdr = row![
        text(strings::fmt(sas::PROSE_HEADER, &[("count", &pcnt)]))
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_SECTION_TITLE)
            .color(p.text_primary),
        space::horizontal(),
        ai_block_controls(p, AssistantAiBlock::Prose, prose_empty_cnt, props.ai_running),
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
                    ai_row_btn(
                        p,
                        AssistantAiBlock::Prose,
                        idx,
                        props.ai_running.is_none() && item.draft_vi.trim().is_empty(),
                        item.ai_filled,
                    ),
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
