use iced::mouse;
use iced::widget::canvas::{Frame, Geometry, Text};
use iced::widget::{
    button, canvas, column, container, row, scrollable, space, text, text_editor, text_input,
};
use iced::{Alignment, Element, Fill, FillPortion, Length, Point, Rectangle, Renderer, Theme};

use ether_core::fandom_api::{WikiPageCheckResult, WikiRecentChangeItem};
use ether_core::session::{AssistantState, TabSessionItem};
use ether_core::theme::AppTheme;
use ether_core::wikitext::SyntaxMode;

use crate::highlighter::{
    WikitextHighlightSettings, WikitextHighlighter, find_match_byte_ranges, format_wikitext_span,
};
use crate::icons::Icon;
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewMode {
    EditorOnly,
    Split,
    PreviewOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrapKind {
    Wikilink,
    PipeLink,
    Bold,
    Italic,
}

pub struct EditorTab {
    pub id: i32,
    pub title: String,
    pub title_en: String,
    pub title_vi: String,
    pub game: String,
    pub file_path: Option<String>,
    pub source_content: String,
    pub content: text_editor::Content,
    pub dirty: bool,
    pub undo_stack: Vec<String>,
    pub redo_stack: Vec<String>,
    pub preview_html: Option<String>,
    pub last_parsed_wikitext: String,
    pub last_parsed_game: String,
    pub assistant_state: Option<AssistantState>,
}

impl EditorTab {
    pub fn new(id: i32, game: &str) -> Self {
        Self {
            id,
            title: format!("Chưa tiêu đề-{id}"),
            title_en: String::new(),
            title_vi: String::new(),
            game: game.to_string(),
            file_path: None,
            source_content: String::new(),
            content: text_editor::Content::new(),
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            preview_html: None,
            last_parsed_wikitext: String::new(),
            last_parsed_game: String::new(),
            assistant_state: None,
        }
    }

    pub fn from_session(item: TabSessionItem, fallback_game: &str) -> Self {
        let body = item.content.unwrap_or_default();
        let src = item.source_content.unwrap_or_else(|| body.clone());
        let game = item
            .last_parsed_game
            .clone()
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| fallback_game.to_string());
        Self {
            id: item.id.max(1),
            title: item
                .title
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| format!("Chưa tiêu đề-{}", item.id.max(1))),
            title_en: item.title_en.unwrap_or_default(),
            title_vi: item.title_vi.unwrap_or_default(),
            game,
            file_path: item.file_path.filter(|p| !p.trim().is_empty()),
            source_content: src,
            content: text_editor::Content::with_text(&body),
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            preview_html: item.preview_html,
            last_parsed_wikitext: item.last_parsed_wikitext.unwrap_or_default(),
            last_parsed_game: item.last_parsed_game.unwrap_or_default(),
            assistant_state: item.assistant_state,
        }
    }

    pub fn to_session(&self, is_active: bool) -> TabSessionItem {
        TabSessionItem {
            id: self.id,
            title: Some(self.title.clone()),
            title_vi: Some(self.title_vi.clone()),
            title_en: Some(self.title_en.clone()),
            content: Some(self.content.text()),
            source_content: Some(self.source_content.clone()),
            file_path: self.file_path.clone(),
            preview_html: self.preview_html.clone(),
            last_parsed_wikitext: Some(self.last_parsed_wikitext.clone()),
            last_parsed_game: Some(self.last_parsed_game.clone()),
            is_active,
            is_preview_active: false,
            assistant_state: self.assistant_state.clone(),
        }
    }

    pub fn push_undo_snapshot(&mut self, previous_text: String) {
        if self.undo_stack.last().is_some_and(|s| s == &previous_text) {
            return;
        }
        self.undo_stack.push(previous_text);
        if self.undo_stack.len() > 80 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        let cur = self.content.text();
        self.redo_stack.push(cur);
        self.content = text_editor::Content::with_text(&prev);
        self.dirty = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let cur = self.content.text();
        self.undo_stack.push(cur);
        self.content = text_editor::Content::with_text(&next);
        self.dirty = true;
        true
    }
}

#[derive(Debug, Clone)]
pub enum TranslateMsg {
    // Tabs
    SelectTab(i32),
    NewTab,
    CloseTab(i32),
    // Sidebar controls
    ToggleSidebar,
    SelectGame(String),
    TitleEnChanged(String),
    TitleViChanged(String),
    FetchWikiEn,
    RefreshRecentChanges,
    ClickRecentChange(String),
    // Queue
    OpenQueueModal,
    CloseQueueModal,
    QueueInputAction(text_editor::Action),
    AppendQueueFromInput,
    ClearQueue,
    QueuePrev,
    QueueNext,
    QueueJumpTo(usize),
    QueueRemove(usize),
    // Editor & Formatting
    EditorAction(text_editor::Action),
    SaveActiveTab,
    Undo,
    Redo,
    WrapSelection(WrapKind),
    ToggleSyntaxMode,
    ToggleWordWrap,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    // Find & Replace
    ToggleFindBar,
    FindQueryChanged(String),
    ReplaceQueryChanged(String),
    ToggleFindCaseSensitive,
    ReplaceNext,
    ReplaceAll,
    // Preview & Workspace Modes
    SetPreviewMode(PreviewMode),
    RefreshPreview,
    OpenPreviewInBrowser,
    PreviewBoundsChanged(Rectangle),
    ToggleAssistantMode,
    ToggleLookupDrawer,
    // Publish
    OpenPublishModal,
    ClosePublishModal,
    PublishSummaryChanged(String),
    ConfirmPublish,
    // Bot settings shortcut from status bar
    OpenBotSettings,
}

pub struct TranslateViewProps<'a> {
    pub palette: Palette,
    pub app_theme: AppTheme,
    pub sidebar_open: bool,
    pub tabs: &'a [EditorTab],
    pub active_tab_id: i32,
    pub syntax_mode: SyntaxMode,
    pub word_wrap: bool,
    pub editor_font_size: f32,
    pub editor_line_height: f32,
    pub editor_font_family: &'a str,
    pub preview_mode: PreviewMode,
    pub assistant_active: bool,
    pub lookup_drawer_open: bool,
    pub preview_loading: bool,
    pub preview_error: Option<&'a str>,
    pub webview_unavailable: Option<&'a str>,
    pub fetching_en: bool,
    pub recent_changes: &'a [WikiRecentChangeItem],
    pub recent_changes_loading: bool,
    pub queue: &'a [String],
    pub queue_index: i32,
    pub find_open: bool,
    pub find_query: &'a str,
    pub replace_query: &'a str,
    pub find_case_sensitive: bool,
    pub bot_configured: bool,
    pub bot_user: &'a str,
    pub last_saved_time: &'a str,
}

pub fn find_input_id() -> iced::widget::Id {
    iced::widget::Id::new("translate_find_input")
}

pub fn view_translate<'a>(props: TranslateViewProps<'a>) -> Element<'a, TranslateMsg> {
    let p = props.palette;
    let active_tab = props
        .tabs
        .iter()
        .find(|t| t.id == props.active_tab_id)
        .or_else(|| props.tabs.first());

    let top_tabs = view_tab_strip(p, props.tabs, props.active_tab_id);
    let action_bar = view_action_bar(&props, active_tab);

    let mut center_col = column![top_tabs, action_bar];

    if props.find_open {
        let match_count = active_tab
            .map(|t| count_matches(&t.content.text(), props.find_query, props.find_case_sensitive))
            .unwrap_or(0);
        center_col = center_col.push(view_find_bar(
            p,
            props.find_query,
            props.replace_query,
            props.find_case_sensitive,
            match_count,
        ));
    }

    // Editor + Preview Main Surface
    let editor_el = view_editor_surface(&props, active_tab);
    let preview_el = view_preview_surface(&props, active_tab);

    let workspace: Element<'a, TranslateMsg> = match props.preview_mode {
        PreviewMode::EditorOnly => editor_el,
        PreviewMode::PreviewOnly => preview_el,
        PreviewMode::Split => row![
            container(editor_el).width(FillPortion(1)).height(Fill),
            container(space::vertical().height(Fill))
                .width(Length::Fixed(1.0))
                .style(theme::divider_style(p)),
            container(preview_el).width(FillPortion(1)).height(Fill),
        ]
        .height(Fill)
        .into(),
    };

    center_col = center_col
        .push(container(workspace).width(Fill).height(Fill))
        .push(view_status_bar(&props, active_tab));

    let mut body_row = row![].height(Fill);
    if props.sidebar_open {
        body_row = body_row.push(view_sidebar(&props, active_tab));
        body_row = body_row.push(
            container(space::vertical().height(Fill))
                .width(Length::Fixed(1.0))
                .style(theme::divider_style(p)),
        );
    }
    body_row = body_row.push(container(center_col).width(Fill).height(Fill));

    body_row.into()
}

fn view_sidebar<'a>(
    props: &TranslateViewProps<'a>,
    active_tab: Option<&'a EditorTab>,
) -> Element<'a, TranslateMsg> {
    let p = props.palette;
    let game = active_tab.map(|t| t.game.as_str()).unwrap_or("hsr");
    let title_en = active_tab.map(|t| t.title_en.as_str()).unwrap_or("");
    let title_vi = active_tab.map(|t| t.title_vi.as_str()).unwrap_or("");

    let game_btn = |id: &'static str, lbl: &'static str| {
        let active = game.eq_ignore_ascii_case(id);
        button(
            container(text(lbl).font(theme::FONT_SEMIBOLD).size(theme::TEXT_META))
                .width(Fill)
                .align_x(Alignment::Center),
        )
        .width(FillPortion(1))
        .padding([7, 8])
        .on_press(TranslateMsg::SelectGame(id.to_string()))
        .style(theme::segmented_tab_btn(p, active))
    };

    let game_section = column![
        text("Dự án Wiki")
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_META)
            .color(p.text_secondary),
        row![
            game_btn("genshin", "Genshin"),
            game_btn("hsr", "HSR"),
            game_btn("zzz", "ZZZ"),
        ]
        .spacing(5),
    ]
    .spacing(7);

    // EN Fetch + Queue
    let queue_status = if props.queue.is_empty() {
        "Hàng đợi trống".to_string()
    } else {
        let pos = (props.queue_index + 1).clamp(0, props.queue.len() as i32);
        format!("Hàng đợi {pos}/{}", props.queue.len())
    };

    let en_section = column![
        text("Bài viết nguồn (Wiki EN)")
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_META)
            .color(p.text_secondary),
        text_input("Tên bài hoặc dán URL Fandom...", title_en)
            .on_input(TranslateMsg::TitleEnChanged)
            .on_submit(TranslateMsg::FetchWikiEn)
            .padding([8, 11])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
        row![
            button(
                row![
                    Icon::Download.view(15.0, theme::hex(0x09, 0x0d, 0x14)),
                    text(if props.fetching_en { "Đang tải..." } else { "Tải EN" })
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .on_press_maybe((!props.fetching_en).then_some(TranslateMsg::FetchWikiEn))
            .style(theme::primary_btn(p)),
            button(
                row![
                    Icon::List.view(15.0, p.text_primary),
                    text("Hàng đợi").font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 11])
            .on_press(TranslateMsg::OpenQueueModal)
            .style(theme::subtle_btn(p)),
        ]
        .spacing(7),
        row![
            text(queue_status)
                .size(theme::TEXT_META)
                .color(p.text_secondary)
                .width(Fill),
            button(Icon::ChevronLeft.view(15.0, p.text_secondary))
                .padding([4, 8])
                .on_press_maybe((!props.queue.is_empty()).then_some(TranslateMsg::QueuePrev))
                .style(theme::ghost_btn(p, false)),
            button(Icon::ChevronRight.view(15.0, p.text_secondary))
                .padding([4, 8])
                .on_press_maybe((!props.queue.is_empty()).then_some(TranslateMsg::QueueNext))
                .style(theme::ghost_btn(p, false)),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    // VI Title & Publish
    let vi_section = column![
        text("Tiêu đề đích (Wiki VI)")
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_META)
            .color(p.text_secondary),
        text_input("Tên trang tiếng Việt...", title_vi)
            .on_input(TranslateMsg::TitleViChanged)
            .padding([8, 11])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
        button(
            row![
                Icon::Upload.view(15.0, p.text_primary),
                text("Kiểm tra & Xuất bản Wiki VI")
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .padding([9, 12])
        .on_press(TranslateMsg::OpenPublishModal)
        .style(theme::subtle_btn(p)),
    ]
    .spacing(8);

    // Recent Changes live feed
    let rc_header = row![
        text("Thay đổi gần đây (Wiki VI)")
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_META)
            .color(p.text_secondary),
        space::horizontal(),
        button(Icon::Refresh.view(14.0, p.text_secondary))
            .padding(5)
            .on_press_maybe(
                (!props.recent_changes_loading).then_some(TranslateMsg::RefreshRecentChanges),
            )
            .style(theme::ghost_btn(p, false)),
    ]
    .align_y(Alignment::Center);

    let mut rc_list = column![].spacing(6);
    if props.recent_changes_loading && props.recent_changes.is_empty() {
        rc_list = rc_list.push(
            text("Đang tải Recent Changes...")
                .size(theme::TEXT_META)
                .color(p.text_secondary),
        );
    } else if props.recent_changes.is_empty() {
        rc_list = rc_list.push(
            text("Chưa có dữ liệu. Nhấn Làm mới để quét Wiki VI.")
                .size(theme::TEXT_META)
                .color(p.text_secondary),
        );
    } else {
        for item in props.recent_changes.iter().take(12) {
            rc_list = rc_list.push(
                button(
                    column![
                        text(&item.title)
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_CONTROL)
                            .color(p.text_primary),
                        row![
                            text(&item.user).size(theme::TEXT_META).color(p.accent),
                            space::horizontal(),
                            text(item.formatted_time())
                                .size(theme::TEXT_META)
                                .color(p.text_muted),
                        ],
                        text(item.safe_comment())
                            .size(theme::TEXT_META)
                            .color(p.text_secondary),
                    ]
                    .spacing(3),
                )
                .width(Fill)
                .padding([7, 9])
                .on_press(TranslateMsg::ClickRecentChange(item.title.clone()))
                .style(theme::ghost_btn(p, false)),
            );
        }
    }

    let content = column![
        game_section,
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        en_section,
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        vi_section,
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        rc_header,
        scrollable(rc_list)
            .height(Fill)
            .style(theme::thin_scrollable(p)),
    ]
    .spacing(12)
    .padding([14, 14]);

    container(content)
        .width(Length::Fixed(304.0))
        .height(Fill)
        .style(theme::rail_style(p))
        .into()
}

fn view_tab_strip<'a>(
    p: Palette,
    tabs: &'a [EditorTab],
    active_tab_id: i32,
) -> Element<'a, TranslateMsg> {
    let mut tabs_row = row![].spacing(4).align_y(Alignment::Center);

    for tab in tabs {
        let is_active = tab.id == active_tab_id;
        let label = if tab.dirty {
            format!("{} •", tab.title)
        } else {
            tab.title.clone()
        };
        let game_dot_col = p.game_color(&tab.game);

        let tab_pill = row![
            button(
                row![
                    container(space::horizontal())
                        .width(Length::Fixed(6.0))
                        .height(Length::Fixed(6.0))
                        .style(theme::pill_badge_style(game_dot_col, game_dot_col, game_dot_col)),
                    text(label)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL)
                        .color(if is_active { p.text_primary } else { p.text_secondary }),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .padding([6, 11])
            .on_press(TranslateMsg::SelectTab(tab.id))
            .style(theme::segmented_tab_btn(p, is_active)),
            button(Icon::Close.view(13.0, p.text_secondary))
                .padding([6, 6])
                .on_press(TranslateMsg::CloseTab(tab.id))
                .style(theme::ghost_btn(p, false)),
        ]
        .spacing(1)
        .align_y(Alignment::Center);

        tabs_row = tabs_row.push(tab_pill);
    }

    tabs_row = tabs_row.push(
        button(Icon::Plus.view(13.0, p.text_secondary))
            .padding([5, 7])
            .on_press(TranslateMsg::NewTab)
            .style(theme::ghost_btn(p, false)),
    );

    container(
        scrollable(tabs_row)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(3).scroller_width(3),
            ))
            .style(theme::thin_scrollable(p)),
    )
    .width(Fill)
    .padding([5, 10])
    .style(theme::chrome_bar_style(p))
    .into()
}

fn view_action_bar<'a>(
    props: &TranslateViewProps<'a>,
    active_tab: Option<&'a EditorTab>,
) -> Element<'a, TranslateMsg> {
    let p = props.palette;
    let can_undo = active_tab.is_some_and(|t| !t.undo_stack.is_empty());
    let can_redo = active_tab.is_some_and(|t| !t.redo_stack.is_empty());

    let mode_btn = |mode: PreviewMode, icon: Icon, label: &'static str| {
        let active = props.preview_mode == mode;
        button(
            row![
                icon.view(15.0, if active { p.accent } else { p.text_secondary }),
                text(label).font(theme::FONT_MEDIUM).size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .on_press(TranslateMsg::SetPreviewMode(mode))
        .style(theme::segmented_tab_btn(p, active))
    };

    let syntax_label = match props.syntax_mode {
        SyntaxMode::WikiText => "WikiText",
        SyntaxMode::WikiLink => "WikiLink",
    };

    let bar = row![
        button(Icon::Sidebar.view(16.0, if props.sidebar_open { p.accent } else { p.text_secondary }))
            .padding([6, 8])
            .on_press(TranslateMsg::ToggleSidebar)
            .style(theme::ghost_btn(p, props.sidebar_open)),
        button(
            row![Icon::Save.view(15.0, p.text_primary), text("Lưu").font(theme::FONT_MEDIUM).size(theme::TEXT_META)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([6, 11])
        .on_press(TranslateMsg::SaveActiveTab)
        .style(theme::subtle_btn(p)),
        button(Icon::Undo.view(15.0, if can_undo { p.text_primary } else { p.text_muted }))
            .padding([6, 8])
            .on_press_maybe(can_undo.then_some(TranslateMsg::Undo))
            .style(theme::ghost_btn(p, false)),
        button(Icon::Redo.view(15.0, if can_redo { p.text_primary } else { p.text_muted }))
            .padding([6, 8])
            .on_press_maybe(can_redo.then_some(TranslateMsg::Redo))
            .style(theme::ghost_btn(p, false)),
        container(space::vertical().height(18))
            .width(Length::Fixed(1.0))
            .style(theme::divider_style(p)),
        button(text("[[Link]]").size(theme::TEXT_META))
            .padding([5, 8])
            .on_press(TranslateMsg::WrapSelection(WrapKind::Wikilink))
            .style(theme::ghost_btn(p, false)),
        button(text("[[A|B]]").size(theme::TEXT_META))
            .padding([5, 8])
            .on_press(TranslateMsg::WrapSelection(WrapKind::PipeLink))
            .style(theme::ghost_btn(p, false)),
        button(text("'''B'''").size(theme::TEXT_META))
            .padding([5, 8])
            .on_press(TranslateMsg::WrapSelection(WrapKind::Bold))
            .style(theme::ghost_btn(p, false)),
        button(text("''I''").size(theme::TEXT_META))
            .padding([5, 8])
            .on_press(TranslateMsg::WrapSelection(WrapKind::Italic))
            .style(theme::ghost_btn(p, false)),
        button(Icon::Search.view(15.0, if props.find_open { p.accent } else { p.text_secondary }))
            .padding([6, 8])
            .on_press(TranslateMsg::ToggleFindBar)
            .style(theme::ghost_btn(p, props.find_open)),
        button(text(syntax_label).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([5, 9])
            .on_press(TranslateMsg::ToggleSyntaxMode)
            .style(theme::ghost_btn(p, false)),
        button(text(if props.word_wrap { "Wrap" } else { "Số dòng" }).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([5, 9])
            .on_press(TranslateMsg::ToggleWordWrap)
            .style(theme::ghost_btn(p, !props.word_wrap)),
        space::horizontal(),
        button(text("−").size(14))
            .padding([4, 8])
            .on_press(TranslateMsg::ZoomOut)
            .style(theme::ghost_btn(p, false)),
        button(text(format!("{}px", props.editor_font_size.round() as i32)).size(theme::TEXT_META))
            .padding([5, 7])
            .on_press(TranslateMsg::ZoomReset)
            .style(theme::ghost_btn(p, false)),
        button(text("+").size(14))
            .padding([4, 8])
            .on_press(TranslateMsg::ZoomIn)
            .style(theme::ghost_btn(p, false)),
        container(space::vertical().height(18))
            .width(Length::Fixed(1.0))
            .style(theme::divider_style(p)),
        mode_btn(PreviewMode::EditorOnly, Icon::Translate, "Soạn thảo"),
        button(
            row![
                Icon::Sparkles.view(15.0, if props.assistant_active { p.accent } else { p.text_secondary }),
                text("Trợ lý").font(theme::FONT_MEDIUM).size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .on_press(TranslateMsg::ToggleAssistantMode)
        .style(theme::segmented_tab_btn(p, props.assistant_active)),
        mode_btn(PreviewMode::Split, Icon::Columns, "Chia đôi"),
        mode_btn(PreviewMode::PreviewOnly, Icon::Eye, "Xem trước"),
        button(
            row![
                Icon::Book.view(15.0, if props.lookup_drawer_open { p.accent } else { p.text_secondary }),
                text("Tra cứu").font(theme::FONT_MEDIUM).size(theme::TEXT_META),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .on_press(TranslateMsg::ToggleLookupDrawer)
        .style(theme::ghost_btn(p, props.lookup_drawer_open)),
        button(Icon::Refresh.view(15.0, if props.preview_loading { p.accent } else { p.text_secondary }))
            .padding([6, 8])
            .on_press_maybe((!props.preview_loading).then_some(TranslateMsg::RefreshPreview))
            .style(theme::ghost_btn(p, false)),
        button(Icon::ExternalLink.view(15.0, p.text_secondary))
            .padding([6, 8])
            .on_press(TranslateMsg::OpenPreviewInBrowser)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    container(bar)
        .width(Fill)
        .padding([5, 10])
        .style(theme::chrome_bar_style(p))
        .into()
}

fn view_find_bar<'a>(
    p: Palette,
    find_q: &'a str,
    replace_q: &'a str,
    case_sensitive: bool,
    match_count: usize,
) -> Element<'a, TranslateMsg> {
    let badge = if find_q.is_empty() {
        String::new()
    } else {
        format!("{match_count} kết quả")
    };

    let bar = row![
        Icon::Search.view(14.0, p.text_muted),
        text_input("Tìm trong văn bản...", find_q)
            .id(find_input_id())
            .on_input(TranslateMsg::FindQueryChanged)
            .width(Length::Fixed(210.0))
            .padding([5, 8])
            .size(12)
            .style(theme::input_style(p)),
        button(text("Aa").size(11))
            .padding([4, 7])
            .on_press(TranslateMsg::ToggleFindCaseSensitive)
            .style(theme::ghost_btn(p, case_sensitive)),
        text(badge).size(11).color(p.text_muted),
        text_input("Thay bằng...", replace_q)
            .on_input(TranslateMsg::ReplaceQueryChanged)
            .on_submit(TranslateMsg::ReplaceNext)
            .width(Length::Fixed(190.0))
            .padding([5, 8])
            .size(12)
            .style(theme::input_style(p)),
        button(text("Thay 1").size(11))
            .padding([5, 9])
            .on_press(TranslateMsg::ReplaceNext)
            .style(theme::subtle_btn(p)),
        button(text("Thay tất cả").size(11))
            .padding([5, 9])
            .on_press(TranslateMsg::ReplaceAll)
            .style(theme::subtle_btn(p)),
        space::horizontal(),
        button(Icon::Close.view(13.0, p.text_secondary))
            .padding([4, 6])
            .on_press(TranslateMsg::ToggleFindBar)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(bar)
        .width(Fill)
        .padding([6, 12])
        .style(theme::chrome_bar_style(p))
        .into()
}

fn view_editor_surface<'a>(
    props: &TranslateViewProps<'a>,
    active_tab: Option<&'a EditorTab>,
) -> Element<'a, TranslateMsg> {
    let p = props.palette;
    let Some(tab) = active_tab else {
        return container(text("Nhấn + để tạo tab mới.").size(13).color(p.text_muted))
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into();
    };

    let hl_settings = WikitextHighlightSettings {
        theme: props.app_theme,
        mode: props.syntax_mode,
        search_query: if props.find_open {
            props.find_query.to_string()
        } else {
            String::new()
        },
        search_case_sensitive: props.find_case_sensitive,
        font_family: props.editor_font_family.to_string(),
    };

    let ed_font = theme::editor_font(props.editor_font_family);
    let base_editor = text_editor(&tab.content)
        .placeholder("Dán mã nguồn Wikitext hoặc nhập tiêu đề Wiki EN ở thanh bên rồi nhấn Tải EN...")
        .on_action(TranslateMsg::EditorAction)
        .font(ed_font)
        .size(props.editor_font_size)
        .line_height(props.editor_line_height)
        .padding([12, 14])
        .highlight_with::<WikitextHighlighter>(hl_settings, format_wikitext_span)
        .style(theme::text_editor_style(p));

    if props.word_wrap {
        // Word-wrap mode: smooth internal editor scroll (ideal for long Vietnamese prose paragraphs)
        container(base_editor.height(Fill))
            .width(Fill)
            .height(Fill)
            .style(theme::card_style(p))
            .into()
    } else {
        // Lockstep line-number gutter mode (no-wrap so every line number aligns 1:1 with text baseline)
        let lines = tab.content.line_count().max(1);
        let mut nums = String::with_capacity(lines * 5);
        for n in 1..=lines {
            use std::fmt::Write as _;
            if n > 1 {
                nums.push('\n');
            }
            let _ = write!(&mut nums, "{n:>4}");
        }
        let gutter = container(
            text(nums)
                .font(ed_font)
                .size(props.editor_font_size)
                .line_height(props.editor_line_height)
                .color(p.text_muted),
        )
        .padding([12, 8])
        .width(Length::Fixed(52.0));

        let locked = row![
            gutter,
            container(space::vertical().height(Fill))
                .width(Length::Fixed(1.0))
                .style(theme::divider_style(p)),
            base_editor
                .wrapping(iced::widget::text::Wrapping::None)
                .height(Length::Shrink)
                .min_height(600.0),
        ];

        container(
            scrollable(locked)
                .width(Fill)
                .height(Fill)
                .style(theme::thin_scrollable(p)),
        )
        .width(Fill)
        .height(Fill)
        .style(theme::card_style(p))
        .into()
    }
}

/// Canvas slot that tracks exact layout bounds `(x, y, width, height)` for positioning the child WebView2 HWND,
/// and renders a clear status/fallback view underneath when WebView2 is loading or unavailable.
struct PreviewAnchor {
    palette: Palette,
    status_text: String,
}

#[derive(Default)]
struct PreviewAnchorState {
    last_bounds: Option<(i32, i32, i32, i32)>,
}

impl canvas::Program<TranslateMsg> for PreviewAnchor {
    type State = PreviewAnchorState;

    fn update(
        &self,
        state: &mut Self::State,
        _event: &canvas::Event,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Option<canvas::Action<TranslateMsg>> {
        let key = (
            bounds.x.round() as i32,
            bounds.y.round() as i32,
            bounds.width.round() as i32,
            bounds.height.round() as i32,
        );
        if state.last_bounds != Some(key) && bounds.width >= 20.0 && bounds.height >= 20.0 {
            state.last_bounds = Some(key);
            return Some(canvas::Action::publish(TranslateMsg::PreviewBoundsChanged(bounds)));
        }
        None
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.palette.bg_surface);
        frame.fill_text(Text {
            content: self.status_text.clone(),
            position: Point::new(24.0, 28.0),
            color: self.palette.text_secondary,
            size: 13.0.into(),
            ..Text::default()
        });
        vec![frame.into_geometry()]
    }
}

fn view_preview_surface<'a>(
    props: &TranslateViewProps<'a>,
    active_tab: Option<&'a EditorTab>,
) -> Element<'a, TranslateMsg> {
    let p = props.palette;

    if let Some(err) = props.webview_unavailable {
        return container(
            column![
                Icon::Alert.view(24.0, p.warning),
                text("WebView2 Runtime chưa khả dụng trên máy này")
                    .size(15)
                    .color(p.text_primary),
                text(err).size(12).color(p.text_secondary),
                row![
                    button(
                        row![
                            Icon::ExternalLink.view(13.0, theme::hex(0x09, 0x0d, 0x14)),
                            text("Mở bản xem trước trên trình duyệt").size(12),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([8, 14])
                    .on_press(TranslateMsg::OpenPreviewInBrowser)
                    .style(theme::primary_btn(p)),
                    button(text("Làm mới HTML (Ctrl+Shift+P)").size(12))
                        .padding([8, 12])
                        .on_press(TranslateMsg::RefreshPreview)
                        .style(theme::subtle_btn(p)),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .max_width(480),
        )
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::card_style(p))
        .into();
    }

    let status_text = if props.preview_loading {
        "Đang gọi Fandom action=parse để dựng bản xem trước...".to_string()
    } else if let Some(err) = props.preview_error {
        format!("Lỗi xem trước: {err}")
    } else if active_tab.and_then(|t| t.preview_html.as_ref()).is_some() {
        "Khung xem trước Fandom WebView2 đang hoạt động...".to_string()
    } else {
        "Nhấn Làm mới (Ctrl+Shift+P) để tải bản xem trước HTML Fandom.".to_string()
    };

    canvas(PreviewAnchor {
        palette: p,
        status_text,
    })
    .width(Fill)
    .height(Fill)
    .into()
}

fn view_status_bar<'a>(
    props: &TranslateViewProps<'a>,
    active_tab: Option<&'a EditorTab>,
) -> Element<'a, TranslateMsg> {
    let p = props.palette;
    let (line, col, total_lines, chars) = active_tab
        .map(|t| {
            let cur = t.content.cursor().position;
            let text_len = t.content.text().chars().count();
            (cur.line + 1, cur.column + 1, t.content.line_count().max(1), text_len)
        })
        .unwrap_or((1, 1, 1, 0));

    let bot_color = if props.bot_configured {
        p.success
    } else {
        p.text_muted
    };
    let bot_label = if props.bot_configured {
        format!("Bot: {}", props.bot_user)
    } else {
        "Chưa cấu hình BotPassword".to_string()
    };

    let saved_label = if props.last_saved_time.is_empty() {
        "Tự động lưu sẵn sàng".to_string()
    } else {
        format!("Đã lưu phiên {}", props.last_saved_time)
    };

    let preview_label = match props.preview_mode {
        PreviewMode::EditorOnly => "Soạn thảo",
        PreviewMode::Split => "Chia đôi (WebView2)",
        PreviewMode::PreviewOnly => "Xem trước (WebView2)",
    };

    let bar = row![
        button(
            row![
                Icon::Key.view(13.0, bot_color),
                text(bot_label).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(bot_color),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([3, 7])
        .on_press(TranslateMsg::OpenBotSettings)
        .style(theme::ghost_btn(p, false)),
        text("·").size(theme::TEXT_META).color(p.text_muted),
        text(saved_label).size(theme::TEXT_META).color(p.text_secondary),
        space::horizontal(),
        text(preview_label).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.accent),
        text("·").size(theme::TEXT_META).color(p.text_muted),
        text(format!("Dòng {line}/{total_lines}, Cột {col} · {chars} ký tự"))
            .size(theme::TEXT_META)
            .color(p.text_secondary),
    ]
    .spacing(9)
    .align_y(Alignment::Center);

    container(bar)
        .width(Fill)
        .height(Length::Fixed(34.0))
        .padding([0, 14])
        .align_y(Alignment::Center)
        .style(theme::chrome_bar_style(p))
        .into()
}

// ---------- Batch Translation Queue Modal ----------

pub fn view_queue_modal<'a>(
    p: Palette,
    input: &'a text_editor::Content,
    queue: &'a [String],
    queue_index: i32,
) -> Element<'a, TranslateMsg> {
    let header = row![
        Icon::List.view(17.0, p.accent),
        text(format!("Hàng đợi dịch nhiều bài ({})", queue.len()))
            .size(15)
            .color(p.text_primary),
        space::horizontal(),
        button(Icon::Close.view(15.0, p.text_secondary))
            .padding(6)
            .on_press(TranslateMsg::CloseQueueModal)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let paste_box = text_editor(input)
        .placeholder("Dán danh sách tên bài viết, link Fandom (/wiki/...), [[Wikilink]], Markdown link hoặc dòng Navbox ngăn cách bằng • / · / ;")
        .on_action(TranslateMsg::QueueInputAction)
        .height(Length::Fixed(110.0))
        .padding([8, 10])
        .size(12)
        .style(theme::text_editor_style(p));

    let mut list_col = column![].spacing(3);
    if queue.is_empty() {
        list_col = list_col.push(
            container(text("Hàng đợi hiện đang trống.").size(12).color(p.text_muted))
                .padding([18, 6]),
        );
    } else {
        for (idx, title) in queue.iter().enumerate() {
            let is_cur = idx as i32 == queue_index;
            list_col = list_col.push(
                row![
                    button(
                        row![
                            text(format!("{}.", idx + 1))
                                .size(11)
                                .color(if is_cur { p.accent } else { p.text_muted }),
                            text(title)
                                .size(12)
                                .color(p.text_primary)
                                .width(Fill),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .width(Fill)
                    .padding([6, 8])
                    .on_press(TranslateMsg::QueueJumpTo(idx))
                    .style(theme::ghost_btn(p, is_cur)),
                    button(Icon::Close.view(12.0, p.text_muted))
                        .padding([5, 6])
                        .on_press(TranslateMsg::QueueRemove(idx))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
        }
    }

    let dialog = container(
        column![
            header,
            paste_box,
            row![
                button(text("Thêm vào hàng đợi").size(12))
                    .padding([6, 12])
                    .on_press(TranslateMsg::AppendQueueFromInput)
                    .style(theme::primary_btn(p)),
                button(text("Xóa hết hàng đợi").size(12))
                    .padding([6, 12])
                    .on_press_maybe((!queue.is_empty()).then_some(TranslateMsg::ClearQueue))
                    .style(theme::danger_btn(p)),
                space::horizontal(),
                text("Bấm tên bài bên dưới để tải ngay")
                    .size(11)
                    .color(p.text_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
            scrollable(list_col)
                .height(Length::Fixed(210.0))
                .style(theme::thin_scrollable(p)),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(580.0))
    .padding([16, 18])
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

// ---------- Publish to Wiki VI Modal ----------

#[allow(clippy::too_many_arguments)]
pub fn view_publish_modal<'a>(
    p: Palette,
    game: &str,
    title_vi: &str,
    summary: &'a str,
    bot_user: &'a str,
    bot_configured: bool,
    checking_page: bool,
    page_check: Option<&'a WikiPageCheckResult>,
    publishing: bool,
    publish_feedback: Option<&'a (bool, String)>,
) -> Element<'a, TranslateMsg> {
    let header = row![
        Icon::Upload.view(17.0, p.accent),
        text("Xuất bản lên Fandom Wiki VI").size(15).color(p.text_primary),
        space::horizontal(),
        button(Icon::Close.view(15.0, p.text_secondary))
            .padding(6)
            .on_press(TranslateMsg::ClosePublishModal)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let check_banner: Element<'a, TranslateMsg> = if checking_page {
        container(text("Đang kiểm tra trạng thái trang trên Wiki VI...").size(12).color(p.text_secondary))
            .padding([9, 12])
            .width(Fill)
            .style(theme::pill_badge_style(p.bg_elevated, p.border, p.text_secondary))
            .into()
    } else if let Some(chk) = page_check {
        if chk.check_failed {
            container(
                row![
                    Icon::Alert.view(14.0, p.warning),
                    text("Không kiểm tra được trang trước khi đăng (vẫn có thể thử xuất bản).")
                        .size(12)
                        .color(p.warning),
                ]
                .spacing(8),
            )
            .padding([9, 12])
            .width(Fill)
            .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning))
            .into()
        } else if chk.exists {
            let ts = chk.base_timestamp.as_deref().unwrap_or("không rõ");
            container(
                row![
                    Icon::Alert.view(14.0, p.warning),
                    text(format!(
                        "Trang ĐÃ TỒN TẠI trên Wiki VI (bản sửa cuối: {ts}). Sẽ gửi kèm basetimestamp chống ghi đè xung đột."
                    ))
                    .size(12)
                    .color(p.warning),
                ]
                .spacing(8),
            )
            .padding([9, 12])
            .width(Fill)
            .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning))
            .into()
        } else {
            container(
                row![
                    Icon::Check.view(14.0, p.success),
                    text("Trang CHƯA TỒN TẠI — sẽ tạo mới bài viết trên Wiki VI.")
                        .size(12)
                        .color(p.success),
                ]
                .spacing(8),
            )
            .padding([9, 12])
            .width(Fill)
            .style(theme::pill_badge_style(p.success_soft, p.success, p.success))
            .into()
        }
    } else {
        space::vertical().height(0).into()
    };

    let mut body = column![
        header,
        row![
            text("Wiki đích:").size(12).color(p.text_muted),
            text(format!("{} · {}", game.to_uppercase(), if title_vi.trim().is_empty() { "(chưa nhập tiêu đề VI)" } else { title_vi.trim() }))
                .size(12)
                .color(p.text_primary),
        ]
        .spacing(8),
        row![
            text("Tài khoản Bot:").size(12).color(p.text_muted),
            text(if bot_configured { bot_user } else { "Chưa cấu hình (mở Cài đặt -> BotPassword)" })
                .size(12)
                .color(if bot_configured { p.success } else { p.danger }),
        ]
        .spacing(8),
        check_banner,
        column![
            text("Tóm tắt chỉnh sửa (Edit summary)").size(12).color(p.text_secondary),
            text_input("Xuất bản bởi Ether Editor", summary)
                .on_input(TranslateMsg::PublishSummaryChanged)
                .on_submit(TranslateMsg::ConfirmPublish)
                .padding([8, 10])
                .size(13)
                .style(theme::input_style(p)),
        ]
        .spacing(5),
    ]
    .spacing(12);

    if let Some((ok, msg)) = publish_feedback {
        let (bg, col, icon) = if *ok {
            (p.success_soft, p.success, Icon::Check)
        } else {
            (p.danger_soft, p.danger, Icon::Alert)
        };
        body = body.push(
            container(
                row![icon.view(14.0, col), text(msg.as_str()).size(12).color(col)]
                    .spacing(8)
                    .align_y(Alignment::Center),
            )
            .padding([9, 12])
            .width(Fill)
            .style(theme::pill_badge_style(bg, col, col)),
        );
    }

    let can_publish = bot_configured && !title_vi.trim().is_empty() && !publishing && !checking_page;
    body = body.push(
        row![
            button(text("Cài đặt BotPassword").size(12))
                .padding([7, 12])
                .on_press(TranslateMsg::OpenBotSettings)
                .style(theme::ghost_btn(p, false)),
            space::horizontal(),
            button(text("Đóng").size(12))
                .padding([7, 14])
                .on_press(TranslateMsg::ClosePublishModal)
                .style(theme::subtle_btn(p)),
            button(text(if publishing { "Đang xuất bản..." } else { "Xác nhận xuất bản" }).size(12))
                .padding([7, 16])
                .on_press_maybe(can_publish.then_some(TranslateMsg::ConfirmPublish))
                .style(theme::primary_btn(p)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );

    let dialog = container(body)
        .width(Length::Fixed(520.0))
        .padding([18, 20])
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

pub fn count_matches(text: &str, query: &str, case_sensitive: bool) -> usize {
    if query.is_empty() {
        return 0;
    }
    text.lines()
        .map(|l| find_match_byte_ranges(l, query, case_sensitive).len())
        .sum()
}

pub fn replace_first_occurrence(
    text: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
) -> Option<String> {
    if query.is_empty() {
        return None;
    }
    let ranges = find_match_byte_ranges(text, query, case_sensitive);
    let first = ranges.first()?;
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..first.start]);
    out.push_str(replacement);
    out.push_str(&text[first.end..]);
    Some(out)
}

pub fn replace_all_occurrences(
    text: &str,
    query: &str,
    replacement: &str,
    case_sensitive: bool,
) -> (String, usize) {
    if query.is_empty() {
        return (text.to_string(), 0);
    }
    let ranges = find_match_byte_ranges(text, query, case_sensitive);
    if ranges.is_empty() {
        return (text.to_string(), 0);
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    let count = ranges.len();
    for r in ranges {
        out.push_str(&text[last..r.start]);
        out.push_str(replacement);
        last = r.end;
    }
    out.push_str(&text[last..]);
    (out, count)
}
