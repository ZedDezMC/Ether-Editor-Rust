use iced::mouse;
use iced::widget::canvas::{Frame, Geometry, Text};
use iced::widget::{
    button, canvas, column, container, mouse_area, opaque, row, scrollable, space, stack, text,
    text_editor, text_input,
};
use iced::{Alignment, Element, Fill, FillPortion, Length, Point, Rectangle, Renderer, Theme};

use ether_core::fandom_api::{WikiPageCheckResult, WikiRecentChangeItem};
use ether_core::lint::{LintReport, LintSeverity};
use ether_core::session::{AssistantState, TabSessionItem};
use ether_core::strings::{self, app as sa, common as sc, tooltips as stip, translate as st};
use ether_core::theme::AppTheme;
use ether_core::wikitext::SyntaxMode;

use crate::anim::ModalAnim;
use crate::highlighter::{
    WikitextHighlightSettings, WikitextHighlighter, find_match_byte_ranges, format_wikitext_span,
};
use crate::icons::Icon;
use crate::motion_box::{MotionBox, spinner};
use crate::views::assistant::AssistantMsg;
use crate::views::lookup::LookupMsg;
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
    // Cached editor metadata so `view()` never clones `content.text()` per frame.
    pub cached_byte_len: usize,
    pub cached_char_count: usize,
    pub cached_line_count: usize,
    pub cached_gutter_nums: String,
    pub cached_find_query: String,
    pub cached_find_case: bool,
    pub cached_find_count: usize,
    pub last_undo_at: Option<std::time::Instant>,
}

fn build_gutter_nums(lines: usize) -> String {
    let lines = lines.max(1);
    let mut nums = String::with_capacity(lines * 5);
    for n in 1..=lines {
        use std::fmt::Write as _;
        if n > 1 {
            nums.push('\n');
        }
        let _ = write!(&mut nums, "{n:>4}");
    }
    nums
}

impl EditorTab {
    pub fn new(id: i32, game: &str) -> Self {
        let id_s = id.to_string();
        Self {
            id,
            title: strings::fmt(sa::UNTITLED_PREFIX, &[("id", &id_s)]),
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
            cached_byte_len: 0,
            cached_char_count: 0,
            cached_line_count: 1,
            cached_gutter_nums: build_gutter_nums(1),
            cached_find_query: String::new(),
            cached_find_case: false,
            cached_find_count: 0,
            last_undo_at: None,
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
        let content = text_editor::Content::with_text(&body);
        let line_count = content.line_count().max(1);
        Self {
            id: item.id.max(1),
            title: item
                .title
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| {
                    let id_s = item.id.max(1).to_string();
                    strings::fmt(sa::UNTITLED_PREFIX, &[("id", &id_s)])
                }),
            title_en: item.title_en.unwrap_or_default(),
            title_vi: item.title_vi.unwrap_or_default(),
            game,
            file_path: item.file_path.filter(|p| !p.trim().is_empty()),
            source_content: src,
            content,
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            preview_html: item.preview_html,
            last_parsed_wikitext: item.last_parsed_wikitext.unwrap_or_default(),
            last_parsed_game: item.last_parsed_game.unwrap_or_default(),
            assistant_state: item.assistant_state,
            cached_byte_len: body.len(),
            cached_char_count: body.chars().count(),
            cached_line_count: line_count,
            cached_gutter_nums: build_gutter_nums(line_count),
            cached_find_query: String::new(),
            cached_find_case: false,
            cached_find_count: 0,
            last_undo_at: None,
        }
    }

    pub fn refresh_text_caches(&mut self, find_query: Option<&str>, find_case: bool) {
        let lines = self.content.line_count().max(1);
        if lines != self.cached_line_count {
            self.cached_line_count = lines;
            self.cached_gutter_nums = build_gutter_nums(lines);
        }
        let body = self.content.text();
        self.cached_byte_len = body.len();
        self.cached_char_count = body.chars().count();
        if let Some(q) = find_query {
            self.cached_find_query = q.to_string();
            self.cached_find_case = find_case;
            self.cached_find_count = count_matches(&body, q, find_case);
        } else if !self.cached_find_query.is_empty() {
            self.cached_find_count = count_matches(&body, &self.cached_find_query, self.cached_find_case);
        }
    }

    pub fn refresh_find_cache(&mut self, query: &str, case_sensitive: bool) {
        if self.cached_find_query == query && self.cached_find_case == case_sensitive {
            return;
        }
        self.cached_find_query = query.to_string();
        self.cached_find_case = case_sensitive;
        if query.is_empty() {
            self.cached_find_count = 0;
        } else {
            let body = self.content.text();
            self.cached_byte_len = body.len();
            self.cached_char_count = body.chars().count();
            self.cached_find_count = count_matches(&body, query, case_sensitive);
        }
    }

    pub fn set_text_and_refresh(&mut self, text: &str) {
        self.content = text_editor::Content::with_text(text);
        self.cached_byte_len = text.len();
        self.cached_char_count = text.chars().count();
        let lines = self.content.line_count().max(1);
        if lines != self.cached_line_count {
            self.cached_line_count = lines;
            self.cached_gutter_nums = build_gutter_nums(lines);
        }
        if !self.cached_find_query.is_empty() {
            self.cached_find_count = count_matches(text, &self.cached_find_query, self.cached_find_case);
        }
    }

    pub fn maybe_push_undo_snapshot(&mut self, force: bool, max_snapshots: usize) {
        let now = std::time::Instant::now();
        let should_push = force
            || self.undo_stack.is_empty()
            || self
                .last_undo_at
                .is_none_or(|t| now.duration_since(t) >= std::time::Duration::from_millis(800));
        if !should_push {
            return;
        }
        let prev = self.content.text();
        self.push_undo_snapshot_with_limit(prev, max_snapshots);
        self.last_undo_at = Some(now);
    }

    pub fn push_undo_snapshot_with_limit(&mut self, previous_text: String, max_snapshots: usize) {
        if self.undo_stack.last().is_some_and(|s| s == &previous_text) {
            return;
        }
        self.undo_stack.push(previous_text);
        let cap = max_snapshots.max(10);
        while self.undo_stack.len() > cap {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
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
        self.push_undo_snapshot_with_limit(previous_text, 60);
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        let cur = self.content.text();
        self.redo_stack.push(cur);
        self.set_text_and_refresh(&prev);
        self.last_undo_at = None;
        self.dirty = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let cur = self.content.text();
        self.undo_stack.push(cur);
        self.set_text_and_refresh(&next);
        self.last_undo_at = None;
        self.dirty = true;
        true
    }
}

#[derive(Debug, Clone)]
pub enum TranslateMsg {
    // Tabs
    SelectTab(i32),
    HoverTab(Option<i32>),
    TabDragStart(i32),
    NewTab,
    CloseTab(i32),
    Assistant(AssistantMsg),
    Lookup(LookupMsg),
    FocusEditor,
    EditorScrolled(iced::widget::scrollable::Viewport),
    EditorCursorMoved(Point),
    OpenContextMenu,
    CloseContextMenu,
    LookupSelectedInDb,
    AiSelectionAction(ether_core::ai::SelectionAiMode),
    // Sidebar controls
    ToggleSidebar,
    SidebarResizeStart,
    SidebarDividerHover(bool),
    SelectGame(String),
    TitleEnChanged(String),
    TitleViChanged(String),
    FetchWikiEn,
    CheckWikiVi,
    RefreshRecentChanges,
    ClickRecentChange(String),
    OpenRecentChangeUrl(String),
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
    PasteClipboard,
    CutSelection,
    CopySelection,
    SelectAllEditor,
    DeleteSelection,
    Undo,
    Redo,
    WrapSelection(WrapKind),
    ToggleSyntaxMode,
    #[allow(dead_code)]
    ToggleWordWrap,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    OpenLookupGlossary,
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
    OpenPublishedWikiPage,
    QaJumpToLine(usize),
    QaRestoreFilenames,
    // Bot settings shortcut from status bar
    OpenBotSettings,
}

pub struct TranslateViewProps<'a> {
    pub palette: Palette,
    pub app_theme: AppTheme,
    pub sidebar_open: bool,
    pub focus_mode: bool,
    #[allow(dead_code)]
    pub sidebar_width: f32,
    pub resizing_sidebar: bool,
    pub sidebar_divider_hovered: bool,
    pub tabs: &'a [EditorTab],
    pub active_tab_id: i32,
    pub hovered_tab_id: Option<i32>,
    pub dragging_tab_dx: Option<(i32, f32)>,
    pub tab_open_anim: Option<(i32, f32)>,
    pub tab_close_anim: Option<(usize, &'a str, f32)>,
    pub syntax_mode: SyntaxMode,
    pub word_wrap: bool,
    pub low_spec_mode: bool,
    pub editor_font_size: f32,
    pub editor_line_height: f32,
    pub editor_font_family: &'a str,
    pub preview_mode: PreviewMode,
    #[allow(dead_code)]
    pub assistant_active: bool,
    pub assistant_scanning: bool,
    #[allow(dead_code)]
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
    #[allow(dead_code)]
    pub bot_user: &'a str,
    pub last_saved_time: &'a str,
    // Motion
    pub sidebar_t: f32,
    pub find_bar_t: f32,
    pub editor_tab_fade: f32,
    pub assistant_mask: Option<Element<'a, TranslateMsg>>,
    pub assistant_mask_t: f32,
    pub lookup_drawer: Option<Element<'a, TranslateMsg>>,
    pub lookup_drawer_t: f32,
    pub reduced: bool,
    pub spinner_angle: f32,
    pub pulse_alpha: f32,
    pub panels_animating: bool,
}

pub fn find_input_id() -> iced::widget::Id {
    iced::widget::Id::new("translate_find_input")
}

pub fn editor_input_id() -> iced::widget::Id {
    iced::widget::Id::new("translate_wikitext_editor")
}

pub fn editor_scroll_id() -> iced::widget::Id {
    iced::widget::Id::new("translate_editor_scroll")
}

pub fn view_translate<'a>(mut props: TranslateViewProps<'a>) -> Element<'a, TranslateMsg> {
    let p = props.palette;
    let active_tab = props
        .tabs
        .iter()
        .find(|t| t.id == props.active_tab_id)
        .or_else(|| props.tabs.first());

    let top_tabs = view_tab_strip(
        p,
        props.tabs,
        props.active_tab_id,
        props.hovered_tab_id,
        props.dragging_tab_dx,
        props.tab_open_anim,
        props.tab_close_anim,
    );

    let mut center_col = if props.focus_mode || !props.sidebar_open {
        column![top_tabs]
    } else {
        let action_bar = view_action_bar(ActionBarProps {
            palette: p,
            can_undo: active_tab.is_some_and(|t| !t.undo_stack.is_empty()),
            can_redo: active_tab.is_some_and(|t| !t.redo_stack.is_empty()),
            lookup_drawer_open: props.lookup_drawer_open,
            assistant_active: props.assistant_active,
            find_open: props.find_open,
            word_wrap: props.word_wrap,
            preview_mode: props.preview_mode,
            preview_loading: props.preview_loading,
        });
        column![
            action_bar,
            container(space::vertical().height(1))
                .width(Fill)
                .style(theme::divider_style(p)),
            top_tabs,
        ]
    };

    let find_t = props.find_bar_t.clamp(0.0, 1.0);
    if props.find_open || find_t > 0.01 {
        let match_count = active_tab
            .filter(|t| {
                t.cached_find_query == props.find_query
                    && t.cached_find_case == props.find_case_sensitive
            })
            .map(|t| t.cached_find_count)
            .unwrap_or(0);
        let p_find = p.with_alpha(find_t);
        let raw_find = view_find_bar(
            p_find,
            props.find_query,
            props.replace_query,
            props.find_case_sensitive,
            match_count,
        );
        let find_el: Element<'a, TranslateMsg> = if props.reduced || find_t >= 0.995 {
            raw_find
        } else {
            MotionBox::new(raw_find)
                .push_height(46.0 * find_t, 46.0)
                .offset(0.0, (1.0 - find_t) * -8.0)
                .into()
        };
        center_col = center_col.push(find_el);
    }

    // Editor + Preview Main Surface
    let editor_el = view_editor_surface(&props, active_tab);
    let preview_el = view_preview_surface(&props, active_tab);

    let workspace: Element<'a, TranslateMsg> = if props.tabs.is_empty() {
        container(
            column![
                Icon::File.view(36.0, p.text_muted),
                text(st::EMPTY_TABS_TITLE)
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_SECTION_TITLE)
                    .color(p.text_primary),
                text(st::EMPTY_TABS_SUBTITLE)
                    .size(theme::TEXT_BODY)
                    .color(p.text_secondary),
                button(
                    row![
                        Icon::Plus.view(15.0, p.on_accent()),
                        text(st::BTN_NEW_TAB)
                            .font(theme::FONT_SEMIBOLD)
                            .size(theme::TEXT_CONTROL),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([8, 16])
                .on_press(TranslateMsg::NewTab)
                .style(theme::primary_btn(p)),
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
        match props.preview_mode {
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
        }
    };

    let workspace_layer: Element<'a, TranslateMsg> = if let Some(mask) = props.assistant_mask.take() {
        let t = props.assistant_mask_t.clamp(0.0, 1.0);
        let animated_mask: Element<'a, TranslateMsg> = if props.reduced || t >= 0.995 {
            mask
        } else {
            MotionBox::new(mask)
                .offset(0.0, (1.0 - t) * 14.0)
                .into()
        };
        stack![
            container(workspace).width(Fill).height(Fill),
            opaque(animated_mask),
        ]
        .width(Fill)
        .height(Fill)
        .into()
    } else if props.assistant_scanning {
        let freeze = opaque(
            container(
                container(
                    row![
                        spinner(16.0, p.accent, props.spinner_angle, props.reduced, props.pulse_alpha),
                        text(st::ASSISTANT_SCANNING_OVERLAY)
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_CONTROL)
                            .color(p.text_primary),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([10, 18])
                .style(theme::modal_style(p)),
            )
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(theme::backdrop_style(p)),
        );
        stack![
            container(workspace).width(Fill).height(Fill),
            freeze,
        ]
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        container(workspace).width(Fill).height(Fill).into()
    };

    let is_long_article = active_tab
        .map(|t| t.cached_byte_len > 25_000)
        .unwrap_or(false);

    let center_body: Element<'a, TranslateMsg> = if let Some(raw_drawer) = props.lookup_drawer.take() {
        let drawer_t = props.lookup_drawer_t.clamp(0.0, 1.0);
        let p_drawer = p.with_alpha(drawer_t);
        let drawer_animating = !props.reduced && drawer_t > 0.01 && drawer_t < 0.995;
        if drawer_animating && is_long_article {
            let overlay_drawer: Element<'a, TranslateMsg> = MotionBox::new(raw_drawer)
                .offset((1.0 - drawer_t) * 420.0, 0.0)
                .clip(true)
                .into();
            let overlay = container(
                row![
                    space::horizontal(),
                    container(space::vertical().height(Fill))
                        .width(Length::Fixed(1.0))
                        .style(theme::divider_style(p_drawer)),
                    overlay_drawer,
                ]
                .height(Fill),
            )
            .width(Fill)
            .height(Fill);
            stack![container(workspace_layer).width(Fill).height(Fill), overlay]
                .width(Fill)
                .height(Fill)
                .into()
        } else {
            let drawer_el: Element<'a, TranslateMsg> = if props.reduced || drawer_t >= 0.995 {
                raw_drawer
            } else {
                MotionBox::new(raw_drawer)
                    .push_width(420.0 * drawer_t, 420.0)
                    .offset((1.0 - drawer_t) * 16.0, 0.0)
                    .into()
            };
            row![
                container(workspace_layer).width(Fill).height(Fill),
                container(space::vertical().height(Fill))
                    .width(Length::Fixed(1.0))
                    .style(theme::divider_style(p_drawer)),
                drawer_el,
            ]
            .height(Fill)
            .into()
        }
    } else {
        workspace_layer
    };

    center_col = center_col.push(center_body);

    let sb_t = props.sidebar_t.clamp(0.0, 1.0);
    let sb_w = 281.0_f32;
    let sb_animating = !props.reduced && sb_t > 0.01 && sb_t < 0.995;

    let build_splitter = |p_div: Palette, interactive: bool| -> Element<'a, TranslateMsg> {
        let active_div = props.resizing_sidebar || props.sidebar_divider_hovered;
        let line_w = if active_div { 2.0 } else { 1.0 };
        let line_col = if active_div { p_div.accent } else { p_div.border };
        let line = container(space::vertical().height(Fill))
            .width(Length::Fixed(line_w))
            .style(move |_| container::Style {
                background: Some(line_col.into()),
                ..Default::default()
            });
        let hit = container(line)
            .width(Length::Fixed(5.0))
            .height(Fill)
            .align_x(Alignment::Center);
        if interactive {
            mouse_area(hit)
                .interaction(mouse::Interaction::ResizingHorizontally)
                .on_press(TranslateMsg::SidebarResizeStart)
                .on_enter(TranslateMsg::SidebarDividerHover(true))
                .on_exit(TranslateMsg::SidebarDividerHover(false))
                .into()
        } else {
            container(space::vertical().height(Fill))
                .width(Length::Fixed(1.0))
                .style(theme::divider_style(p_div))
                .into()
        }
    };

    let body_area: Element<'a, TranslateMsg> = if sb_animating && is_long_article {
        // Long article reflow guard: slide sidebar as temporary GPU overlay during transition, then lock into push layout.
        let p_sb = p.with_alpha(sb_t);
        let mut sb_props_overlay = view_sidebar(&props, active_tab, p_sb, sb_w);
        sb_props_overlay = MotionBox::new(sb_props_overlay)
            .offset((1.0 - sb_t) * -sb_w, 0.0)
            .clip(true)
            .into();
        let base_row = row![container(center_col).width(Fill).height(Fill)].height(Fill);
        let overlay_layer = container(
            row![sb_props_overlay, build_splitter(p_sb, false)].height(Fill),
        )
        .width(Fill)
        .height(Fill);
        stack![base_row, overlay_layer].width(Fill).height(Fill).into()
    } else {
        let mut body_row = row![].height(Fill);
        if props.sidebar_open || sb_t > 0.01 {
            let p_sb = p.with_alpha(sb_t);
            let raw_sb = view_sidebar(&props, active_tab, p_sb, sb_w);
            let sb_el: Element<'a, TranslateMsg> = if props.reduced || sb_t >= 0.995 {
                raw_sb
            } else {
                MotionBox::new(raw_sb)
                    .push_width(sb_w * sb_t, sb_w)
                    .offset((1.0 - sb_t) * -16.0, 0.0)
                    .into()
            };
            body_row = body_row.push(sb_el);
            body_row = body_row.push(build_splitter(p_sb, false));
        }
        body_row = body_row.push(container(center_col).width(Fill).height(Fill));
        body_row.into()
    };

    column![body_area, view_status_bar(&props, active_tab)]
        .height(Fill)
        .into()
}

fn view_sidebar<'a>(
    props: &TranslateViewProps<'a>,
    active_tab: Option<&'a EditorTab>,
    p: Palette,
    sidebar_width: f32,
) -> Element<'a, TranslateMsg> {
    let game = active_tab.map(|t| t.game.as_str()).unwrap_or("hsr");
    let title_en = active_tab.map(|t| t.title_en.as_str()).unwrap_or("");
    let title_vi = active_tab.map(|t| t.title_vi.as_str()).unwrap_or("");

    let (game_full, cur_idx) = match game.to_ascii_lowercase().as_str() {
        "genshin" | "gi" => (sc::GAME_GENSHIN_FULL, 0usize),
        "zzz" => (sc::GAME_ZZZ_FULL, 2usize),
        _ => (sc::GAME_HSR_FULL, 1usize),
    };
    const GAME_IDS: [&str; 3] = ["genshin", "hsr", "zzz"];
    let prev_game = GAME_IDS[(cur_idx + 2) % 3];
    let next_game = GAME_IDS[(cur_idx + 1) % 3];
    let game_accent = p.game_color(game);

    let game_section = column![
        text(st::SIDEBAR_PROJECT_LABEL)
            .font(theme::FONT_SEMIBOLD)
            .size(13.5)
            .color(p.text_secondary),
        container(
            row![
                button(Icon::ChevronLeft.view(15.0, p.text_secondary))
                    .padding([7, 9])
                    .on_press(TranslateMsg::SelectGame(prev_game.to_string()))
                    .style(theme::ghost_btn(p, false)),
                container(
                    row![
                        container(space::horizontal())
                            .width(Length::Fixed(9.0))
                            .height(Length::Fixed(9.0))
                            .style(theme::pill_badge_style(game_accent, game_accent, game_accent)),
                        text(game_full)
                            .font(theme::FONT_SEMIBOLD)
                            .size(theme::TEXT_BODY)
                            .color(p.text_primary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Fill)
                .align_x(Alignment::Center),
                button(Icon::ChevronRight.view(15.0, p.text_secondary))
                    .padding([7, 9])
                    .on_press(TranslateMsg::SelectGame(next_game.to_string()))
                    .style(theme::ghost_btn(p, false)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding([2, 4])
        .width(Fill)
        .style(theme::subpanel_style(p)),
    ]
    .spacing(6);

    // EN Input (full width) + Queue info (left) & Queue/Download icon buttons (bottom-right)
    let mut en_footer = row![].spacing(5).align_y(Alignment::Center);
    if !props.queue.is_empty() {
        let pos = (props.queue_index + 1).clamp(1, props.queue.len() as i32);
        en_footer = en_footer
            .push(
                text(format!("{pos}/{}", props.queue.len()))
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .color(p.text_secondary),
            )
            .push(
                button(Icon::ChevronLeft.view(13.0, p.text_secondary))
                    .padding([5, 6])
                    .on_press(TranslateMsg::QueuePrev)
                    .style(theme::ghost_btn(p, false)),
            )
            .push(
                button(Icon::ChevronRight.view(13.0, p.text_secondary))
                    .padding([5, 6])
                    .on_press(TranslateMsg::QueueNext)
                    .style(theme::ghost_btn(p, false)),
            );
    }
    en_footer = en_footer
        .push(space::horizontal())
        .push(
            button(Icon::List.view(16.0, p.text_primary))
                .padding([7, 10])
                .on_press(TranslateMsg::OpenQueueModal)
                .style(theme::subtle_btn(p)),
        )
        .push(
            button(if props.fetching_en {
                spinner(
                    16.0,
                    p.on_accent(),
                    props.spinner_angle,
                    props.reduced,
                    props.pulse_alpha,
                )
            } else {
                Icon::Download
                    .view(16.0, p.on_accent())
                    .into()
            })
            .padding([7, 10])
            .on_press_maybe((!props.fetching_en).then_some(TranslateMsg::FetchWikiEn))
            .style(theme::primary_btn(p)),
        );

    let en_section = column![
        text(st::SIDEBAR_EN_LABEL)
            .font(theme::FONT_SEMIBOLD)
            .size(13.5)
            .color(p.text_secondary),
        text_input(st::SIDEBAR_EN_PLACEHOLDER, title_en)
            .on_input(TranslateMsg::TitleEnChanged)
            .on_submit(TranslateMsg::FetchWikiEn)
            .padding([8, 11])
            .size(theme::TEXT_BODY)
            .width(Fill)
            .style(theme::input_style(p)),
        en_footer,
    ]
    .spacing(7);

    // VI Input (full width) + Check & Publish icon buttons (bottom-right)
    let vi_section = column![
        text(st::SIDEBAR_VI_LABEL)
            .font(theme::FONT_SEMIBOLD)
            .size(13.5)
            .color(p.text_secondary),
        text_input(st::SIDEBAR_VI_PLACEHOLDER, title_vi)
            .on_input(TranslateMsg::TitleViChanged)
            .padding([8, 11])
            .size(theme::TEXT_BODY)
            .width(Fill)
            .style(theme::input_style(p)),
        row![
            space::horizontal(),
            button(Icon::Search.view(16.0, p.text_primary))
                .padding([7, 10])
                .on_press_maybe((!title_vi.trim().is_empty()).then_some(TranslateMsg::CheckWikiVi))
                .style(theme::subtle_btn(p)),
            button(Icon::Upload.view(16.0, p.on_accent()))
                .padding([7, 10])
                .on_press(TranslateMsg::OpenPublishModal)
                .style(theme::primary_btn(p)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(7);

    // Recent Changes live feed
    let rc_header = row![
        text(st::SIDEBAR_RECENT_CHANGES)
            .font(theme::FONT_SEMIBOLD)
            .size(13.5)
            .color(p.text_secondary),
        space::horizontal(),
        button(if props.recent_changes_loading {
            spinner(
                15.0,
                p.accent,
                props.spinner_angle,
                props.reduced,
                props.pulse_alpha,
            )
        } else {
            Icon::Refresh.view(15.0, p.text_secondary).into()
        })
        .padding(6)
        .on_press_maybe(
            (!props.recent_changes_loading).then_some(TranslateMsg::RefreshRecentChanges),
        )
        .style(theme::ghost_btn(p, false)),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let mut rc_list = column![].spacing(4).padding(iced::Padding {
        top: 0.0,
        right: 6.0,
        bottom: 6.0,
        left: 12.0,
    });
    if props.recent_changes_loading && props.recent_changes.is_empty() {
        rc_list = rc_list.push(
            row![
                spinner(
                    13.0,
                    p.accent,
                    props.spinner_angle,
                    props.reduced,
                    props.pulse_alpha,
                ),
                text(st::RC_LOADING)
                    .size(theme::TEXT_META)
                    .color(iced::Color {
                        a: p.text_secondary.a * props.pulse_alpha,
                        ..p.text_secondary
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    } else if props.recent_changes.is_empty() {
        rc_list = rc_list.push(
            text(st::RC_EMPTY)
                .size(theme::TEXT_META)
                .color(p.text_secondary),
        );
    } else {
        for item in props.recent_changes {
            rc_list = rc_list.push(
                row![
                    button(
                        column![
                            text(&item.title)
                                .font(theme::FONT_MEDIUM)
                                .size(theme::TEXT_BODY)
                                .color(p.text_primary),
                            row![
                                text(&item.user).size(theme::TEXT_META).color(p.accent),
                                space::horizontal(),
                                text(item.formatted_time())
                                    .size(theme::TEXT_META)
                                    .color(p.text_muted),
                            ],
                        ]
                        .spacing(3),
                    )
                    .width(Fill)
                    .padding([7, 9])
                    .on_press(TranslateMsg::ClickRecentChange(item.title.clone()))
                    .style(theme::ghost_btn(p, false)),
                    button(Icon::ExternalLink.view(14.5, p.text_muted))
                        .padding([7, 7])
                        .on_press(TranslateMsg::OpenRecentChangeUrl(item.title.clone()))
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(2)
                .align_y(Alignment::Center),
            );
        }
    }

    let top_sections = column![
        game_section,
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        en_section,
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        vi_section,
        container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
        rc_header,
    ]
    .spacing(8)
    .padding(iced::Padding {
        top: 10.0,
        right: 12.0,
        bottom: 4.0,
        left: 12.0,
    });

    let content = column![
        top_sections,
        scrollable(rc_list)
            .width(Fill)
            .height(Fill)
            .direction(theme::thin_v_scroll())
            .style(theme::thin_scrollable(p)),
    ]
    .spacing(4);

    container(content)
        .width(Length::Fixed(sidebar_width))
        .height(Fill)
        .style(theme::rail_style(p))
        .into()
}

fn view_tab_strip<'a>(
    p: Palette,
    tabs: &'a [EditorTab],
    active_tab_id: i32,
    hovered_tab_id: Option<i32>,
    dragging_tab_dx: Option<(i32, f32)>,
    tab_open_anim: Option<(i32, f32)>,
    tab_close_anim: Option<(usize, &'a str, f32)>,
) -> Element<'a, TranslateMsg> {
    let mut tabs_row = row![].spacing(0).align_y(Alignment::Center);

    let push_closing_ghost =
        |mut r: iced::widget::Row<'a, TranslateMsg>, title: &str, t: f32| {
            let t_clamped = t.clamp(0.0, 1.0);
            if t_clamped <= 0.01 {
                return r;
            }
            let p_fade = p.with_alpha(t_clamped);
            let ghost_body = container(
                row![
                    Icon::File.view(13.5, p_fade.text_muted),
                    container(
                        text(title.to_string())
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_CONTROL)
                            .color(p_fade.text_secondary)
                            .wrapping(text::Wrapping::None),
                    )
                    .max_width(90)
                    .clip(true),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .width(Length::Fixed(130.0))
            .height(Length::Fixed(35.0))
            .padding([0, 12])
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(p_fade.bg_chrome.into()),
                ..Default::default()
            });
            r = r.push(
                MotionBox::new(ghost_body)
                    .push_width(t_clamped * 130.0, 130.0)
                    .scale(0.88 + 0.12 * t_clamped),
            );
            r = r.push(
                container(space::vertical().height(Length::Fixed(35.0)))
                    .width(Length::Fixed(1.0))
                    .style(theme::divider_style(p_fade)),
            );
            r
        };

    for (idx, tab) in tabs.iter().enumerate() {
        if let Some((close_idx, close_title, close_t)) = tab_close_anim {
            if close_idx == idx {
                tabs_row = push_closing_ghost(tabs_row, close_title, close_t);
            }
        }
        let is_active = tab.id == active_tab_id;
        let is_hovered = hovered_tab_id == Some(tab.id);
        let drag_dx = dragging_tab_dx.and_then(|(id, dx)| (id == tab.id).then_some(dx));
        let is_dragging = drag_dx.is_some();
        let label = if tab.dirty {
            format!("{} *", tab.title)
        } else {
            tab.title.clone()
        };
        let top_bar_col = if is_active || is_dragging {
            p.accent
        } else {
            iced::Color::TRANSPARENT
        };

        let close_btn_style = move |_t: &Theme, status: button::Status| button::Style {
            background: match status {
                button::Status::Hovered => Some(p.bg_hover.into()),
                _ => None,
            },
            text_color: if matches!(status, button::Status::Hovered) || is_active {
                p.text_primary
            } else {
                p.text_muted
            },
            border: iced::Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        };

        let tab_body = row![
            container(
                row![
                    Icon::File.view(13.5, if is_active { p.accent } else { p.text_muted }),
                    container(
                        text(label)
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_CONTROL)
                            .color(if is_active { p.text_primary } else { p.text_secondary })
                            .wrapping(text::Wrapping::None),
                    )
                    .max_width(180)
                    .clip(true),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(35.0))
            .padding(iced::Padding {
                top: 0.0,
                right: 6.0,
                bottom: 0.0,
                left: 12.0,
            })
            .align_y(Alignment::Center),
            container(
                button(
                    container(Icon::Close.view(
                        12.0,
                        if is_active { p.text_secondary } else { p.text_muted },
                    ))
                    .width(Length::Fixed(20.0))
                    .height(Length::Fixed(20.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fixed(20.0))
                .height(Length::Fixed(20.0))
                .padding(0)
                .on_press(TranslateMsg::CloseTab(tab.id))
                .style(close_btn_style),
            )
            .height(Length::Fixed(35.0))
            .padding(iced::Padding {
                top: 0.0,
                right: 6.0,
                bottom: 0.0,
                left: 0.0,
            })
            .align_y(Alignment::Center),
        ]
        .spacing(0)
        .align_y(Alignment::Center);

        let base_tab = container(tab_body)
            .height(Length::Fixed(35.0))
            .style(move |_| container::Style {
                background: Some(
                    if is_dragging {
                        p.bg_elevated
                    } else if is_active {
                        p.bg_surface
                    } else if is_hovered {
                        p.bg_hover
                    } else {
                        p.bg_chrome
                    }
                    .into(),
                ),
                ..Default::default()
            });

        let top_line = container(space::horizontal())
            .width(Fill)
            .height(Length::Fixed(2.0))
            .style(move |_| container::Style {
                background: Some(top_bar_col.into()),
                ..Default::default()
            });

        let cursor_icon = if dragging_tab_dx.is_some() {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::Pointer
        };

        let tab_card: Element<'a, TranslateMsg> = mouse_area(iced::widget::stack![base_tab, top_line])
            .interaction(cursor_icon)
            .on_press(TranslateMsg::TabDragStart(tab.id))
            .on_enter(TranslateMsg::HoverTab(Some(tab.id)))
            .on_exit(TranslateMsg::HoverTab(None))
            .into();

        let tab_card: Element<'a, TranslateMsg> = if let Some(dx) = drag_dx {
            MotionBox::new(tab_card).offset(dx, -1.0).into()
        } else {
            tab_card
        };

        let tab_el: Element<'a, TranslateMsg> =
            if let Some((open_id, open_t)) = tab_open_anim {
                if open_id == tab.id && open_t < 0.998 {
                    let t = open_t.clamp(0.0, 1.0);
                    MotionBox::new(tab_card)
                        .scale(0.88 + 0.12 * t)
                        .offset(0.0, (1.0 - t) * 8.0)
                        .into()
                } else {
                    tab_card
                }
            } else {
                tab_card
            };

        tabs_row = tabs_row.push(tab_el);
        tabs_row = tabs_row.push(
            container(space::vertical().height(Length::Fixed(35.0)))
                .width(Length::Fixed(1.0))
                .style(theme::divider_style(p)),
        );
    }

    if let Some((close_idx, close_title, close_t)) = tab_close_anim {
        if close_idx >= tabs.len() {
            tabs_row = push_closing_ghost(tabs_row, close_title, close_t);
        }
    }

    let add_btn = button(
        container(
            text("+")
                .font(theme::FONT_MEDIUM)
                .size(16.0)
                .color(p.text_secondary),
        )
        .width(Length::Fixed(35.0))
        .height(Length::Fixed(35.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(35.0))
    .height(Length::Fixed(35.0))
    .padding(0)
    .on_press(TranslateMsg::NewTab)
    .style(move |_t: &Theme, status: button::Status| button::Style {
        background: match status {
            button::Status::Hovered => Some(p.bg_hover.into()),
            _ => None,
        },
        text_color: p.text_primary,
        border: iced::Border::default(),
        ..Default::default()
    });
    tabs_row = tabs_row.push(add_btn);

    container(
        scrollable(tabs_row)
            .width(Fill)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new().width(3).scroller_width(3),
            ))
            .style(theme::thin_scrollable(p)),
    )
    .width(Fill)
    .height(Length::Fixed(35.0))
    .padding(0)
    .style(theme::chrome_bar_style(p))
    .into()
}

#[derive(Debug, Clone, Copy)]
pub struct ActionBarProps {
    pub palette: Palette,
    pub can_undo: bool,
    pub can_redo: bool,
    pub lookup_drawer_open: bool,
    pub assistant_active: bool,
    pub find_open: bool,
    pub word_wrap: bool,
    pub preview_mode: PreviewMode,
    pub preview_loading: bool,
}

pub fn view_action_bar<'a>(props: ActionBarProps) -> Element<'a, TranslateMsg> {
    let p = props.palette;
    let can_undo = props.can_undo;
    let can_redo = props.can_redo;

    let big_btn = |icon: Icon, label: &'static str, active: bool, msg: TranslateMsg| {
        let fg = if active { p.accent } else { p.text_primary };
        let ic = if active { p.accent } else { p.text_secondary };
        button(
            row![
                icon.view(15.0, ic),
                text(label)
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_META)
                    .wrapping(text::Wrapping::None)
                    .color(fg),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .on_press(msg)
        .style(theme::ghost_btn(p, active))
    };

    let small_btn = |icon: Element<'a, TranslateMsg>, label: &'static str, enabled: bool, active: bool, msg: TranslateMsg| {
        button(
            row![
                icon,
                text(label)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .wrapping(text::Wrapping::None)
                    .color(if !enabled {
                        p.text_muted
                    } else if active {
                        p.accent
                    } else {
                        p.text_primary
                    }),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([6, 9])
        .on_press_maybe(enabled.then_some(msg))
        .style(theme::ghost_btn(p, active))
    };

    // Group 1: SOẠN THẢO (compact single-row toolbar)
    let g_edit = row![
        big_btn(Icon::Clipboard, st::RIBBON_PASTE, false, TranslateMsg::PasteClipboard),
        small_btn(Icon::Scissors.view(14.0, p.text_secondary).into(), st::RIBBON_CUT, true, false, TranslateMsg::CutSelection),
        small_btn(Icon::Copy.view(14.0, p.text_secondary).into(), st::RIBBON_COPY, true, false, TranslateMsg::CopySelection),
        small_btn(
            Icon::Undo.view(14.0, if can_undo { p.text_secondary } else { p.text_muted }).into(),
            st::RIBBON_UNDO,
            can_undo,
            false,
            TranslateMsg::Undo,
        ),
        small_btn(
            Icon::Redo.view(14.0, if can_redo { p.text_secondary } else { p.text_muted }).into(),
            st::RIBBON_REDO,
            can_redo,
            false,
            TranslateMsg::Redo,
        ),
        small_btn(Icon::Check.view(14.0, p.text_secondary).into(), st::RIBBON_SELECT_ALL, true, false, TranslateMsg::SelectAllEditor),
        small_btn(Icon::Trash.view(14.0, p.text_secondary).into(), st::RIBBON_DELETE, true, false, TranslateMsg::DeleteSelection),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    // Group 2: WIKI
    let g_wiki = row![
        big_btn(
            Icon::Search,
            st::BTN_LOOKUP,
            false,
            TranslateMsg::LookupSelectedInDb,
        ),
        small_btn(
            Icon::ExternalLink.view(14.0, p.text_secondary).into(),
            st::RIBBON_WIKILINK,
            true,
            false,
            TranslateMsg::WrapSelection(WrapKind::Wikilink),
        ),
        small_btn(
            text("<>").font(theme::FONT_BOLD).size(12.0).color(p.text_secondary).into(),
            st::RIBBON_PIPELINK,
            true,
            false,
            TranslateMsg::WrapSelection(WrapKind::PipeLink),
        ),
        small_btn(
            text("B").font(theme::FONT_BOLD).size(13.0).color(p.text_secondary).into(),
            st::RIBBON_BOLD,
            true,
            false,
            TranslateMsg::WrapSelection(WrapKind::Bold),
        ),
        small_btn(
            text("I").font(theme::FONT_SEMIBOLD).size(13.0).color(p.text_secondary).into(),
            st::RIBBON_ITALIC,
            true,
            false,
            TranslateMsg::WrapSelection(WrapKind::Italic),
        ),
        small_btn(
            Icon::Book.view(14.0, p.text_secondary).into(),
            st::RIBBON_GLOSSARY,
            true,
            false,
            TranslateMsg::OpenLookupGlossary,
        ),
        small_btn(
            Icon::Search.view(14.0, if props.find_open { p.accent } else { p.text_secondary }).into(),
            st::RIBBON_FIND_REPLACE,
            true,
            props.find_open,
            TranslateMsg::ToggleFindBar,
        ),
        small_btn(
            Icon::List.view(14.0, if props.word_wrap { p.accent } else { p.text_secondary }).into(),
            st::RIBBON_WORD_WRAP,
            true,
            props.word_wrap,
            TranslateMsg::ToggleWordWrap,
        ),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    // Group 3: HỖ TRỢ
    let g_assist = row![
        big_btn(
            Icon::Sparkles,
            st::MODE_ASSISTANT,
            props.assistant_active,
            TranslateMsg::ToggleAssistantMode,
        ),
        big_btn(
            Icon::Book,
            st::RIBBON_LOOKUP_SIDEBAR,
            props.lookup_drawer_open,
            TranslateMsg::ToggleLookupDrawer,
        ),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    let ribbon_div = || {
        container(space::vertical().height(20))
            .width(Length::Fixed(1.0))
            .style(theme::divider_style(p))
    };

    let groups_row = row![
        g_edit,
        ribbon_div(),
        g_wiki,
        ribbon_div(),
        g_assist,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let groups_scroll = scrollable(groups_row)
        .width(Fill)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(3).scroller_width(3),
        ))
        .style(theme::thin_scrollable(p));

    let mut bar = row![groups_scroll]
        .spacing(8)
        .align_y(Alignment::Center);

    if props.preview_mode != PreviewMode::EditorOnly {
        let utility_right = row![
            theme::with_tooltip(
                button(Icon::Refresh.view(16.0, if props.preview_loading { p.accent } else { p.text_secondary }))
                    .padding([6, 8])
                    .on_press_maybe((!props.preview_loading).then_some(TranslateMsg::RefreshPreview))
                    .style(theme::ghost_btn(p, false)),
                stip::PREVIEW_REFRESH,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
            theme::with_tooltip(
                button(Icon::ExternalLink.view(16.0, p.text_secondary))
                    .padding([6, 8])
                    .on_press(TranslateMsg::OpenPreviewInBrowser)
                    .style(theme::ghost_btn(p, false)),
                stip::PREVIEW_OPEN_BROWSER,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);
        bar = bar.push(utility_right);
    }

    container(bar)
        .width(Fill)
        .height(Length::Fixed(48.0))
        .align_y(Alignment::Center)
        .padding([4, 12])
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
        let cnt = match_count.to_string();
        strings::fmt(st::FIND_MATCHES_COUNT, &[("count", &cnt)])
    };

    let bar = row![
        Icon::Search.view(15.0, p.text_muted),
        text_input(st::FIND_PLACEHOLDER, find_q)
            .id(find_input_id())
            .on_input(TranslateMsg::FindQueryChanged)
            .width(Length::Fixed(220.0))
            .padding([6, 10])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
        button(text("Aa").font(theme::FONT_SEMIBOLD).size(theme::TEXT_META))
            .padding([6, 8])
            .on_press(TranslateMsg::ToggleFindCaseSensitive)
            .style(theme::ghost_btn(p, case_sensitive)),
        text(badge).size(theme::TEXT_META).color(p.text_secondary),
        text_input(st::REPLACE_PLACEHOLDER, replace_q)
            .on_input(TranslateMsg::ReplaceQueryChanged)
            .on_submit(TranslateMsg::ReplaceNext)
            .width(Length::Fixed(200.0))
            .padding([6, 10])
            .size(theme::TEXT_CONTROL)
            .style(theme::input_style(p)),
        button(text(st::BTN_REPLACE_ONE).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([6, 11])
            .on_press(TranslateMsg::ReplaceNext)
            .style(theme::subtle_btn(p)),
        button(text(st::BTN_REPLACE_ALL).font(theme::FONT_MEDIUM).size(theme::TEXT_META))
            .padding([6, 11])
            .on_press(TranslateMsg::ReplaceAll)
            .style(theme::subtle_btn(p)),
        space::horizontal(),
        theme::with_tooltip(
            button(Icon::Close.view(15.0, p.text_secondary))
                .padding([5, 7])
                .on_press(TranslateMsg::ToggleFindBar)
                .style(theme::ghost_btn(p, false)),
            stip::FIND_CLOSE,
            iced::widget::tooltip::Position::Bottom,
            p,
        ),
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
    let tab_alpha = (0.88 + 0.12 * props.editor_tab_fade.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let p = props.palette.with_alpha(tab_alpha);
    let Some(tab) = active_tab else {
        return container(text(st::EDITOR_EMPTY_TABS).size(theme::TEXT_BODY).color(p.text_secondary))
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
    let mut editor = text_editor(&tab.content)
        .id(editor_input_id())
        .placeholder(st::EDITOR_PLACEHOLDER)
        .on_action(TranslateMsg::EditorAction)
        .key_binding(|key_press| {
            use iced::keyboard::key::Named;
            use iced::widget::text_editor::{Binding, Motion};
            if key_press.modifiers.control() && !key_press.modifiers.alt() {
                match key_press.key.as_ref() {
                    iced::keyboard::Key::Named(Named::Backspace) => {
                        return Some(Binding::Sequence(vec![
                            Binding::Select(Motion::WordLeft),
                            Binding::Backspace,
                        ]));
                    }
                    iced::keyboard::Key::Named(Named::Delete) => {
                        return Some(Binding::Sequence(vec![
                            Binding::Select(Motion::WordRight),
                            Binding::Delete,
                        ]));
                    }
                    _ => {}
                }
            }
            Binding::from_key_press(key_press)
        })
        .font(ed_font)
        .size(props.editor_font_size)
        .line_height(props.editor_line_height)
        .padding([14, 16])
        .style(theme::text_editor_style(p))
        .height(Length::Shrink)
        .min_height(400.0);

    if !props.word_wrap {
        editor = editor.wrapping(iced::widget::text::Wrapping::None);
    }

    let editor_el: Element<'a, TranslateMsg> =
        if props.low_spec_mode && tab.cached_byte_len > 25_000 {
            editor.into()
        } else {
            editor
                .highlight_with::<WikitextHighlighter>(hl_settings, format_wikitext_span)
                .into()
        };

    let gutter_w = 58.0_f32;
    let gutter = container(
        text(tab.cached_gutter_nums.as_str())
            .font(ed_font)
            .size(props.editor_font_size)
            .line_height(props.editor_line_height)
            .color(p.text_muted),
    )
    .padding([14, 10])
    .width(Length::Fixed(gutter_w));

    // Only draw the single-line highlight overlay when word wrap is off.
    // When word wrap is on, Iced 0.14's `text_editor` does not expose wrapped visual line offsets,
    // so a logical-line overlay would drift onto the wrong visual row (especially when zoomed in).
    let base_locked = stack![
        row![
            gutter,
            space::horizontal().width(Length::Fixed(1.0)),
            editor_el,
        ],
    ];
    let locked = if props.word_wrap {
        base_locked
    } else {
        let cursor_line = tab.content.cursor().position.line;
        let line_hl_col = iced::Color {
            a: 0.55,
            ..p.bg_hover
        };
        // Render spacer & highlight height using the exact same `text` engine and metrics as
        // `gutter` and `text_editor` so the active-line bar never drifts from the cursor due to
        // fractional line-height rounding (e.g. 14px * 1.6 rounded per line in cosmic-text).
        let mut hl_col = column![];
        if cursor_line > 0 {
            let mut spacer = String::with_capacity(cursor_line * 2);
            for i in 0..cursor_line {
                if i > 0 {
                    spacer.push('\n');
                }
                spacer.push(' ');
            }
            hl_col = hl_col.push(
                text(spacer)
                    .font(ed_font)
                    .size(props.editor_font_size)
                    .line_height(props.editor_line_height)
                    .color(iced::Color::TRANSPARENT),
            );
        }
        hl_col = hl_col.push(
            container(
                text(" ")
                    .font(ed_font)
                    .size(props.editor_font_size)
                    .line_height(props.editor_line_height)
                    .color(iced::Color::TRANSPARENT),
            )
            .width(Fill)
            .style(move |_| container::Style {
                background: Some(line_hl_col.into()),
                ..Default::default()
            }),
        );
        let active_line_layer = container(hl_col).padding([14, 0]).width(Fill);
        base_locked.push_under(active_line_layer)
    };

    // Full-height backdrop guarantees the gutter band and 1px divider always span 100% height down to the Status Bar.
    let full_height_backdrop = row![
        container(space::horizontal())
            .width(Length::Fixed(gutter_w))
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(p.bg_chrome.into()),
                ..Default::default()
            }),
        container(space::vertical().height(Fill))
            .width(Length::Fixed(1.0))
            .style(theme::divider_style(p)),
        container(space::horizontal())
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(p.bg_surface.into()),
                ..Default::default()
            }),
    ]
    .width(Fill)
    .height(Fill);

    let backdrop_hit = mouse_area(full_height_backdrop)
        .interaction(mouse::Interaction::Text)
        .on_press(TranslateMsg::FocusEditor);

    let scroll_layer = scrollable(locked)
        .id(editor_scroll_id())
        .width(Fill)
        .height(Fill)
        .direction(theme::thin_v_scroll())
        .on_scroll(TranslateMsg::EditorScrolled)
        .style(theme::thin_scrollable(p));

    let editor_box = mouse_area(stack![backdrop_hit, scroll_layer])
        .on_move(TranslateMsg::EditorCursorMoved)
        .on_right_press(TranslateMsg::OpenContextMenu);

    container(editor_box)
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(p.bg_surface.into()),
            border: iced::Border {
                color: p.border,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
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
                Icon::Alert.view(26.0, p.warning),
                text(st::PREVIEW_WEBVIEW_MISSING_TITLE)
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_SECTION_TITLE)
                    .color(p.text_primary),
                text(err).size(theme::TEXT_CONTROL).color(p.text_secondary),
                row![
                    button(
                        row![
                            Icon::ExternalLink.view(15.0, p.on_accent()),
                            text(st::PREVIEW_BTN_OPEN_BROWSER).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([9, 15])
                    .on_press(TranslateMsg::OpenPreviewInBrowser)
                    .style(theme::primary_btn(p)),
                    button(text(st::PREVIEW_BTN_REFRESH_HTML).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                        .padding([9, 13])
                        .on_press(TranslateMsg::RefreshPreview)
                        .style(theme::subtle_btn(p)),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .max_width(520),
        )
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::card_style(p))
        .into();
    }

    let status_text = if props.panels_animating {
        st::PREVIEW_ADJUSTING_LAYOUT.to_string()
    } else if props.preview_loading {
        st::PREVIEW_LOADING.to_string()
    } else if let Some(err) = props.preview_error {
        strings::fmt(st::PREVIEW_ERROR, &[("err", err)])
    } else if active_tab.and_then(|t| t.preview_html.as_ref()).is_some() {
        st::PREVIEW_ACTIVE.to_string()
    } else {
        st::PREVIEW_IDLE.to_string()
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
    let (line, col, chars, is_dirty) = active_tab
        .map(|t| {
            let cur = t.content.cursor().position;
            (cur.line + 1, cur.column + 1, t.cached_char_count, t.dirty)
        })
        .unwrap_or((1, 1, 0, false));

    let bot_color = if props.bot_configured {
        p.success
    } else {
        p.danger
    };
    let bot_icon = if props.bot_configured {
        Icon::Check
    } else {
        Icon::Close
    };

    let save_dot_color = if is_dirty { p.warning } else { p.success };
    let saved_label = if is_dirty {
        st::STATUS_UNSAVED.to_string()
    } else if props.last_saved_time.is_empty() {
        st::STATUS_SAVED_SHORT.to_string()
    } else {
        let rel = format_relative_saved_time(props.last_saved_time);
        strings::fmt(st::STATUS_SAVED_SHORT_AT, &[("time", &rel)])
    };

    let (preview_label, next_preview_mode) = match props.preview_mode {
        PreviewMode::EditorOnly => (st::STATUS_MODE_EDITOR, PreviewMode::PreviewOnly),
        PreviewMode::Split => (st::STATUS_MODE_SPLIT_SHORT, PreviewMode::EditorOnly),
        PreviewMode::PreviewOnly => (st::STATUS_MODE_PREVIEW, PreviewMode::EditorOnly),
    };

    let syntax_label = match props.syntax_mode {
        SyntaxMode::WikiText => st::SYNTAX_WIKITEXT,
        SyntaxMode::WikiLink => st::SYNTAX_WIKILINK,
    };

    let zoom_controls = row![
        button(
            text("−")
                .font(theme::FONT_BOLD)
                .size(14.0)
                .color(p.text_secondary),
        )
        .padding([2, 7])
        .on_press(TranslateMsg::ZoomOut)
        .style(theme::ghost_btn(p, false)),
        button(
            text(format!("{}px", props.editor_font_size.round() as i32))
                .font(theme::FONT_MEDIUM)
                .size(13.5)
                .color(p.text_primary),
        )
        .padding([2, 6])
        .on_press(TranslateMsg::ZoomReset)
        .style(theme::ghost_btn(p, false)),
        button(
            text("+")
                .font(theme::FONT_BOLD)
                .size(14.0)
                .color(p.text_secondary),
        )
        .padding([2, 7])
        .on_press(TranslateMsg::ZoomIn)
        .style(theme::ghost_btn(p, false)),
    ]
    .spacing(1)
    .align_y(Alignment::Center);

    let chars_s = chars.to_string();
    let line_s = line.to_string();
    let col_s = col.to_string();
    let bar = row![
        button(
            row![
                text(st::STATUS_BOTPASS_LABEL)
                    .font(theme::FONT_SEMIBOLD)
                    .size(13.5)
                    .color(p.text_primary),
                bot_icon.view(14.0, bot_color),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .on_press(TranslateMsg::OpenBotSettings)
        .style(theme::ghost_btn(p, false)),
        row![
            container(space::horizontal())
                .width(Length::Fixed(8.0))
                .height(Length::Fixed(8.0))
                .style(theme::pill_badge_style(
                    save_dot_color,
                    save_dot_color,
                    save_dot_color
                )),
            text(saved_label)
                .size(13.5)
                .color(p.text_secondary),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        button(
            row![
                Icon::Eye.view(14.5, p.accent),
                text(preview_label)
                    .font(theme::FONT_MEDIUM)
                    .size(13.5)
                    .color(p.text_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([4, 8])
        .on_press(TranslateMsg::SetPreviewMode(next_preview_mode))
        .style(theme::ghost_btn(p, false)),
        space::horizontal(),
        zoom_controls,
        container(space::vertical().height(14))
            .width(Length::Fixed(1.0))
            .style(theme::divider_style(p)),
        text(strings::fmt(st::STATUS_CHARS_COUNT, &[("chars", &chars_s)]))
            .size(13.5)
            .color(p.text_secondary),
        text(strings::fmt(st::STATUS_LINE_COL, &[("line", &line_s), ("col", &col_s)]))
            .size(13.5)
            .color(p.text_secondary),
        button(
            text(syntax_label)
                .font(theme::FONT_SEMIBOLD)
                .size(13.5)
                .color(p.accent),
        )
        .padding([4, 9])
        .on_press(TranslateMsg::ToggleSyntaxMode)
        .style(theme::ghost_btn(p, false)),
    ]
    .spacing(12)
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
    anim: ModalAnim,
    reduced: bool,
    input: &'a text_editor::Content,
    queue: &'a [String],
    queue_index: i32,
) -> Element<'a, TranslateMsg> {
    let p = p.with_alpha(anim.alpha());
    let q_cnt = queue.len().to_string();
    let header = row![
        Icon::List.view(18.0, p.accent),
        text(strings::fmt(st::QUEUE_MODAL_TITLE, &[("count", &q_cnt)]))
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_MODAL_TITLE)
            .color(p.text_primary),
        space::horizontal(),
        button(Icon::Close.view(16.0, p.text_secondary))
            .padding(6)
            .on_press(TranslateMsg::CloseQueueModal)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let paste_box = text_editor(input)
        .placeholder(st::QUEUE_MODAL_PLACEHOLDER)
        .on_action(TranslateMsg::QueueInputAction)
        .height(Length::Fixed(120.0))
        .padding([9, 11])
        .size(theme::TEXT_CONTROL)
        .style(theme::text_editor_style(p));

    let mut list_col = column![].spacing(4);
    if queue.is_empty() {
        list_col = list_col.push(
            container(text(st::QUEUE_MODAL_EMPTY).size(theme::TEXT_BODY).color(p.text_secondary))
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
                button(text(st::QUEUE_BTN_APPEND).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL))
                    .padding([7, 13])
                    .on_press(TranslateMsg::AppendQueueFromInput)
                    .style(theme::primary_btn(p)),
                button(text(st::QUEUE_BTN_CLEAR).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                    .padding([7, 13])
                    .on_press_maybe((!queue.is_empty()).then_some(TranslateMsg::ClearQueue))
                    .style(theme::danger_btn(p)),
                space::horizontal(),
                text(st::QUEUE_HINT_CLICK)
                    .size(theme::TEXT_META)
                    .color(p.text_secondary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
            scrollable(list_col)
                .height(Length::Fixed(210.0))
                .direction(theme::thin_v_scroll())
                .style(theme::thin_scrollable(p)),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(580.0))
    .padding([16, 18])
    .style(theme::modal_style(p));

    let animated_dialog: Element<'a, TranslateMsg> = MotionBox::new(dialog)
        .scale(anim.scale(reduced))
        .offset(0.0, anim.offset_y(12.0, reduced))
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
    .style(theme::backdrop_style(p))
    .into()
}

// ---------- Publish to Wiki VI Modal ----------

#[allow(clippy::too_many_arguments)]
pub fn view_publish_modal<'a>(
    p: Palette,
    anim: ModalAnim,
    reduced: bool,
    spinner_angle: f32,
    pulse_alpha: f32,
    game: &str,
    title_vi: &str,
    content_empty: bool,
    summary: &'a str,
    bot_user: &'a str,
    bot_configured: bool,
    checking_page: bool,
    page_check: Option<&'a WikiPageCheckResult>,
    qa_report: Option<&'a LintReport>,
    publishing: bool,
    publish_feedback: Option<&'a (bool, String)>,
) -> Element<'a, TranslateMsg> {
    let p = p.with_alpha(anim.alpha());
    let header = row![
        Icon::Upload.view(18.0, p.accent),
        text(st::PUBLISH_MODAL_TITLE)
            .font(theme::FONT_BOLD)
            .size(theme::TEXT_MODAL_TITLE)
            .color(p.text_primary),
        space::horizontal(),
        button(Icon::Close.view(16.0, p.text_secondary))
            .padding(6)
            .on_press(TranslateMsg::ClosePublishModal)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let check_banner: Element<'a, TranslateMsg> = if checking_page {
        container(
            row![
                spinner(15.0, p.accent, spinner_angle, reduced, pulse_alpha),
                text(st::PUBLISH_CHECKING)
                    .size(theme::TEXT_CONTROL)
                    .color(p.text_secondary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 13])
        .width(Fill)
        .style(theme::pill_badge_style(p.bg_elevated, p.border, p.text_secondary))
        .into()
    } else if let Some(chk) = page_check {
        if chk.check_failed {
            container(
                row![
                    Icon::Alert.view(15.0, p.warning),
                    text(st::PUBLISH_CHECK_FAILED)
                        .size(theme::TEXT_CONTROL)
                        .color(p.warning),
                ]
                .spacing(8),
            )
            .padding([10, 13])
            .width(Fill)
            .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning))
            .into()
        } else if chk.exists {
            let ts = chk
                .base_timestamp
                .as_deref()
                .unwrap_or(st::PUBLISH_PAGE_UNKNOWN_TS);
            container(
                row![
                    Icon::Alert.view(15.0, p.warning),
                    text(strings::fmt(st::PUBLISH_PAGE_EXISTS, &[("ts", ts)]))
                        .size(theme::TEXT_CONTROL)
                        .color(p.warning),
                ]
                .spacing(8),
            )
            .padding([10, 13])
            .width(Fill)
            .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning))
            .into()
        } else {
            container(
                row![
                    Icon::Check.view(15.0, p.success),
                    text(st::PUBLISH_PAGE_NEW)
                        .size(theme::TEXT_CONTROL)
                        .color(p.success),
                ]
                .spacing(8),
            )
            .padding([10, 13])
            .width(Fill)
            .style(theme::pill_badge_style(p.success_soft, p.success, p.success))
            .into()
        }
    } else {
        space::vertical().height(0).into()
    };

    let mut body = column![
        header,
        container(
            column![
                row![
                    text(st::PUBLISH_TARGET_LABEL)
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_secondary),
                    space::horizontal(),
                    text(format!(
                        "{} · {}",
                        game.to_uppercase(),
                        if title_vi.trim().is_empty() {
                            st::PUBLISH_NO_VI_TITLE
                        } else {
                            title_vi.trim()
                        }
                    ))
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_CONTROL)
                    .color(p.text_primary),
                ]
                .spacing(8),
                row![
                    text(st::PUBLISH_BOT_LABEL)
                        .size(theme::TEXT_CONTROL)
                        .color(p.text_secondary),
                    space::horizontal(),
                    text(if bot_configured {
                        bot_user
                    } else {
                        st::PUBLISH_BOT_UNCONFIGURED
                    })
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_CONTROL)
                    .color(if bot_configured { p.success } else { p.danger }),
                ]
                .spacing(8),
            ]
            .spacing(8),
        )
        .padding([10, 14])
        .width(Fill)
        .style(theme::subpanel_style(p)),
        check_banner,
        view_qa_panel(p, qa_report),
        column![
            text(st::PUBLISH_SUMMARY_LABEL).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.text_secondary),
            text_input(st::PUBLISH_SUMMARY_DEFAULT, summary)
                .on_input(TranslateMsg::PublishSummaryChanged)
                .on_submit(TranslateMsg::ConfirmPublish)
                .padding([9, 12])
                .size(theme::TEXT_BODY)
                .style(theme::input_style(p)),
        ]
        .spacing(6),
    ]
    .spacing(12);

    if content_empty {
        body = body.push(
            container(
                row![
                    Icon::Alert.view(15.0, p.warning),
                    text(st::PUBLISH_CONTENT_EMPTY_HINT)
                        .size(theme::TEXT_CONTROL)
                        .color(p.warning),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 13])
            .width(Fill)
            .style(theme::subpanel_style(p)),
        );
    }

    if let Some((ok, msg)) = publish_feedback {
        let (col, icon) = if *ok {
            (p.success, Icon::Check)
        } else {
            (p.danger, Icon::Alert)
        };
        body = body.push(
            container(
                row![icon.view(15.0, col), text(msg.as_str()).size(theme::TEXT_CONTROL).color(col)]
                    .spacing(8)
                    .align_y(Alignment::Center),
            )
            .padding([10, 13])
            .width(Fill)
            .style(theme::subpanel_style(p)),
        );
    }

    let can_publish =
        bot_configured && !title_vi.trim().is_empty() && !content_empty && !publishing && !checking_page;
    let can_open_page = !title_vi.trim().is_empty()
        && (page_check.is_some_and(|c| c.exists) || publish_feedback.is_some_and(|(ok, _)| *ok));
    let mut footer = row![].spacing(8).align_y(Alignment::Center);
    if !bot_configured {
        footer = footer.push(
            button(text(st::PUBLISH_BTN_BOT_SETTINGS).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                .padding([8, 13])
                .on_press(TranslateMsg::OpenBotSettings)
                .style(theme::ghost_btn(p, false)),
        );
    }
    if can_open_page {
        footer = footer.push(
            button(
                row![
                    Icon::ExternalLink.view(14.0, p.accent),
                    text(st::PUBLISH_BTN_OPEN_WIKI)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_CONTROL)
                        .color(p.accent),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .on_press(TranslateMsg::OpenPublishedWikiPage)
            .style(theme::subtle_btn(p)),
        );
    }
    footer = footer
        .push(space::horizontal())
        .push(
            button(text(sc::CLOSE).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                .padding([8, 15])
                .on_press(TranslateMsg::ClosePublishModal)
                .style(theme::subtle_btn(p)),
        )
        .push(
            button(if publishing {
                row![
                    spinner(
                        14.0,
                        theme::hex(0x09, 0x0d, 0x14),
                        spinner_angle,
                        reduced,
                        pulse_alpha,
                    ),
                    text(st::PUBLISH_BTN_PUBLISHING)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into()
            } else {
                Element::from(
                    text(st::PUBLISH_BTN_CONFIRM)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                )
            })
            .padding([8, 17])
            .on_press_maybe(can_publish.then_some(TranslateMsg::ConfirmPublish))
            .style(theme::primary_btn(p)),
        );
    body = body.push(footer);

    let dialog = container(body)
        .width(Length::Fixed(580.0))
        .padding([18, 20])
        .style(theme::modal_style(p));

    let animated_dialog: Element<'a, TranslateMsg> = MotionBox::new(dialog)
        .scale(anim.scale(reduced))
        .offset(0.0, anim.offset_y(12.0, reduced))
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
    .style(theme::backdrop_style(p))
    .into()
}

fn view_qa_panel<'a>(p: Palette, qa_report: Option<&'a LintReport>) -> Element<'a, TranslateMsg> {
    let Some(report) = qa_report else {
        return space::vertical().height(0).into();
    };

    let err_count = report.error_count();
    let warn_count = report.warning_count();
    let has_fn_mismatch = report.has_filename_mismatch();

    if report.is_clean() {
        return container(
            row![
                Icon::Check.view(15.0, p.success),
                text(st::QA_TITLE)
                    .font(theme::FONT_SEMIBOLD)
                    .size(theme::TEXT_CONTROL)
                    .color(p.text_primary),
                text(st::QA_CLEAN)
                    .size(theme::TEXT_CONTROL)
                    .color(p.success),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([9, 13])
        .width(Fill)
        .style(theme::pill_badge_style(p.success_soft, p.success, p.success))
        .into();
    }

    let mut summary_row = row![
        Icon::Alert.view(
            15.0,
            if err_count > 0 { p.danger } else { p.warning },
        ),
        text(st::QA_TITLE)
            .font(theme::FONT_SEMIBOLD)
            .size(theme::TEXT_CONTROL)
            .color(p.text_primary),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if err_count > 0 {
        let s = err_count.to_string();
        summary_row = summary_row.push(
            container(
                text(strings::fmt(st::QA_SUMMARY_ERRORS, &[("count", &s)]))
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .color(p.danger),
            )
            .padding([2, 8])
            .style(theme::pill_badge_style(p.danger_soft, p.danger, p.danger)),
        );
    }
    if warn_count > 0 {
        let s = warn_count.to_string();
        summary_row = summary_row.push(
            container(
                text(strings::fmt(st::QA_SUMMARY_WARNINGS, &[("count", &s)]))
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .color(p.warning),
            )
            .padding([2, 8])
            .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning)),
        );
    }

    summary_row = summary_row.push(space::horizontal());

    if has_fn_mismatch {
        summary_row = summary_row.push(
            button(
                text(st::QA_BTN_RESTORE_FILENAMES)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .color(p.accent),
            )
            .padding([4, 10])
            .on_press(TranslateMsg::QaRestoreFilenames)
            .style(theme::subtle_btn(p)),
        );
    }

    let mut list_col = column![].spacing(4);

    if err_count > 0 {
        let s = err_count.to_string();
        list_col = list_col.push(
            text(strings::fmt(st::QA_GROUP_ERRORS, &[("count", &s)]))
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_META)
                .color(p.danger),
        );
        for issue in report
            .issues
            .iter()
            .filter(|i| i.severity == LintSeverity::Error)
        {
            list_col = list_col.push(view_qa_issue_row(p, issue.line, &issue.message, p.danger));
        }
    }

    if warn_count > 0 {
        let s = warn_count.to_string();
        list_col = list_col.push(
            text(strings::fmt(st::QA_GROUP_WARNINGS, &[("count", &s)]))
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_META)
                .color(p.warning),
        );
        for issue in report
            .issues
            .iter()
            .filter(|i| i.severity == LintSeverity::Warning)
        {
            list_col = list_col.push(view_qa_issue_row(p, issue.line, &issue.message, p.warning));
        }
    }

    container(
        column![
            summary_row,
            scrollable(list_col)
                .width(Fill)
                .height(Length::Shrink)
                .direction(iced::widget::scrollable::Direction::Vertical(
                    iced::widget::scrollable::Scrollbar::new()
                        .width(6)
                        .scroller_width(6),
                )),
        ]
        .spacing(8),
    )
    .max_height(240.0)
    .padding([10, 13])
    .width(Fill)
    .style(theme::subpanel_style(p))
    .into()
}

fn view_qa_issue_row<'a>(
    p: Palette,
    line: Option<usize>,
    message: &'a str,
    accent: iced::Color,
) -> Element<'a, TranslateMsg> {
    let mut r = row![].spacing(8).align_y(Alignment::Center);
    if let Some(ln) = line {
        let ls = ln.to_string();
        r = r.push(
            container(
                text(strings::fmt(st::QA_LINE_LABEL, &[("line", &ls)]))
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_META)
                    .color(accent),
            )
            .padding([1, 6])
            .style(theme::pill_badge_style(p.bg_surface, p.border, accent)),
        );
    }
    r = r.push(
        text(message)
            .size(theme::TEXT_META)
            .color(p.text_primary)
            .width(Fill),
    );

    if let Some(ln) = line {
        button(r)
            .width(Fill)
            .padding([4, 6])
            .on_press(TranslateMsg::QaJumpToLine(ln))
            .style(theme::ghost_btn(p, false))
            .into()
    } else {
        container(r).width(Fill).padding([4, 6]).into()
    }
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

fn format_relative_saved_time(raw: &str) -> String {
    let Ok(saved) = chrono::NaiveTime::parse_from_str(raw.trim(), "%H:%M:%S") else {
        return raw.to_string();
    };
    let now = chrono::Local::now().time();
    let diff = if now >= saved {
        now.signed_duration_since(saved).num_seconds()
    } else {
        86_400 - saved.signed_duration_since(now).num_seconds()
    };
    if diff < 60 {
        st::REL_JUST_NOW.to_string()
    } else if diff < 3600 {
        let mins = (diff / 60).to_string();
        strings::fmt(st::REL_MINUTES_AGO, &[("count", &mins)])
    } else {
        let hrs = (diff / 3600).to_string();
        strings::fmt(st::REL_HOURS_AGO, &[("count", &hrs)])
    }
}
