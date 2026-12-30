#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anim;
mod highlighter;
mod icons;
mod motion_box;
mod palette;
mod preview;
mod theme;
mod views;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

static LAST_WINDOW_CURSOR_X: AtomicU32 = AtomicU32::new(0);
static LAST_WINDOW_CURSOR_Y: AtomicU32 = AtomicU32::new(0);

#[inline]
fn last_window_cursor_pos() -> Point {
    Point::new(
        f32::from_bits(LAST_WINDOW_CURSOR_X.load(Ordering::Relaxed)),
        f32::from_bits(LAST_WINDOW_CURSOR_Y.load(Ordering::Relaxed)),
    )
}
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, NaiveDate};
use iced::keyboard::{self, Key, Modifiers};
use iced::task::{Sipper, sipper};
use iced::widget::{
    button, column, container, image, markdown, mouse_area, opaque, operation, progress_bar, row,
    space, stack, text, text_editor,
};
use iced::{
    Alignment, Element, Fill, FillPortion, Length, Point, Radians, Rectangle, Size, Subscription,
    Task, window,
};

use ether_core::ai::{
    AiModelOption, AiRequestConfig, AssistantAiMode, BULK_AI_CHUNK_SIZE, SelectionAiMode,
    fetch_models, find_preset_by_label, test_connection, transform_selection,
    translate_prose_batch, translate_strings_batch,
};
use ether_core::assistant::{
    AssistantScan, DEFAULT_BULK_PROSE_PROMPT, apply_auto_rules, apply_infobox, apply_interwiki,
    apply_pill_to_text, apply_prose, apply_refs, apply_templates, apply_wikilinks,
    build_bulk_prose_prompt, find_flag_lines, parse_bulk_prose_output, scan_wikitext,
};
use ether_core::calendar::{CalendarEventItem, FandomCalendarService};
use ether_core::converter::{GameWikiStats, fetch_parsed_fandom_stats, mock_fandom_stats};
use ether_core::database::{DatabaseService, PaginatedSearchResult};
use ether_core::discord_rpc::{DiscordRpcService, get_system_idle_seconds};
use ether_core::download::{DownloadService, GameDownloadSizeInfo, is_version_newer};
use ether_core::fandom_api::{
    FandomApiService, WikiPageCheckResult, WikiPublishResult, WikiRecentChangeItem,
    collect_vi_title_candidates,
};
use ether_core::glossary::GlossaryService;
use ether_core::guides::{ALL_GUIDES, find_guide};
use ether_core::history::{HistoryService, RecentFileRecord};
use ether_core::lint::{LintReport, lint_wikitext};
use ether_core::logger::Logger;
use ether_core::logic::{
    extract_title_from_url_or_input, extract_vietnamese_title_from_wikitext,
    parse_queue_input_titles,
};
use ether_core::paths::{exe_dir, format_bytes, resolve_project_root, restore_original_filenames};
use ether_core::project::{ProjectService, StorageStats};
use ether_core::rules::AssistantRuleService;
use ether_core::session::{AssistantState, LookupFlag, TabSessionContainer, preview_cache_key};
use ether_core::settings::AppSettingsConfig;
use ether_core::strings::{
    self, app as sa, assistant as sas, common as sc, confirm as scf, core_discord as sd,
    home as sh, notifications as sn, onboarding as so, shortcuts as ssk, toast as stt,
    tooltips as stip, translate as st,
};
use ether_core::theme::{AppTheme, ThemeStore};
use ether_core::updater::{
    DEFAULT_GITHUB_REPO, RELEASES_FALLBACK_URL, ReleaseCheckResult, WEBVIEW2_DOWNLOAD_PAGE_URL,
    check_latest_release, cleanup_previous_update_backup, download_and_apply_zip_update,
    download_webview2_bootstrapper,
};
use ether_core::wikitext::SyntaxMode;

use crate::anim::{ModalAnim, MotionState, Spring, SpringConfig};
use crate::icons::Icon;
use crate::motion_box::{MotionBox, sliding_pill_bar, spinner};
use crate::palette::{
    CommandId, PaletteCategory, filter_commands, palette_input_id, view_palette,
};
use crate::preview::{
    WebViewSyncRequest, WebViewSyncResult, build_fandom_preview_html, destroy_child_webview,
    detect_webview2_version, hash_preview_sig, launch_installer, open_html_in_browser_fallback,
    open_url_in_browser, sync_child_webview,
};
use crate::theme::Palette;
use crate::views::assistant::{
    AssistantAiBlock, AssistantMsg, AssistantTab, AssistantViewProps, AutoBlock, DraggingPill,
    view_assistant,
};
use crate::views::guides::{GuidesMsg, GuidesViewProps, filter_guides, view_guides};
use crate::views::home::{GameCardState, HomeMsg, HomeViewProps, view_home};
use crate::views::lookup::{LookupDrawerProps, LookupMsg, LookupTab, view_lookup_drawer};
use crate::views::onboarding::{
    OnboardingMsg, OnboardingStep, OnboardingViewProps, view_onboarding,
};
use crate::views::settings::{
    SettingsMsg, SettingsTab, parse_motion_label, parse_ui_scale_label, view_settings_modal,
};
use crate::views::translate::{
    EditorTab, PreviewMode, TranslateMsg, TranslateViewProps, WrapKind, editor_input_id,
    editor_scroll_id, find_input_id, replace_all_occurrences, replace_first_occurrence,
    view_publish_modal, view_queue_modal, view_translate,
};

const APP_LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");
const POSTER_GENSHIN_PNG: &[u8] = include_bytes!("../../../assets/genshin.png");
const POSTER_HSR_PNG: &[u8] = include_bytes!("../../../assets/hsr.png");
const POSTER_ZZZ_PNG: &[u8] = include_bytes!("../../../assets/zzz.png");
const FONT_GSF_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Regular.ttf");
const FONT_GSF_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Medium.ttf");
const FONT_GSF_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-SemiBold.ttf");
const FONT_GSF_BOLD: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Bold.ttf");
const FONT_GSC_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansCode-Regular.ttf");
const FONT_GSC_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansCode-Medium.ttf");
const FONT_GSC_BOLD: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansCode-Bold.ttf");

#[cfg(windows)]
fn detect_screen_size() -> (f32, f32) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(n_index: i32) -> i32;
    }
    let (w, h) = unsafe { (GetSystemMetrics(0), GetSystemMetrics(1)) };
    if w > 320 && h > 240 {
        (w as f32, h as f32)
    } else {
        (1360.0, 860.0)
    }
}

#[cfg(not(windows))]
fn detect_screen_size() -> (f32, f32) {
    (1360.0, 860.0)
}

fn initial_window_size() -> Size {
    let (sw, sh) = detect_screen_size();
    let w = (sw * 0.85).clamp(960.0, 2200.0);
    let h = (sh * 0.85).clamp(620.0, 1280.0);
    Size::new(w, h)
}

fn compute_screen_scale(_w: f32, _h: f32) -> f32 {
    1.0
}

fn configure_graphics_backend() -> bool {
    let args: Vec<String> = std::env::args().collect();
    let force_software = args.iter().any(|a| a == "--software")
        || std::env::var("ETHER_RENDERER")
            .is_ok_and(|v| v.eq_ignore_ascii_case("software") || v.eq_ignore_ascii_case("tiny-skia"));
    let force_low_spec = force_software
        || args.iter().any(|a| a == "--safe-mode" || a == "--low-spec");

    let (hw_low, _, _) = ether_core::settings::detect_low_spec_hardware();
    let is_low = force_low_spec || hw_low;

    if force_software && std::env::var_os("ICED_BACKEND").is_none() {
        // SAFETY: Called at the very start of `main` before spawning threads.
        unsafe {
            std::env::set_var("ICED_BACKEND", "tiny-skia");
        }
    } else if cfg!(windows) && is_low && std::env::var_os("WGPU_BACKEND").is_none() {
        // Intel HD Graphics (Ivy Bridge Gen 7 / 2013) lacks DX12 & Vulkan support.
        // Force DX11/GL so wgpu does not hang or fall back to broken drivers.
        unsafe {
            std::env::set_var("WGPU_BACKEND", "dx11,gl");
        }
    }
    force_low_spec
}

pub fn main() -> iced::Result {
    let force_low_spec = configure_graphics_backend();
    let (hw_low, _, _) = ether_core::settings::detect_low_spec_hardware();
    let boot_low_spec = force_low_spec || hw_low;
    let app_icon = window::icon::from_file_data(APP_LOGO_PNG, None).ok();
    let win_size = initial_window_size();
    iced::application(EtherApp::boot, EtherApp::update, EtherApp::view)
        .font(FONT_GSF_REGULAR)
        .font(FONT_GSF_MEDIUM)
        .font(FONT_GSF_SEMIBOLD)
        .font(FONT_GSF_BOLD)
        .font(FONT_GSC_REGULAR)
        .font(FONT_GSC_MEDIUM)
        .font(FONT_GSC_BOLD)
        .default_font(theme::FONT_UI)
        .title(|app: &EtherApp| match app.screen {
            Screen::Onboarding => sa::TITLE_ONBOARDING.to_string(),
            Screen::Guides => sa::TITLE_GUIDES.to_string(),
            Screen::Home => sa::TITLE_HOME.to_string(),
            Screen::Translate => {
                let tab_title = app
                    .active_tab()
                    .map(|t| t.title.as_str())
                    .unwrap_or(sa::DEFAULT_TAB_TITLE);
                strings::fmt(sa::TITLE_TRANSLATE, &[("tab", tab_title)])
            }
        })
        .theme(|app: &EtherApp| theme::iced_theme(app.app_theme))
        .scale_factor(|app: &EtherApp| app.ui_scale)
        .antialiasing(!boot_low_spec)
        .subscription(EtherApp::subscription)
        .window(window::Settings {
            size: win_size,
            min_size: Some(Size::new(900.0, 600.0)),
            decorations: false,
            exit_on_close_request: false,
            icon: app_icon,
            ..Default::default()
        })
        .centered()
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Onboarding,
    Guides,
    Home,
    Translate,
}

struct GuidesState {
    selected_id: &'static str,
    search_query: String,
    selected_category: String,
    parsed: markdown::Content,
    lightbox: Option<(String, String)>,
    last_lightbox: Option<(String, String)>,
    return_screen: Screen,
    reopen_settings_bot: bool,
}

impl GuidesState {
    fn new() -> Self {
        let first = ALL_GUIDES.first();
        let selected_id = first.map(|g| g.id).unwrap_or("");
        let parsed = first
            .map(|g| markdown::Content::parse(g.markdown))
            .unwrap_or_else(markdown::Content::new);
        Self {
            selected_id,
            search_query: String::new(),
            selected_category: String::new(),
            parsed,
            lightbox: None,
            last_lightbox: None,
            return_screen: Screen::Home,
            reopen_settings_bot: false,
        }
    }

    fn select(&mut self, id: &'static str) {
        if let Some(entry) = find_guide(id) {
            self.selected_id = entry.id;
            self.parsed = markdown::Content::parse(entry.markdown);
            self.lightbox = None;
        }
    }
}

#[derive(Debug, Clone)]
struct OnboardingState {
    step: OnboardingStep,
    return_screen: Screen,
    is_replay: bool,
    wv2_version: Option<String>,
    wv2_downloading: bool,
    wv2_notice: Option<(bool, String)>,
    bot_user: String,
    bot_password: String,
    bot_dirty: bool,
    bot_verified: bool,
    bot_verifying: bool,
    bot_status: Option<(bool, String)>,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            step: OnboardingStep::Welcome,
            return_screen: Screen::Home,
            is_replay: false,
            wv2_version: None,
            wv2_downloading: false,
            wv2_notice: None,
            bot_user: String::new(),
            bot_password: String::new(),
            bot_dirty: false,
            bot_verified: false,
            bot_verifying: false,
            bot_status: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssistantViewMode {
    Off,
    Full,
    #[allow(dead_code)]
    Split,
}

#[derive(Debug, Clone)]
enum ConfirmAction {
    DownloadGame(String),
    DeleteGame(String),
    DeleteFile { path: String, name: String },
    CloseDirtyTab { id: i32, title: String },
    CloseAppUnsaved { titles: Vec<String> },
    ExistingViArticle {
        tab_id: i32,
        game: String,
        title_en: String,
        title_vi: String,
        base_timestamp: Option<String>,
        en_wikitext: String,
    },
}

#[derive(Debug, Clone)]
enum DownloadProgress {
    Tick { pct: i32, msg: String },
}

#[derive(Debug, Clone)]
struct AiSelectionModal {
    mode: SelectionAiMode,
    source: String,
    result: Option<Result<String, String>>,
    loading: bool,
}

#[derive(Debug, Clone)]
struct DeleteGameState {
    game_id: String,
    pct: i32,
    msg: String,
    progress_spring: Spring,
}

#[derive(Debug, Clone)]
enum Message {
    // Window controls
    DragWindow,
    DragResize(window::Direction),
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,
    WindowResized(Size),
    WindowMaximizedChanged(bool),
    // Navigation, Theme & Global UI Scale
    SwitchScreen(Screen),
    ToggleGuides,
    Guides(GuidesMsg),
    ToggleTheme,
    UiScaleStep(f32),
    UiScaleReset,
    // Command Palette (Ctrl+K)
    TogglePalette,
    ClosePalette,
    PaletteQueryChanged(String),
    PaletteCategoryChanged(PaletteCategory),
    PaletteMove(isize),
    PaletteSubmit,
    RunCommand(CommandId),
    FileDialogOpenResult(Option<String>),
    FileDialogSaveAsResult(Option<String>),
    // Settings & Self-Updater
    OpenSettings(SettingsTab),
    Settings(SettingsMsg),
    BotVerifyFinished(bool, String),
    AiTestFinished(bool, String),
    AiModelsFetched(Result<Vec<AiModelOption>, String>),
    BulkAiChunkFinished {
        chunk_idx: usize,
        total_chunks: usize,
        start_offset: usize,
        chunk_len: usize,
        res: Result<std::collections::BTreeMap<usize, String>, String>,
    },
    AiSelectionFinished {
        mode: SelectionAiMode,
        source: String,
        res: Result<String, String>,
    },
    AiSelectionModalReplace,
    AiSelectionModalCopy,
    AiSelectionModalClose,
    AssistantAiChunkFinished {
        block: AssistantAiBlock,
        chunk_idx: usize,
        total_chunks: usize,
        batch_indices: Vec<usize>,
        is_single_row: bool,
        res: Result<std::collections::BTreeMap<usize, String>, String>,
    },
    AppUpdateChecked(Result<ReleaseCheckResult, String>),
    AppUpdateApplied(Result<usize, String>),
    // Home Dashboard
    Home(HomeMsg),
    // First-run Onboarding
    Onboarding(OnboardingMsg),
    OnboardingWv2Downloaded(Result<PathBuf, String>),
    OnboardingBotVerified(bool, String),
    StatsLoaded(BTreeMap<String, GameWikiStats>),
    CalendarLoaded((Vec<CalendarEventItem>, bool)),
    GitUpdatesChecked(Vec<(String, String)>),
    StartupGitUpdatesChecked,
    DownloadTick(String, i32, String),
    DownloadFinished(String, Result<usize, String>),
    // Translate Workspace
    Translate(TranslateMsg),
    WikiEnFetched {
        tab_id: i32,
        game: String,
        title_en: String,
        wikitext: Option<String>,
        title_vi: Option<String>,
        existing_vi: Option<(String, Option<String>)>,
        vi_check_failed: bool,
    },
    WikiViFetched {
        tab_id: i32,
        game: String,
        title_en: String,
        title_vi: String,
        en_wikitext: String,
        vi_wikitext: Option<String>,
    },
    RecentChangesLoaded(Vec<WikiRecentChangeItem>),
    PreviewParsed {
        tab_id: i32,
        game: String,
        wikitext: String,
        result: Result<String, String>,
    },
    WebViewSynced(WebViewSyncResult),
    PublishPageChecked(WikiPageCheckResult),
    QuickViChecked(String, WikiPageCheckResult),
    PublishFinished(WikiPublishResult),
    ClipboardReadForPaste(Option<String>),
    AutoSaveTick,
    RecentChangesTick,
    DiscordTick,
    // Assistant & Lookup Drawer
    Assistant(AssistantMsg),
    AssistantScanFinished {
        seq: u64,
        tab_id: i32,
        scan: AssistantScan,
    },
    AssistantAutoLookupFinished {
        tab_id: i32,
        matches: HashMap<String, String>,
    },
    SetAssistantViewMode(AssistantViewMode),
    Lookup(LookupMsg),
    // Shortcuts Modal
    ToggleShortcutsModal,
    // Confirmation Modal
    ConfirmDialogAccept,
    ConfirmDialogSaveAllAndExit,
    ConfirmDialogCancel,
    DownloadSizeChecked(String, Result<GameDownloadSizeInfo, String>),
    DeleteGameTick(String, i32, String),
    DeleteGameFinished(String, Result<(), String>),
    // Notification Center & Toast
    ToggleNotifications,
    CloseNotifications,
    ClearNotifications,
    DismissToast,
    ToastAutoHideTick,
    // Unified Vsync Animation Frame
    AnimFrame(Instant),
    // Sidebar drag-to-resize
    SidebarResizeMove(f32),
    SidebarResizeEnd,
    TabDragMove(f32),
    TabDragEnd,
    // Keyboard shortcut dispatch
    KeyPressed(Key, Modifiers),
}

#[derive(Debug, Clone)]
struct NotificationItem {
    id: u64,
    ok: bool,
    message: String,
    time_str: String,
    read: bool,
}

struct EtherApp {
    project_root: PathBuf,
    app_dir: PathBuf,
    app_theme: AppTheme,
    app_logo: image::Handle,
    ui_scale: f32,
    last_physical_size: Size,
    screen: Screen,
    onboarding: OnboardingState,
    guides: GuidesState,
    settings: AppSettingsConfig,
    discord: DiscordRpcService,
    discord_last_idle: bool,

    // Command Palette
    palette_open: bool,
    palette_query: String,
    palette_category: PaletteCategory,
    palette_selected: usize,

    // Settings Modal & Self-Updater
    settings_open: bool,
    settings_tab: SettingsTab,
    settings_draft: AppSettingsConfig,
    bot_verifying: bool,
    bot_status: Option<(bool, String)>,
    ai_testing: bool,
    ai_status: Option<(bool, String)>,
    ai_fetching_models: bool,
    ai_models: Vec<AiModelOption>,
    bulk_ai_running: bool,
    bulk_ai_progress: Option<(usize, usize)>,
    bulk_ai_cancel: Arc<AtomicBool>,
    bulk_ai_filled: usize,
    bulk_ai_total: usize,
    bulk_ai_skipped: usize,
    ai_selection_modal: Option<AiSelectionModal>,
    asst_ai_running: Option<(AssistantAiBlock, usize, usize)>,
    asst_ai_cancel: Arc<AtomicBool>,
    asst_ai_queue: Vec<(usize, String)>,
    asst_ai_filled: usize,
    asst_ai_skipped: usize,
    session_dirty: bool,
    glossary_cache: GlossaryService,
    checking_app_update: bool,
    applying_app_update: bool,
    update_check_result: Option<Result<ReleaseCheckResult, String>>,

    // Shortcuts Modal, Confirm Modal & Toast
    shortcuts_modal_open: bool,
    confirm_action: Option<ConfirmAction>,
    last_confirm_action: Option<ConfirmAction>,
    download_size_checking: bool,
    download_size_result: Option<(String, Result<GameDownloadSizeInfo, String>)>,
    deleting_game: Option<DeleteGameState>,
    toast: Option<(bool, String)>,
    active_toast: Option<(bool, String)>,
    last_toast: Option<(bool, String)>,
    toast_hide_at: Option<Instant>,
    notifications: Vec<NotificationItem>,
    notif_seq: u64,
    notif_panel_open: bool,
    motion: MotionState,

    // Home Dashboard state
    games: Vec<GameCardState>,
    download_cancels: HashMap<String, Arc<AtomicBool>>,
    checking_updates: bool,
    stats: BTreeMap<String, GameWikiStats>,
    stats_loading: bool,
    selected_chart_game: String,
    calendar_events: Vec<CalendarEventItem>,
    calendar_loading: bool,
    calendar_failed: bool,
    calendar_year: i32,
    calendar_month: u32,
    calendar_selected_date: NaiveDate,
    calendar_filter: String,
    recent_files: Vec<RecentFileRecord>,
    recent_search: String,
    renaming_path: Option<String>,
    rename_draft: String,
    storage: StorageStats,

    // Translate Workspace state
    sidebar_open: bool,
    focus_mode: bool,
    sidebar_width: f32,
    resizing_sidebar: bool,
    sidebar_divider_hovered: bool,
    hovered_tab_id: Option<i32>,
    dragging_tab: Option<(i32, Option<(f32, f32)>)>,
    editor_cursor_pos: Point,
    editor_scroll_offset: f32,
    editor_viewport_height: f32,
    editor_context_menu: Option<Point>,
    window_maximized: bool,
    tabs: Vec<EditorTab>,
    active_tab_id: i32,
    tab_counter: i32,
    syntax_mode: SyntaxMode,
    word_wrap: bool,
    editor_font_size: f32,
    preview_mode: PreviewMode,
    preview_bounds: Option<Rectangle>,
    preview_loading: bool,
    preview_error: Option<String>,
    webview_unavailable: Option<String>,
    preview_cache: HashMap<String, String>,
    fetching_en: bool,
    recent_changes: Vec<WikiRecentChangeItem>,
    recent_changes_loading: bool,
    queue: Vec<String>,
    queue_index: i32,
    queue_modal_open: bool,
    queue_input: text_editor::Content,
    find_open: bool,
    find_query: String,
    replace_query: String,
    find_case_sensitive: bool,
    publish_modal_open: bool,
    publish_summary: String,
    publish_checking: bool,
    publish_page_check: Option<WikiPageCheckResult>,
    publish_qa_report: Option<LintReport>,
    publishing: bool,
    publish_feedback: Option<(bool, String)>,
    last_saved_time: String,

    // Translation Assistant state
    assistant_mode: AssistantViewMode,
    assistant_tab: AssistantTab,
    assistant_scan: AssistantScan,
    assistant_scanning: bool,
    assistant_scan_seq: u64,
    assistant_lookup_loading: bool,
    open_wikilinks: bool,
    open_infobox: bool,
    open_templates: bool,
    open_auto_rules: bool,
    open_refs: bool,
    hide_matched_wikilinks: bool,
    hide_matched_infobox: bool,
    hide_matched_templates: bool,
    new_iw_lang: String,
    new_iw_title: String,
    dragging_pill: Option<DraggingPill>,

    // Right Lookup Drawer state (DB, Priority Glossary, Bulk Prose Prompt)
    lookup_drawer_open: bool,
    lookup_tab: LookupTab,
    db_query: String,
    db_game: String,
    db_column: String,
    db_case_sensitive: bool,
    db_page: usize,
    db_result: PaginatedSearchResult,
    flag_input: String,
    glossary_category: String,
    glossary_search: String,
    glossary_items: Vec<(String, String, String)>,
    glossary_new_en: String,
    glossary_new_vi: String,
    glossary_new_cat: String,
    bulk_prompt_template: text_editor::Content,
    bulk_paste_output: text_editor::Content,
}

impl EtherApp {
    fn boot() -> (Self, Task<Message>) {
        if let Ok(exe) = std::env::current_exe() {
            cleanup_previous_update_backup(&exe);
        }
        let app_dir = exe_dir();
        let project_root = resolve_project_root(None);

        let app_theme = ThemeStore::new(&app_dir).load();
        let settings = AppSettingsConfig::load_from_dir(&app_dir);
        let initial_prompt = settings
            .custom_batch_prompt
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_BULK_PROSE_PROMPT)
            .to_string();

        let discord = DiscordRpcService::new();
        discord.set_home_presence(false);
        if settings.enable_discord_rpc {
            discord.set_enabled(true);
        }

        // Restore saved tab session if available
        let mut tabs = Vec::new();
        let mut active_tab_id = 1;
        let mut tab_counter = 1;
        let mut queue = Vec::new();
        let mut queue_index = -1;
        let mut preview_cache = HashMap::new();
        let mut last_saved_time = String::new();

        if let Some(sess) = TabSessionContainer::load_from_dir(&app_dir) {
            let fallback_game = sess
                .current_game
                .clone()
                .filter(|g| !g.is_empty())
                .unwrap_or_else(|| "hsr".to_string());
            tab_counter = sess.tab_counter.max(1);
            queue = sess.article_queue;
            queue_index = sess.current_queue_index;
            last_saved_time = sess.last_saved_time;
            for item in sess.tabs {
                if let (Some(html), Some(wt), Some(gm)) = (
                    item.preview_html.as_deref(),
                    item.last_parsed_wikitext.as_deref(),
                    item.last_parsed_game.as_deref(),
                ) {
                    if !html.is_empty() && !wt.is_empty() {
                        preview_cache.insert(preview_cache_key(gm, wt), html.to_string());
                    }
                }
                let is_act = item.is_active || item.id == sess.active_tab_id;
                let tab = EditorTab::from_session(item, &fallback_game);
                if is_act {
                    active_tab_id = tab.id;
                }
                tabs.push(tab);
            }
            if !tabs.is_empty() && !tabs.iter().any(|t| t.id == active_tab_id) {
                active_tab_id = tabs[0].id;
            }
        }
        if tabs.is_empty() {
            tabs.push(EditorTab::new(1, "hsr"));
            active_tab_id = 1;
            tab_counter = 1;
        }

        let today = Local::now().date_naive();
        let font_size = settings.font_size_px();
        let win_size = initial_window_size();
        let raw_scale = settings.effective_ui_scale();
        let initial_ui_scale = if raw_scale <= 0.0 {
            compute_screen_scale(win_size.width, win_size.height)
        } else {
            raw_scale
        };
        let initial_reduced = settings.prefers_reduced_motion();
        let mut app = Self {
            project_root: project_root.clone(),
            app_dir: app_dir.clone(),
            app_theme,
            app_logo: image::Handle::from_bytes(APP_LOGO_PNG),
            ui_scale: initial_ui_scale,
            last_physical_size: win_size,
            screen: Screen::Home,
            onboarding: OnboardingState::default(),
            guides: GuidesState::new(),
            settings_draft: settings.clone(),
            settings,
            discord,
            discord_last_idle: false,
            palette_open: false,
            palette_query: String::new(),
            palette_category: PaletteCategory::All,
            palette_selected: 0,
            settings_open: false,
            settings_tab: SettingsTab::System,
            bot_verifying: false,
            bot_status: None,
            ai_testing: false,
            ai_status: None,
            ai_fetching_models: false,
            ai_models: Vec::new(),
            bulk_ai_running: false,
            bulk_ai_progress: None,
            bulk_ai_cancel: Arc::new(AtomicBool::new(false)),
            bulk_ai_filled: 0,
            bulk_ai_total: 0,
            bulk_ai_skipped: 0,
            ai_selection_modal: None,
            asst_ai_running: None,
            asst_ai_cancel: Arc::new(AtomicBool::new(false)),
            asst_ai_queue: Vec::new(),
            asst_ai_filled: 0,
            asst_ai_skipped: 0,
            session_dirty: false,
            glossary_cache: GlossaryService::new(&project_root),
            checking_app_update: false,
            applying_app_update: false,
            update_check_result: None,
            shortcuts_modal_open: false,
            confirm_action: None,
            last_confirm_action: None,
            download_size_checking: false,
            download_size_result: None,
            deleting_game: None,
            toast: None,
            active_toast: None,
            last_toast: None,
            toast_hide_at: None,
            notifications: Vec::new(),
            notif_seq: 0,
            notif_panel_open: false,
            motion: MotionState::new(
                app_theme == AppTheme::Light,
                initial_reduced,
                true,
                true,
                true,
                true,
                true,
                true,
            ),
            games: Vec::new(),
            download_cancels: HashMap::new(),
            checking_updates: false,
            stats: mock_fandom_stats(),
            stats_loading: true,
            selected_chart_game: "genshin".to_string(),
            calendar_events: Vec::new(),
            calendar_loading: true,
            calendar_failed: false,
            calendar_year: today.year(),
            calendar_month: today.month(),
            calendar_selected_date: today,
            calendar_filter: "all".to_string(),
            recent_files: Vec::new(),
            recent_search: String::new(),
            renaming_path: None,
            rename_draft: String::new(),
            storage: StorageStats::default(),
            sidebar_open: true,
            focus_mode: false,
            sidebar_width: 281.0,
            resizing_sidebar: false,
            sidebar_divider_hovered: false,
            hovered_tab_id: None,
            dragging_tab: None,
            editor_cursor_pos: Point::ORIGIN,
            editor_scroll_offset: 0.0,
            editor_viewport_height: 0.0,
            editor_context_menu: None,
            window_maximized: false,
            tabs,
            active_tab_id,
            tab_counter,
            syntax_mode: SyntaxMode::WikiText,
            word_wrap: true,
            editor_font_size: font_size,
            preview_mode: PreviewMode::EditorOnly,
            preview_bounds: None,
            preview_loading: false,
            preview_error: None,
            webview_unavailable: None,
            preview_cache,
            fetching_en: false,
            recent_changes: Vec::new(),
            recent_changes_loading: false,
            queue,
            queue_index,
            queue_modal_open: false,
            queue_input: text_editor::Content::new(),
            find_open: false,
            find_query: String::new(),
            replace_query: String::new(),
            find_case_sensitive: false,
            publish_modal_open: false,
            publish_summary: st::PUBLISH_SUMMARY_DEFAULT.to_string(),
            publish_checking: false,
            publish_page_check: None,
            publish_qa_report: None,
            publishing: false,
            publish_feedback: None,
            last_saved_time,
            assistant_mode: AssistantViewMode::Off,
            assistant_tab: AssistantTab::Auto,
            assistant_scan: AssistantScan::default(),
            assistant_scanning: false,
            assistant_scan_seq: 0,
            assistant_lookup_loading: false,
            open_wikilinks: true,
            open_infobox: true,
            open_templates: true,
            open_auto_rules: true,
            open_refs: true,
            hide_matched_wikilinks: false,
            hide_matched_infobox: false,
            hide_matched_templates: false,
            new_iw_lang: String::new(),
            new_iw_title: String::new(),
            dragging_pill: None,
            lookup_drawer_open: false,
            lookup_tab: LookupTab::Database,
            db_query: String::new(),
            db_game: "all".to_string(),
            db_column: "All".to_string(),
            db_case_sensitive: false,
            db_page: 1,
            db_result: PaginatedSearchResult::default(),
            flag_input: String::new(),
            glossary_category: "all".to_string(),
            glossary_search: String::new(),
            glossary_items: Vec::new(),
            glossary_new_en: String::new(),
            glossary_new_vi: String::new(),
            glossary_new_cat: "global".to_string(),
            bulk_prompt_template: text_editor::Content::with_text(&initial_prompt),
            bulk_paste_output: text_editor::Content::new(),
        };

        app.refresh_local_disk_state();
        app.refresh_glossary_list();

        let has_installed_game = app.games.iter().any(|g| g.installed);
        if app.settings.should_run_onboarding(has_installed_game) {
            app.enter_onboarding(false);
        }

        #[cfg(debug_assertions)]
        if let Ok(mode) = std::env::var("ETHER_DEBUG_VIEW") {
            match mode.as_str() {
                "onboarding" => {
                    app.enter_onboarding(false);
                }
                "guides" => {
                    app.open_guides(None, false);
                }
                "translate" => {
                    app.screen = Screen::Translate;
                    if let Some(tab) = app.active_tab_mut() {
                        if tab.content.text().trim().is_empty() {
                            tab.title = "Kafka.json".into();
                            tab.title_en = "Kafka".into();
                            tab.title_vi = "Kafka".into();
                            tab.content = text_editor::Content::with_text(
                                "{{Character Infobox\n|title = Kafka\n|faction = [[Stellaron Hunters]]\n}}\n'''Kafka''' is a playable character in ''[[Honkai: Star Rail]]''.\n\n== Lore ==\nOn the Interastral Peace Corporation's wanted list, Kafka's record only leaves her name and a hobby.<ref>Character Story: Part I</ref>\n\n{{Other Languages\n|en = Kafka\n|ja = カフカ\n|vi = Kafka\n}}\n",
                            );
                        }
                    }
                }
                "assistant" => {
                    app.screen = Screen::Translate;
                    if let Some(tab) = app.active_tab_mut() {
                        if tab.content.text().trim().is_empty() {
                            tab.title = "Kafka.json".into();
                            tab.title_en = "Kafka".into();
                            tab.title_vi = "Kafka".into();
                            tab.content = text_editor::Content::with_text(
                                "{{Character Infobox\n|title = Kafka\n|faction = [[Stellaron Hunters]]\n}}\n'''Kafka''' is a playable character in ''[[Honkai: Star Rail]]''.\n\n== Lore ==\nOn the Interastral Peace Corporation's wanted list, Kafka's record only leaves her name and a hobby.<ref>Character Story: Part I</ref>\n\n{{Other Languages\n|en = Kafka\n|ja = カフカ\n|vi = Kafka\n}}\n",
                            );
                        }
                    }
                    app.assistant_mode = AssistantViewMode::Full;
                    app.lookup_drawer_open = true;
                    app.rescan_active_tab_assistant();
                }
                "settings" => {
                    app.settings_open = true;
                    app.settings_tab = SettingsTab::System;
                }
                _ => {}
            }
        }

        let stats_task = spawn_stats_task(app.project_root.clone(), false);
        let cal_task = spawn_calendar_task(app.project_root.clone(), "all".to_string(), false);
        let git_task = spawn_startup_git_check_task(app.project_root.clone());
        (app, Task::batch([stats_task, cal_task, git_task]))
    }

    fn force_close_tab(&mut self, id: i32) -> Task<Message> {
        let closed_info = self
            .tabs
            .iter()
            .enumerate()
            .find(|(_, t)| t.id == id)
            .map(|(i, t)| (i, t.title.clone()));
        let closed_idx = closed_info.as_ref().map(|(i, _)| *i);
        self.tabs.retain(|t| t.id != id);
        if let Some((idx, title)) = closed_info {
            self.motion.trigger_tab_close(idx, title);
        }
        if self.active_tab_id == id {
            if let Some(idx) = closed_idx {
                self.active_tab_id = self
                    .tabs
                    .get(idx)
                    .or_else(|| self.tabs.last())
                    .map(|t| t.id)
                    .unwrap_or(0);
            } else {
                self.active_tab_id = self.tabs.first().map(|t| t.id).unwrap_or(0);
            }
            self.motion.trigger_editor_tab_fade();
        }
        self.save_session();
        self.sync_preview_task()
    }

    fn active_tab(&self) -> Option<&EditorTab> {
        self.tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .or_else(|| self.tabs.first())
    }

    fn active_tab_mut(&mut self) -> Option<&mut EditorTab> {
        let id = self.active_tab_id;
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.tabs.get_mut(pos)
        } else {
            self.tabs.first_mut()
        }
    }

    fn set_screen(&mut self, scr: Screen) {
        if self.screen != scr {
            self.screen = scr;
            self.motion.trigger_screen_switch(scr == Screen::Translate);
        }
        self.refresh_discord_presence();
    }

    fn tab_default_save_name(tab: &EditorTab) -> String {
        tab.file_path.clone().unwrap_or_else(|| {
            let raw = if !tab.title_vi.trim().is_empty() {
                tab.title_vi.trim()
            } else if !tab.title_en.trim().is_empty() {
                tab.title_en.trim()
            } else {
                tab.title.trim()
            };
            format!("{}.json", sanitize_filename(raw))
        })
    }

    fn unsaved_tab_titles(&self) -> Vec<String> {
        self.tabs
            .iter()
            .filter(|t| t.dirty && !t.content.text().trim().is_empty())
            .map(|t| t.title.clone())
            .collect()
    }

    fn save_all_dirty_tabs(&mut self) {
        let proj = ProjectService::new(&self.project_root);
        let hist = HistoryService::new(&self.project_root);
        for tab in &mut self.tabs {
            if !tab.dirty || tab.content.text().trim().is_empty() {
                continue;
            }
            let target_name = Self::tab_default_save_name(tab);
            let res = proj.save_workspace(
                &target_name,
                &tab.source_content,
                &tab.content.text(),
                &tab.game,
                &tab.title_en,
                &tab.title_vi,
                tab.assistant_state.as_ref(),
            );
            if res.ok {
                let saved_path = res.path.to_string_lossy().to_string();
                let saved_name = res
                    .path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(target_name);
                let _ = hist.add_entry(&tab.game, &saved_path, &saved_name, "JSON");
                tab.file_path = Some(saved_path);
                tab.title = saved_name;
                tab.dirty = false;
            }
        }
    }

    fn perform_exit(&mut self) -> Task<Message> {
        self.flush_session_now();
        self.discord.shutdown();
        window::oldest().and_then(|id| {
            window::run(id, |_| destroy_child_webview())
                .discard()
                .chain(window::close(id))
        })
    }

    fn save_active_tab_to_path(&mut self, target_name: String) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let proj = ProjectService::new(&self.project_root);
        let res = proj.save_workspace(
            &target_name,
            &tab.source_content,
            &tab.content.text(),
            &tab.game,
            &tab.title_en,
            &tab.title_vi,
            tab.assistant_state.as_ref(),
        );
        if res.ok {
            let saved_path = res.path.to_string_lossy().to_string();
            let saved_name = res
                .path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| target_name.clone());
            let game = tab.game.clone();
            if let Some(t) = self.active_tab_mut() {
                t.file_path = Some(saved_path.clone());
                t.title = saved_name.clone();
                t.dirty = false;
            }
            let hist = HistoryService::new(&self.project_root);
            let _ = hist.add_entry(&game, &saved_path, &saved_name, "JSON");
            self.save_session();
            self.refresh_local_disk_state();
            self.toast = Some((true, strings::fmt(stt::FILE_SAVED, &[("name", &saved_name)])));
        } else {
            self.push_notification(false, strings::fmt(stt::FILE_SAVE_FAILED, &[("err", &res.message)]));
        }
    }

    fn has_overlay_open(&self) -> bool {
        self.palette_open
            || self.settings_open
            || self.shortcuts_modal_open
            || self.confirm_action.is_some()
            || self.queue_modal_open
            || self.publish_modal_open
            || self.ai_selection_modal.is_some()
            || self.notif_panel_open
            || self.motion.any_modal_mounted()
    }

    fn enter_onboarding(&mut self, is_replay: bool) {
        let return_screen = if is_replay {
            match self.screen {
                Screen::Onboarding => Screen::Home,
                other => other,
            }
        } else {
            Screen::Home
        };
        self.onboarding = OnboardingState {
            step: OnboardingStep::Welcome,
            return_screen,
            is_replay,
            wv2_version: detect_webview2_version(),
            wv2_downloading: false,
            wv2_notice: None,
            bot_user: self.settings.bot_user.clone(),
            bot_password: self.settings.bot_password.clone(),
            bot_dirty: false,
            bot_verified: false,
            bot_verifying: false,
            bot_status: None,
        };
        self.settings_open = false;
        self.palette_open = false;
        self.shortcuts_modal_open = false;
        self.notif_panel_open = false;
        self.screen = Screen::Onboarding;
        self.motion.onb_progress.snap(0.0);
        for h in &mut self.motion.onb_game_hover {
            h.snap(0.0);
        }
        self.motion.trigger_screen_enter(1.0);
        self.motion.trigger_onb_step(1.0, 0.0);
    }

    fn complete_onboarding(&mut self, skipped: bool) -> Task<Message> {
        if !skipped && self.onboarding.bot_dirty {
            let typed_user = self.onboarding.bot_user.trim();
            let typed_pass = self.onboarding.bot_password.trim();
            if self.onboarding.bot_verified {
                self.settings.bot_user = typed_user.to_string();
                self.settings.bot_password = typed_pass.to_string();
            } else if !typed_user.is_empty() || !typed_pass.is_empty() {
                self.push_notification(false, so::BOT_UNVERIFIED_DISCARDED);
            }
        }
        self.settings.onboarding_completed = true;
        self.settings_draft = self.settings.clone();
        let _ = self.settings.save_to_dir(&self.app_dir);
        let dest = self.onboarding.return_screen;
        self.update(Message::SwitchScreen(dest))
    }

    fn open_guides(&mut self, target_id: Option<&'static str>, reopen_settings_bot: bool) {
        if self.screen != Screen::Guides {
            self.guides.return_screen = self.screen;
            self.guides.reopen_settings_bot = reopen_settings_bot;
        } else if reopen_settings_bot {
            self.guides.reopen_settings_bot = true;
        }
        if let Some(id) = target_id {
            self.guides.search_query.clear();
            self.guides.selected_category.clear();
            self.guides.select(id);
        }
        self.guides.lightbox = None;
        self.settings_open = false;
        self.palette_open = false;
        self.shortcuts_modal_open = false;
        self.notif_panel_open = false;
        self.screen = Screen::Guides;
        self.motion.trigger_screen_enter(1.0);
        self.motion.trigger_guide_enter();
    }

    fn exit_guides(&mut self) -> Task<Message> {
        self.guides.lightbox = None;
        let dest = match self.guides.return_screen {
            Screen::Guides => Screen::Home,
            other => other,
        };
        let reopen_bot = self.guides.reopen_settings_bot;
        self.guides.reopen_settings_bot = false;
        let task = self.update(Message::SwitchScreen(dest));
        if reopen_bot && dest != Screen::Onboarding {
            self.settings_tab = SettingsTab::FandomBot;
            self.settings_open = true;
            return Task::batch([task, self.sync_preview_task()]);
        }
        task
    }

    fn refresh_discord_presence(&mut self) {
        let is_idle = get_system_idle_seconds() >= 300;
        self.discord_last_idle = is_idle;
        match self.screen {
            Screen::Onboarding | Screen::Guides | Screen::Home => {
                self.discord.set_home_presence(is_idle)
            }
            Screen::Translate => {
                let (game, title) = self
                    .active_tab()
                    .map(|t| (t.game.clone(), t.title.clone()))
                    .unwrap_or_else(|| ("hsr".into(), sa::UNTITLED_SHORT.into()));
                let mode = if self.assistant_mode != AssistantViewMode::Off {
                    Some(sd::MODE_ASSISTANT)
                } else if self.preview_mode != PreviewMode::EditorOnly {
                    Some(sd::MODE_PREVIEWING)
                } else {
                    Some(sd::MODE_EDITING)
                };
                self.discord
                    .set_translating_presence(&game, Some(&title), mode, is_idle);
            }
        }
    }

    fn spawn_rescan_active_tab_assistant(&mut self) -> Task<Message> {
        let Some((tab_id, wt, game, st)) = self.active_tab().map(|t| {
            (
                t.id,
                t.content.text(),
                t.game.clone(),
                t.assistant_state.clone(),
            )
        }) else {
            self.assistant_scan = AssistantScan::default();
            self.assistant_scanning = false;
            return Task::none();
        };
        self.assistant_scan_seq = self.assistant_scan_seq.wrapping_add(1);
        let seq = self.assistant_scan_seq;
        self.assistant_scanning = true;
        let root = self.project_root.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let db = DatabaseService::new(&root);
                    let glossary = GlossaryService::new(&root);
                    let rules = AssistantRuleService::new(&root);
                    scan_wikitext(&wt, &game, &db, &glossary, &rules, st.as_ref())
                })
                .await
                .unwrap_or_default()
            },
            move |scan| Message::AssistantScanFinished { seq, tab_id, scan },
        )
    }

    fn rescan_active_tab_assistant(&mut self) {
        let Some((wt, game, st)) = self.active_tab().map(|t| {
            (
                t.content.text(),
                t.game.clone(),
                t.assistant_state.clone(),
            )
        }) else {
            self.assistant_scan = AssistantScan::default();
            return;
        };
        let db = DatabaseService::new(&self.project_root);
        let glossary = GlossaryService::new(&self.project_root);
        let rules = AssistantRuleService::new(&self.project_root);
        self.assistant_scan = scan_wikitext(&wt, &game, &db, &glossary, &rules, st.as_ref());
    }

    fn sync_scan_to_tab_state(&mut self) {
        let scan = self.assistant_scan.clone();
        let Some(tab) = self.active_tab_mut() else {
            return;
        };
        let st = tab
            .assistant_state
            .get_or_insert_with(AssistantState::default);
        for w in &scan.wikilinks {
            if !w.draft_vi.trim().is_empty() {
                st.wikilink_map.insert(w.target.clone(), w.draft_vi.clone());
            }
        }
        for ib in &scan.infobox {
            if !ib.draft_vi.trim().is_empty() {
                st.infobox_drafts
                    .insert(format!("{}:{}", ib.line_number, ib.key), ib.draft_vi.clone());
            }
        }
        for tp in &scan.templates {
            if !tp.draft_vi.trim().is_empty() {
                st.template_drafts.insert(
                    format!("{}:{}:{}", tp.line_number, tp.template_name, tp.param_key),
                    tp.draft_vi.clone(),
                );
            }
        }
        for ar in &scan.auto_rules {
            if !ar.draft_vi.trim().is_empty() {
                st.auto_drafts
                    .insert(ar.line_number.to_string(), ar.draft_vi.clone());
            }
        }
        for iw in &scan.interwiki {
            if !iw.lang_code.trim().is_empty() {
                st.interwiki_drafts
                    .insert(iw.lang_code.clone(), iw.title.clone());
            }
        }
        for r in &scan.refs {
            if !r.draft_vi.trim().is_empty() {
                st.ref_drafts
                    .insert(r.index.to_string(), r.draft_vi.clone());
            }
        }
        for pr in &scan.prose {
            if !pr.draft_vi.trim().is_empty() {
                st.prose_drafts
                    .insert(pr.line_number.to_string(), pr.draft_vi.clone());
            }
        }
    }

    fn run_db_lookup(&mut self) {
        let q = self.db_query.trim();
        if q.is_empty() {
            self.db_result = PaginatedSearchResult::default();
            return;
        }
        let db = DatabaseService::new(&self.project_root);
        let game_filter =
            (!self.db_game.eq_ignore_ascii_case("all")).then_some(self.db_game.as_str());
        self.db_result = db.search_game_data_paginated(
            game_filter,
            q,
            &self.db_column,
            self.db_case_sensitive,
            self.db_page,
            20,
        );
    }

    fn refresh_glossary_list(&mut self) {
        self.glossary_cache.reload();
        let svc = GlossaryService::new(&self.project_root);
        let cat_filter = self.glossary_category.to_lowercase();
        let q = self.glossary_search.trim().to_lowercase();
        let mut rows = Vec::new();
        for (cat, map) in svc.categorized() {
            if cat_filter != "all" && cat != &cat_filter {
                continue;
            }
            for (en, vi) in map {
                if !q.is_empty()
                    && !en.to_lowercase().contains(&q)
                    && !vi.to_lowercase().contains(&q)
                {
                    continue;
                }
                rows.push((cat.clone(), en.clone(), vi.clone()));
            }
        }
        self.glossary_items = rows;
    }

    fn apply_assistant_block<F>(&mut self, block: &str, label: &str, transform: F)
    where
        F: FnOnce(&str, &AssistantScan) -> String,
    {
        self.sync_scan_to_tab_state();
        let scan_snapshot = self.assistant_scan.clone();
        let Some(tab) = self.active_tab_mut() else {
            return;
        };
        let before = tab.content.text();
        let after = transform(&before, &scan_snapshot);
        if after == before {
            self.toast = Some((false, strings::fmt(stt::ASSISTANT_NO_CHANGES, &[("label", label)])));
            return;
        }
        tab.push_undo_snapshot(before.clone());
        let st = tab
            .assistant_state
            .get_or_insert_with(AssistantState::default);
        match block {
            "wikilink" => {
                st.backup_wikilink = Some(before);
                for w in &scan_snapshot.wikilinks {
                    if !w.draft_vi.trim().is_empty() && !st.wikilink_replaced.contains(&w.target) {
                        st.wikilink_replaced.push(w.target.clone());
                    }
                }
            }
            "infobox" => {
                st.backup_infobox = Some(before);
                for ib in &scan_snapshot.infobox {
                    let k = format!("{}:{}", ib.line_number, ib.key);
                    if !ib.draft_vi.trim().is_empty() && !st.infobox_applied.contains(&k) {
                        st.infobox_applied.push(k);
                    }
                }
            }
            "template" => {
                st.backup_template = Some(before);
                for tp in &scan_snapshot.templates {
                    let k = format!("{}:{}:{}", tp.line_number, tp.template_name, tp.param_key);
                    if !tp.draft_vi.trim().is_empty() && !st.template_applied.contains(&k) {
                        st.template_applied.push(k);
                    }
                }
            }
            "auto" => {
                st.backup_auto = Some(before);
                for ar in &scan_snapshot.auto_rules {
                    let ln = ar.line_number as i32;
                    if !ar.draft_vi.trim().is_empty() && !st.auto_applied.contains(&ln) {
                        st.auto_applied.push(ln);
                    }
                }
            }
            "interwiki" => {
                st.backup_interwiki = Some(before);
                for iw in &scan_snapshot.interwiki {
                    if iw.enabled && !iw.title.trim().is_empty() && !st.interwiki_applied.contains(&iw.lang_code) {
                        st.interwiki_applied.push(iw.lang_code.clone());
                    }
                }
            }
            "ref" => {
                st.backup_ref = Some(before);
                for r in &scan_snapshot.refs {
                    let k = r.index.to_string();
                    if !r.draft_vi.trim().is_empty() && !st.ref_applied.contains(&k) {
                        st.ref_applied.push(k);
                    }
                }
            }
            "prose" => {
                st.backup_prose = Some(before);
                for pr in &scan_snapshot.prose {
                    let ln = pr.line_number as i32;
                    if !pr.draft_vi.trim().is_empty() && !st.prose_applied.contains(&ln) {
                        st.prose_applied.push(ln);
                    }
                }
            }
            _ => {
                st.backup_global = Some(before);
            }
        }
        tab.content = text_editor::Content::with_text(&after);
        tab.dirty = true;
        tab.preview_html = None;
        self.rescan_active_tab_assistant();
        self.save_session();
        self.toast = Some((true, strings::fmt(stt::ASSISTANT_APPLIED, &[("label", label)])));
    }

    fn revert_assistant_block(&mut self, block: &str, label: &str) {
        let Some(tab) = self.active_tab_mut() else {
            return;
        };
        let Some(st) = tab.assistant_state.as_mut() else {
            return;
        };
        let restored = match block {
            "wikilink" => st.backup_wikilink.take(),
            "infobox" => st.backup_infobox.take(),
            "template" => st.backup_template.take(),
            "auto" => st.backup_auto.take(),
            "interwiki" => st.backup_interwiki.take(),
            "ref" => st.backup_ref.take(),
            "prose" => st.backup_prose.take(),
            _ => st.backup_global.take(),
        };
        if let Some(prev) = restored {
            let cur = tab.content.text();
            tab.push_undo_snapshot(cur);
            tab.content = text_editor::Content::with_text(&prev);
            tab.dirty = true;
            tab.preview_html = None;
            self.rescan_active_tab_assistant();
            self.save_session();
            self.toast = Some((true, strings::fmt(stt::ASSISTANT_REVERTED, &[("label", label)])));
        }
    }

    fn save_session(&mut self) {
        self.session_dirty = true;
    }

    fn flush_session_now(&mut self) {
        let now_str = Local::now().format("%H:%M:%S").to_string();
        let active = self.active_tab();
        let container = TabSessionContainer {
            active_tab_id: self.active_tab_id,
            tab_counter: self.tab_counter,
            current_file_path: active.and_then(|t| t.file_path.clone()),
            current_game: active.map(|t| t.game.clone()),
            title_en: active.map(|t| t.title_en.clone()).unwrap_or_default(),
            title_vi: active.map(|t| t.title_vi.clone()).unwrap_or_default(),
            last_saved_time: now_str.clone(),
            is_preview_active: false,
            last_parsed_html: active.and_then(|t| t.preview_html.clone()),
            last_parsed_wikitext: active.map(|t| t.last_parsed_wikitext.clone()),
            last_parsed_game: active.map(|t| t.last_parsed_game.clone()),
            preview_article_title: active.map(|t| t.title_vi.clone()),
            preview_article_meta: None,
            article_queue: self.queue.clone(),
            current_queue_index: self.queue_index,
            tabs: self
                .tabs
                .iter()
                .map(|t| t.to_session(t.id == self.active_tab_id))
                .collect(),
        };
        if container.save_to_dir(&self.app_dir).is_ok() {
            self.last_saved_time = now_str;
            self.session_dirty = false;
        }
    }

    fn sync_preview_task(&self) -> Task<Message> {
        let visible = self.screen == Screen::Translate
            && self.assistant_mode == AssistantViewMode::Off
            && self.preview_mode != PreviewMode::EditorOnly
            && !self.has_overlay_open()
            && !self.motion.any_translate_panel_animating()
            && !self.resizing_sidebar
            && self.webview_unavailable.is_none();

        let (html, html_sig) = if visible {
            if let Some(tab) = self.active_tab() {
                let title = if !tab.title_vi.trim().is_empty() {
                    tab.title_vi.as_str()
                } else if !tab.title_en.trim().is_empty() {
                    tab.title_en.as_str()
                } else {
                    tab.title.as_str()
                };
                if let Some(ref body) = tab.preview_html {
                    let full = build_fandom_preview_html(body, title, &tab.game, self.app_theme);
                    let sig = hash_preview_sig(&full, self.app_theme);
                    (Some(full), sig)
                } else {
                    (None, 0)
                }
            } else {
                (None, 0)
            }
        } else {
            (None, 0)
        };

        let req = WebViewSyncRequest {
            visible,
            bounds: self.preview_bounds,
            html,
            html_sig,
            theme: self.app_theme,
        };

        window::oldest().and_then(move |id| {
            let r = req.clone();
            window::run(id, move |win| sync_child_webview(win, r)).map(Message::WebViewSynced)
        })
    }

    fn refresh_preview_task(&mut self) -> Task<Message> {
        let Some(tab) = self.active_tab() else {
            return Task::none();
        };
        let tab_id = tab.id;
        let game = tab.game.clone();
        let title = if !tab.title_vi.trim().is_empty() {
            tab.title_vi.clone()
        } else {
            tab.title_en.clone()
        };
        let wikitext = tab.content.text();

        if wikitext.trim().is_empty() {
            if let Some(t) = self.active_tab_mut() {
                t.preview_html = Some(st::PREVIEW_EMPTY_HTML.into());
            }
            self.preview_error = None;
            return self.sync_preview_task();
        }

        let cache_key = preview_cache_key(&game, &wikitext);
        if let Some(cached) = self.preview_cache.get(&cache_key).cloned() {
            if let Some(t) = self.active_tab_mut() {
                t.preview_html = Some(cached);
                t.last_parsed_wikitext = wikitext;
                t.last_parsed_game = game;
            }
            self.preview_error = None;
            return self.sync_preview_task();
        }

        self.preview_loading = true;
        self.preview_error = None;
        let base_dir = self.project_root.clone();
        let wt_send = wikitext.clone();
        let game_send = game.clone();
        Task::perform(
            async move {
                let api = FandomApiService::new(&base_dir);
                api.parse_wikitext_to_html(&game_send, &title, &wt_send).await
            },
            move |result| Message::PreviewParsed {
                tab_id,
                game,
                wikitext,
                result,
            },
        )
    }

    fn fetch_recent_changes_task(&mut self) -> Task<Message> {
        let game = self
            .active_tab()
            .map(|t| t.game.clone())
            .unwrap_or_else(|| "hsr".to_string());
        self.recent_changes_loading = true;
        let base_dir = self.project_root.clone();
        Task::perform(
            async move {
                let api = FandomApiService::new(&base_dir);
                api.fetch_recent_changes(&game, None).await.changes
            },
            Message::RecentChangesLoaded,
        )
    }

    fn apply_en_wikitext_to_tab(
        &mut self,
        tab_id: i32,
        game: String,
        title_en: String,
        title_vi: Option<String>,
        wt: String,
        vi_check_failed: bool,
    ) -> Task<Message> {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            let prev = tab.content.text();
            if !prev.is_empty() {
                tab.push_undo_snapshot(prev);
            }
            tab.game = game;
            tab.title_en = title_en.clone();
            if let Some(vi) = title_vi.filter(|s| !s.is_empty()) {
                tab.title_vi = vi.clone();
                if tab.file_path.is_none() {
                    tab.title = vi;
                }
            } else if tab.file_path.is_none() {
                tab.title = title_en.clone();
            }
            tab.source_content = wt.clone();
            tab.set_text_and_refresh(&wt);
            tab.dirty = true;
            tab.preview_html = None;
        }
        self.save_session();
        if vi_check_failed {
            self.toast = Some((false, stt::VI_CHECK_FAILED_FALLBACK.to_string()));
        } else {
            self.toast = Some((
                true,
                strings::fmt(stt::EN_FETCHED, &[("title", &title_en)]),
            ));
        }
        if self.preview_mode != PreviewMode::EditorOnly {
            return self.refresh_preview_task();
        }
        Task::none()
    }

    fn fetch_en_for_active_tab(&mut self, check_vi_exists: bool) -> Task<Message> {
        let Some(tab) = self.active_tab_mut() else {
            return Task::none();
        };
        let clean_title = extract_title_from_url_or_input(&tab.title_en);
        if clean_title.is_empty() {
            self.toast = Some((false, stt::NEED_EN_TITLE.into()));
            return Task::none();
        }
        tab.title_en = clean_title.clone();
        let tab_id = tab.id;
        let game = tab.game.clone();
        let user_vi = (!tab.title_vi.trim().is_empty()).then(|| tab.title_vi.trim().to_string());
        self.fetching_en = true;
        let base_dir = self.project_root.clone();
        let g_req = game.clone();
        let t_req = clean_title.clone();

        Task::perform(
            async move {
                let api = FandomApiService::new(&base_dir);
                let wt = api.fetch_wiki_en_content(&g_req, &t_req).await;
                let mut ol_vi = wt
                    .as_deref()
                    .and_then(extract_vietnamese_title_from_wikitext);
                if ol_vi.is_none() && wt.is_some() {
                    let sub = format!("{t_req}/Other Languages");
                    if let Some(ol_wt) = api.fetch_wiki_en_content(&g_req, &sub).await {
                        ol_vi = extract_vietnamese_title_from_wikitext(&ol_wt);
                    }
                }
                let mut existing_vi: Option<(String, Option<String>)> = None;
                let mut vi_check_failed = false;
                if check_vi_exists && wt.is_some() {
                    let langlink_vi = api.fetch_wiki_en_vi_langlink(&g_req, &t_req).await;
                    let db_glossary_vi = GlossaryService::new(&base_dir)
                        .lookup_ci(&t_req)
                        .map(str::to_string)
                        .or_else(|| {
                            DatabaseService::new(&base_dir)
                                .get_translation_by_source_text(Some(&g_req), &t_req, "en_to_vi")
                        });
                    let candidates = collect_vi_title_candidates(
                        user_vi.as_deref(),
                        langlink_vi.as_deref(),
                        ol_vi.as_deref(),
                        db_glossary_vi.as_deref(),
                    );
                    for cand in candidates {
                        let chk = api.check_wiki_vi_page_exists(&g_req, &cand).await;
                        if chk.check_failed {
                            vi_check_failed = true;
                            continue;
                        }
                        if chk.exists {
                            let resolved = chk.normalized_title.unwrap_or(cand);
                            existing_vi = Some((resolved, chk.base_timestamp));
                            vi_check_failed = false;
                            break;
                        }
                    }
                }
                (wt, ol_vi, existing_vi, vi_check_failed)
            },
            move |(wikitext, title_vi, existing_vi, vi_check_failed)| Message::WikiEnFetched {
                tab_id,
                game,
                title_en: clean_title,
                wikitext,
                title_vi,
                existing_vi,
                vi_check_failed,
            },
        )
    }

    fn refresh_local_disk_state(&mut self) {
        let db = DatabaseService::new(&self.project_root);
        let dl = DownloadService::new(&self.project_root);
        let proj = ProjectService::new(&self.project_root);
        let hist = HistoryService::new(&self.project_root);

        let versions = dl.load_versions();
        self.storage = proj.compute_storage_stats();
        self.recent_files = hist.merged_recent_files(&proj);

        let defs: [(&'static str, &'static str, &'static str, &'static [u8], u64); 3] = [
            ("genshin", sc::GAME_GENSHIN_FULL, sc::GAME_GI_BADGE, POSTER_GENSHIN_PNG, self.storage.gi_json_bytes),
            ("hsr", sc::GAME_HSR_FULL, sc::GAME_HSR_SHORT, POSTER_HSR_PNG, self.storage.hsr_json_bytes),
            ("zzz", sc::GAME_ZZZ_FULL, sc::GAME_ZZZ_SHORT, POSTER_ZZZ_PNG, self.storage.zzz_json_bytes),
        ];

        let row_counts = db.game_row_counts();
        let total_db_rows: u64 = row_counts.values().sum();

        let mut next_games = Vec::with_capacity(3);
        for (gid, name, short, poster_bytes, json_bytes) in defs {
            let existing = self.games.iter().find(|g| g.game_id == gid);
            let game_rows = row_counts.get(gid).copied().unwrap_or(0);
            let installed = game_rows > 0 || json_bytes > 0;
            let installed_version = dl.get_game_version(gid, "");
            let detected_version = versions.get(&format!("{gid}_detected")).cloned();
            let has_update = installed
                && detected_version
                    .as_deref()
                    .is_some_and(|det| is_version_newer(det, &installed_version));
            let db_share = if total_db_rows > 0 && game_rows > 0 {
                ((self.storage.db_bytes as u128 * game_rows as u128) / total_db_rows as u128) as u64
            } else {
                0
            };

            next_games.push(GameCardState {
                game_id: gid,
                display_name: name,
                short_name: short,
                poster: existing
                    .map(|e| e.poster.clone())
                    .unwrap_or_else(|| image::Handle::from_bytes(poster_bytes)),
                installed,
                installed_version,
                detected_version,
                has_update,
                size_bytes: json_bytes + db_share,
                downloading: existing.is_some_and(|e| e.downloading),
                dl_closing: existing.is_some_and(|e| e.dl_closing),
                progress_pct: existing.map(|e| e.progress_pct).unwrap_or(0),
                progress_msg: existing.map(|e| e.progress_msg.clone()).unwrap_or_default(),
                dl_spring: existing
                    .map(|e| e.dl_spring)
                    .unwrap_or_else(|| Spring::new(0.0, SpringConfig::PANEL)),
                progress_spring: existing
                    .map(|e| e.progress_spring)
                    .unwrap_or_else(|| Spring::new(0.0, SpringConfig::PROGRESS)),
            });
        }
        self.games = next_games;
    }

    fn any_loading(&self) -> bool {
        self.stats_loading
            || self.calendar_loading
            || self.fetching_en
            || self.recent_changes_loading
            || self.preview_loading
            || self.assistant_scanning
            || self.assistant_lookup_loading
            || self.publish_checking
            || self.publishing
            || self.bot_verifying
            || self.ai_testing
            || self.ai_fetching_models
            || self.bulk_ai_running
            || self.asst_ai_running.is_some()
            || self.ai_selection_modal.as_ref().is_some_and(|m| m.loading)
            || self.checking_app_update
            || self.applying_app_update
            || self.checking_updates
            || self.onboarding.wv2_downloading
            || self.onboarding.bot_verifying
            || self.download_size_checking
            || self.deleting_game.is_some()
    }

    fn any_download_anim(&self) -> bool {
        self.games.iter().any(|g| {
            g.downloading
                && (g.dl_closing
                    || g.dl_spring.is_active()
                    || g.progress_spring.is_active())
        })
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = iced::event::listen_with(|event, status, _win| {
            static CTRL_HELD: AtomicBool = AtomicBool::new(false);
            match event {
                iced::Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                    CTRL_HELD.store(m.control(), Ordering::Relaxed);
                    None
                }
                iced::Event::Window(window::Event::Unfocused) => {
                    CTRL_HELD.store(false, Ordering::Relaxed);
                    None
                }
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key, modifiers, ..
                }) => {
                    CTRL_HELD.store(modifiers.control(), Ordering::Relaxed);
                    let is_bare_slash = matches!(&key, Key::Character(c) if c.as_str() == "/")
                        && !modifiers.control()
                        && !modifiers.alt();
                    if is_bare_slash && status == iced::event::Status::Captured {
                        None
                    } else {
                        Some(Message::KeyPressed(key, modifiers))
                    }
                }
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    LAST_WINDOW_CURSOR_X.store(position.x.to_bits(), Ordering::Relaxed);
                    LAST_WINDOW_CURSOR_Y.store(position.y.to_bits(), Ordering::Relaxed);
                    None
                }
                iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta })
                    if CTRL_HELD.load(Ordering::Relaxed) =>
                {
                    let dy = match delta {
                        iced::mouse::ScrollDelta::Lines { y, .. } => y,
                        iced::mouse::ScrollDelta::Pixels { y, .. } => y,
                    };
                    if dy > 0.0 {
                        Some(Message::UiScaleStep(0.05))
                    } else if dy < 0.0 {
                        Some(Message::UiScaleStep(-0.05))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        });

        let resizes = window::resize_events().map(|(_id, sz)| Message::WindowResized(sz));
        let close_reqs = window::close_requests().map(|_| Message::CloseWindow);

        let mut subs = vec![keys, resizes, close_reqs];

        if self.screen == Screen::Translate {
            subs.push(
                iced::time::every(Duration::from_secs(30)).map(|_| Message::AutoSaveTick),
            );
        }

        if let Some(secs) = self.settings.auto_save_interval_secs() {
            subs.push(
                iced::time::every(Duration::from_secs(secs.max(30)))
                    .map(|_| Message::AutoSaveTick),
            );
        }

        if self.settings.auto_scan_recent && self.screen == Screen::Translate {
            let rc_secs = self.settings.recent_changes_interval_secs().max(60);
            subs.push(
                iced::time::every(Duration::from_secs(rc_secs))
                    .map(|_| Message::RecentChangesTick),
            );
        }

        if self.settings.enable_discord_rpc {
            subs.push(
                iced::time::every(Duration::from_secs(15)).map(|_| Message::DiscordTick),
            );
        }

        if self.dragging_pill.is_some() {
            subs.push(iced::event::listen_with(wheel_adjust_listener));
        }

        if self.resizing_sidebar {
            subs.push(iced::event::listen_with(sidebar_resize_listener));
        }

        if self.dragging_tab.is_some() {
            subs.push(iced::event::listen_with(tab_drag_listener));
        }

        if self.motion.is_active(self.any_loading(), self.any_download_anim()) {
            subs.push(window::frames().map(Message::AnimFrame));
        }

        if self.toast_hide_at.is_some() {
            subs.push(
                iced::time::every(Duration::from_millis(250))
                    .map(|_| Message::ToastAutoHideTick),
            );
        }

        Subscription::batch(subs)
    }

    fn show_toast(&mut self, ok: bool, message: impl Into<String>) {
        let msg = message.into();
        self.active_toast = Some((ok, msg.clone()));
        self.last_toast = Some((ok, msg));
        let secs = if ok { 3 } else { 4 };
        self.toast_hide_at = Some(Instant::now() + Duration::from_secs(secs));
    }

    fn dismiss_toast(&mut self) {
        self.active_toast = None;
        self.toast_hide_at = None;
    }

    fn push_notification(&mut self, ok: bool, message: impl Into<String>) {
        let msg = message.into();
        self.notif_seq = self.notif_seq.wrapping_add(1);
        let item = NotificationItem {
            id: self.notif_seq,
            ok,
            message: msg.clone(),
            time_str: Local::now().format("%H:%M:%S").to_string(),
            read: self.notif_panel_open,
        };
        self.notifications.insert(0, item);
        self.notifications.truncate(30);
        self.motion.notif_clearing = false;
        self.motion.notif_clear.snap(1.0);
        self.motion.trigger_bell_pop();
        if !self.notif_panel_open {
            self.show_toast(ok, msg);
        }
    }

    /// Synchronizes all modal, pill, panel, and accordion spring targets from current app flags.
    /// Returns `true` if a Translate workspace panel just started animating (so WebView2 hides cleanly).
    fn sync_motion_targets(&mut self) -> bool {
        let reduced = self.motion.reduced;
        let panels_before = self.motion.any_translate_panel_animating();
        let was_active = self.motion.is_active(self.any_loading(), self.any_download_anim());

        // Cache last confirm dialog payload so exit animation still renders readable text
        if let Some(ref act) = self.confirm_action {
            self.last_confirm_action = Some(act.clone());
        } else if !self.motion.confirm.is_mounted() {
            self.last_confirm_action = None;
        }

        self.motion.notif.set_open(self.notif_panel_open, reduced);
        self.motion
            .toast
            .set_open(self.active_toast.is_some() && !self.notif_panel_open, reduced);
        if self.active_toast.is_none() && !self.motion.toast.is_mounted() {
            self.last_toast = None;
        }
        self.motion.settings.set_open(self.settings_open, reduced);
        self.motion.palette.set_open(self.palette_open, reduced);
        self.motion.queue.set_open(self.queue_modal_open, reduced);
        self.motion.publish.set_open(self.publish_modal_open, reduced);
        self.motion.shortcuts.set_open(self.shortcuts_modal_open, reduced);
        self.motion.confirm.set_open(self.confirm_action.is_some(), reduced);

        if let Some(ref lb) = self.guides.lightbox {
            self.guides.last_lightbox = Some(lb.clone());
        } else if !self.motion.guide_lightbox.is_mounted() {
            self.guides.last_lightbox = None;
        }
        self.motion
            .guide_lightbox
            .set_open(self.guides.lightbox.is_some(), reduced);

        let pill_cfg = if reduced {
            SpringConfig::REDUCED_FADE
        } else {
            SpringConfig::PILL
        };
        self.motion
            .palette_highlight
            .set_target_with(self.palette_selected as f32, pill_cfg);

        let settings_idx = match self.settings_tab {
            SettingsTab::System => 0.0,
            SettingsTab::FandomBot => 1.0,
            SettingsTab::Ai => 2.0,
            SettingsTab::Credits => 3.0,
        };
        self.motion.settings_pill.set_target_with(settings_idx, pill_cfg);

        let assistant_idx = match self.assistant_tab {
            AssistantTab::Auto => 0.0,
            AssistantTab::Interwiki => 1.0,
            AssistantTab::Prose => 2.0,
        };
        self.motion.assistant_pill.set_target_with(assistant_idx, pill_cfg);

        let lookup_idx = match self.lookup_tab {
            LookupTab::Database => 0.0,
            LookupTab::Glossary => 1.0,
            LookupTab::BulkPrompt => 2.0,
        };
        self.motion.lookup_pill.set_target_with(lookup_idx, pill_cfg);

        let panel_cfg = if reduced {
            SpringConfig::REDUCED_FADE
        } else {
            SpringConfig::PANEL
        };
        self.motion
            .sidebar
            .set_target_with(if self.sidebar_open { 1.0 } else { 0.0 }, panel_cfg);
        self.motion
            .lookup_drawer
            .set_target_with(if self.lookup_drawer_open { 1.0 } else { 0.0 }, panel_cfg);
        self.motion
            .find_bar
            .set_target_with(if self.find_open { 1.0 } else { 0.0 }, panel_cfg);

        let asst_target = match self.assistant_mode {
            AssistantViewMode::Off => 0.0,
            AssistantViewMode::Split => 0.5,
            AssistantViewMode::Full => 1.0,
        };
        self.motion.assistant_split.set_target_with(asst_target, panel_cfg);

        self.motion
            .acc_wikilinks
            .set_target_with(if self.open_wikilinks { 1.0 } else { 0.0 }, panel_cfg);
        self.motion
            .acc_infobox
            .set_target_with(if self.open_infobox { 1.0 } else { 0.0 }, panel_cfg);
        self.motion
            .acc_templates
            .set_target_with(if self.open_templates { 1.0 } else { 0.0 }, panel_cfg);
        self.motion
            .acc_auto_rules
            .set_target_with(if self.open_auto_rules { 1.0 } else { 0.0 }, panel_cfg);
        self.motion
            .acc_refs
            .set_target_with(if self.open_refs { 1.0 } else { 0.0 }, panel_cfg);

        let now_active = self.motion.is_active(self.any_loading(), self.any_download_anim());
        if !was_active && now_active {
            self.motion.wake();
        }
        let panels_now = self.motion.any_translate_panel_animating();
        !panels_before && panels_now
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        let is_anim_frame = matches!(msg, Message::AnimFrame(_));
        let task = self.update_inner(msg);
        if let Some((ok, text)) = self.toast.take() {
            self.show_toast(ok, text);
        }
        if !is_anim_frame && self.sync_motion_targets() {
            return Task::batch([task, self.sync_preview_task()]);
        }
        task
    }

    fn update_inner(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::DragWindow => window::oldest().and_then(window::drag),
            Message::DragResize(dir) => {
                if self.window_maximized {
                    return Task::none();
                }
                window::oldest().and_then(move |id| window::drag_resize(id, dir))
            }
            Message::MinimizeWindow => window::oldest().and_then(|id| window::minimize(id, true)),
            Message::ToggleMaximizeWindow => Task::batch([
                window::oldest().and_then(|id| {
                    window::toggle_maximize(id)
                        .chain(window::is_maximized(id))
                        .map(Message::WindowMaximizedChanged)
                }),
                self.sync_preview_task(),
            ]),
            Message::CloseWindow => {
                if matches!(self.confirm_action, Some(ConfirmAction::CloseAppUnsaved { .. })) {
                    return Task::none();
                }
                let titles = self.unsaved_tab_titles();
                if !titles.is_empty() {
                    self.confirm_action = Some(ConfirmAction::CloseAppUnsaved { titles });
                    return self.sync_preview_task();
                }
                self.perform_exit()
            }
            Message::WindowMaximizedChanged(maximized) => {
                self.window_maximized = maximized;
                Task::none()
            }
            Message::WindowResized(sz) => {
                if sz.width > 0.0 && sz.height > 0.0 {
                    let phys_w = sz.width * self.ui_scale;
                    let phys_h = sz.height * self.ui_scale;
                    self.last_physical_size = Size::new(phys_w, phys_h);
                    let active_setting = if self.settings_open {
                        self.settings_draft.effective_ui_scale()
                    } else {
                        self.settings.effective_ui_scale()
                    };
                    if active_setting <= 0.0 {
                        self.ui_scale = compute_screen_scale(phys_w, phys_h);
                    }
                }
                Task::batch([
                    window::oldest()
                        .and_then(window::is_maximized)
                        .map(Message::WindowMaximizedChanged),
                    self.sync_preview_task(),
                ])
            }

            Message::SwitchScreen(scr) => {
                self.set_screen(scr);
                match scr {
                    Screen::Onboarding | Screen::Guides | Screen::Home => self.sync_preview_task(),
                    Screen::Translate => {
                        let mut tasks = vec![self.sync_preview_task()];
                        if self.recent_changes.is_empty() && !self.recent_changes_loading {
                            tasks.push(self.fetch_recent_changes_task());
                        }
                        Task::batch(tasks)
                    }
                }
            }

            Message::ToggleGuides => {
                if self.screen == Screen::Guides {
                    self.exit_guides()
                } else {
                    self.open_guides(None, false);
                    self.sync_preview_task()
                }
            }
            Message::Guides(gmsg) => match gmsg {
                GuidesMsg::Back => self.exit_guides(),
                GuidesMsg::SelectGuide(id) => {
                    if self.guides.selected_id != id {
                        self.guides.select(id);
                        self.motion.trigger_guide_enter();
                    }
                    Task::none()
                }
                GuidesMsg::SearchChanged(q) => {
                    self.guides.search_query = q;
                    let matches =
                        filter_guides(&self.guides.search_query, &self.guides.selected_category);
                    if !matches.iter().any(|g| g.id == self.guides.selected_id) {
                        if let Some(first) = matches.first() {
                            self.guides.select(first.id);
                            self.motion.trigger_guide_enter();
                        }
                    }
                    Task::none()
                }
                GuidesMsg::SelectCategory(cat) => {
                    self.guides.selected_category = cat;
                    let matches =
                        filter_guides(&self.guides.search_query, &self.guides.selected_category);
                    if !matches.iter().any(|g| g.id == self.guides.selected_id) {
                        if let Some(first) = matches.first() {
                            self.guides.select(first.id);
                            self.motion.trigger_guide_enter();
                        }
                    }
                    Task::none()
                }
                GuidesMsg::LinkClicked(url) => {
                    let s = url.as_str();
                    if s.starts_with("http://") || s.starts_with("https://") {
                        open_url_in_browser(s);
                    }
                    Task::none()
                }
                GuidesMsg::OpenImageLightbox(url, caption) => {
                    self.guides.lightbox = Some((url, caption));
                    Task::none()
                }
                GuidesMsg::CloseImageLightbox => {
                    self.guides.lightbox = None;
                    Task::none()
                }
            },

            Message::ToggleTheme => {
                self.app_theme = self.app_theme.toggle();
                self.motion.trigger_theme(self.app_theme == AppTheme::Light);
                let _ = ThemeStore::new(&self.app_dir).save(self.app_theme);
                self.sync_preview_task()
            }
            Message::UiScaleStep(delta) => {
                let next = ((self.ui_scale + delta) * 20.0).round() / 20.0;
                self.ui_scale = next.clamp(0.85, 1.6);
                self.settings.ui_scale = self.ui_scale;
                self.settings_draft.ui_scale = self.ui_scale;
                let _ = self.settings.save_to_dir(&self.app_dir);
                self.sync_preview_task()
            }
            Message::UiScaleReset => {
                self.settings.ui_scale = 0.0;
                self.settings_draft.ui_scale = 0.0;
                self.ui_scale = compute_screen_scale(
                    self.last_physical_size.width,
                    self.last_physical_size.height,
                );
                let _ = self.settings.save_to_dir(&self.app_dir);
                self.sync_preview_task()
            }

            Message::TogglePalette => {
                self.palette_open = !self.palette_open;
                self.palette_query.clear();
                self.palette_selected = 0;
                if self.palette_open {
                    self.settings_open = false;
                    self.queue_modal_open = false;
                    self.publish_modal_open = false;
                    Task::batch([operation::focus(palette_input_id()), self.sync_preview_task()])
                } else {
                    self.sync_preview_task()
                }
            }
            Message::ClosePalette => {
                self.palette_open = false;
                self.sync_preview_task()
            }
            Message::PaletteQueryChanged(q) => {
                self.palette_query = q;
                self.palette_selected = 0;
                Task::none()
            }
            Message::PaletteCategoryChanged(cat) => {
                self.palette_category = cat;
                self.palette_selected = 0;
                Task::none()
            }
            Message::PaletteMove(delta) => {
                let is_translate = self.screen == Screen::Translate;
                let count =
                    filter_commands(&self.palette_query, is_translate, self.palette_category).len();
                if count > 0 {
                    let next = (self.palette_selected as isize + delta).rem_euclid(count as isize);
                    self.palette_selected = next as usize;
                }
                Task::none()
            }
            Message::PaletteSubmit => {
                let is_translate = self.screen == Screen::Translate;
                let matches =
                    filter_commands(&self.palette_query, is_translate, self.palette_category);
                if let Some(cmd) = matches.get(self.palette_selected) {
                    let id = cmd.id;
                    self.palette_open = false;
                    return self.update(Message::RunCommand(id));
                }
                self.palette_open = false;
                self.sync_preview_task()
            }
            Message::RunCommand(cmd) => {
                self.palette_open = false;
                match cmd {
                    CommandId::GoHome => self.update(Message::SwitchScreen(Screen::Home)),
                    CommandId::GoTranslate => self.update(Message::SwitchScreen(Screen::Translate)),
                    CommandId::OpenProjectFile => {
                        let dir = self.project_root.join("projects");
                        let initial_dir = if dir.exists() { dir } else { self.project_root.clone() };
                        spawn_file_dialog_task(false, None, initial_dir)
                    }
                    CommandId::OpenSettingsSystem => {
                        self.update(Message::OpenSettings(SettingsTab::System))
                    }
                    CommandId::OpenSettingsBot => {
                        self.update(Message::OpenSettings(SettingsTab::FandomBot))
                    }
                    CommandId::ToggleTheme => self.update(Message::ToggleTheme),
                    CommandId::RefreshDashboard => {
                        self.stats_loading = true;
                        self.calendar_loading = true;
                        self.refresh_local_disk_state();
                        Task::batch([
                            spawn_stats_task(self.project_root.clone(), true),
                            spawn_calendar_task(
                                self.project_root.clone(),
                                self.calendar_filter.clone(),
                                true,
                            ),
                            self.sync_preview_task(),
                        ])
                    }
                    CommandId::CheckGameUpdates => {
                        self.update(Message::Home(HomeMsg::CheckGitUpdates))
                    }
                    CommandId::DownloadGenshin => {
                        self.update(Message::Home(HomeMsg::StartDownloadGame("genshin".into())))
                    }
                    CommandId::DownloadHsr => {
                        self.update(Message::Home(HomeMsg::StartDownloadGame("hsr".into())))
                    }
                    CommandId::DownloadZzz => {
                        self.update(Message::Home(HomeMsg::StartDownloadGame("zzz".into())))
                    }
                    CommandId::JumpCalendarToday => {
                        self.set_screen(Screen::Home);
                        Task::batch([
                            self.update(Message::Home(HomeMsg::CalendarToday)),
                            self.sync_preview_task(),
                        ])
                    }
                    CommandId::NewTab => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::NewTab))
                    }
                    CommandId::SaveActiveTab => {
                        self.update(Message::Translate(TranslateMsg::SaveActiveTab))
                    }
                    CommandId::SaveActiveTabAs => {
                        let default_name = self.active_tab().map(|tab| {
                            let raw = if !tab.title_vi.trim().is_empty() {
                                tab.title_vi.trim()
                            } else if !tab.title_en.trim().is_empty() {
                                tab.title_en.trim()
                            } else {
                                tab.title.trim()
                            };
                            format!("{}.json", sanitize_filename(raw))
                        });
                        let dir = self.project_root.join("projects");
                        let initial_dir = if dir.exists() { dir } else { self.project_root.clone() };
                        spawn_file_dialog_task(true, default_name, initial_dir)
                    }
                    CommandId::FetchWikiEn => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::FetchWikiEn))
                    }
                    CommandId::OpenPublishModal | CommandId::RunQaLint => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::OpenPublishModal))
                    }
                    CommandId::OpenQueueModal => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::OpenQueueModal))
                    }
                    CommandId::ToggleFindBar => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::ToggleFindBar))
                    }
                    CommandId::PreviewModeEditor => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::SetPreviewMode(
                            PreviewMode::EditorOnly,
                        )))
                    }
                    CommandId::PreviewModeSplit => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::SetPreviewMode(
                            PreviewMode::Split,
                        )))
                    }
                    CommandId::PreviewModeFull => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::SetPreviewMode(
                            PreviewMode::PreviewOnly,
                        )))
                    }
                    CommandId::RefreshPreview => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::RefreshPreview))
                    }
                    CommandId::ToggleSidebar => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::ToggleSidebar))
                    }
                    CommandId::ToggleAssistant => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::ToggleAssistantMode))
                    }
                    CommandId::ToggleLookupDrawer => {
                        self.set_screen(Screen::Translate);
                        self.update(Message::Translate(TranslateMsg::ToggleLookupDrawer))
                    }
                    CommandId::ToggleFocusMode => {
                        self.focus_mode = !self.focus_mode;
                        self.set_screen(Screen::Translate);
                        self.sync_preview_task()
                    }
                    CommandId::CheckAppUpdate => {
                        self.settings_draft = self.settings.clone();
                        self.settings_tab = SettingsTab::System;
                        self.settings_open = true;
                        Task::batch([
                            self.sync_preview_task(),
                            self.update(Message::Settings(SettingsMsg::CheckAppUpdate)),
                        ])
                    }
                    CommandId::OpenLogFile => {
                        let log_path = Logger::global().today_log_file_path();
                        open_external_url(&log_path.to_string_lossy());
                        Task::none()
                    }
                    CommandId::OpenAppFolder => {
                        open_external_url(&self.project_root.to_string_lossy());
                        Task::none()
                    }
                    CommandId::OpenShortcutsModal => self.update(Message::ToggleShortcutsModal),
                    CommandId::OpenOnboarding => {
                        self.enter_onboarding(true);
                        self.sync_preview_task()
                    }
                    CommandId::OpenGuides => {
                        self.open_guides(None, false);
                        self.sync_preview_task()
                    }
                    CommandId::OpenCredits => {
                        self.update(Message::OpenSettings(SettingsTab::Credits))
                    }
                    CommandId::ExitApp => self.update(Message::CloseWindow),
                }
            }
            Message::FileDialogOpenResult(path_opt) => {
                if let Some(path) = path_opt {
                    self.update(Message::Home(HomeMsg::OpenRecentFile(path)))
                } else {
                    Task::none()
                }
            }
            Message::FileDialogSaveAsResult(path_opt) => {
                if let Some(path) = path_opt {
                    self.save_active_tab_to_path(path);
                }
                Task::none()
            }

            Message::OpenSettings(tab) => {
                self.settings_draft = self.settings.clone();
                self.motion
                    .set_reduced(self.settings_draft.prefers_reduced_motion());
                self.settings_tab = tab;
                if tab == SettingsTab::Credits {
                    self.motion.trigger_credits_stagger();
                }
                self.settings_open = true;
                self.palette_open = false;
                self.publish_modal_open = false;
                self.queue_modal_open = false;
                self.bot_status = None;
                self.sync_preview_task()
            }
            Message::Settings(smsg) => match smsg {
                SettingsMsg::SwitchTab(t) => {
                    if self.settings_tab != t && t == SettingsTab::Credits {
                        self.motion.trigger_credits_stagger();
                    }
                    self.settings_tab = t;
                    Task::none()
                }
                SettingsMsg::FontFamilyChanged(v) => {
                    self.settings_draft.font_family = v;
                    Task::none()
                }
                SettingsMsg::FontSizeChanged(v) => {
                    self.settings_draft.font_size = v;
                    Task::none()
                }
                SettingsMsg::LineHeightChanged(v) => {
                    self.settings_draft.line_height = v;
                    Task::none()
                }
                SettingsMsg::UpdateIntervalChanged(v) => {
                    self.settings_draft.update_interval = v;
                    Task::none()
                }
                SettingsMsg::AutoScanToggled(v) => {
                    self.settings_draft.auto_scan_recent = v;
                    Task::none()
                }
                SettingsMsg::AutoSaveIntervalChanged(v) => {
                    self.settings_draft.auto_save_interval = v;
                    Task::none()
                }
                SettingsMsg::AutoSaveOnTypeToggled(v) => {
                    self.settings_draft.auto_save_on_type = v;
                    Task::none()
                }
                SettingsMsg::DiscordRpcToggled(v) => {
                    self.settings_draft.enable_discord_rpc = v;
                    Task::none()
                }
                SettingsMsg::ToggleTheme => self.update(Message::ToggleTheme),
                SettingsMsg::UiScaleChanged(lbl) => {
                    let scale = parse_ui_scale_label(&lbl);
                    self.settings_draft.ui_scale = scale;
                    self.ui_scale = if scale <= 0.0 {
                        compute_screen_scale(
                            self.last_physical_size.width,
                            self.last_physical_size.height,
                        )
                    } else {
                        scale
                    };
                    Task::none()
                }
                SettingsMsg::MotionPreferenceChanged(lbl) => {
                    self.settings_draft.motion_preference = parse_motion_label(&lbl);
                    self.motion
                        .set_reduced(self.settings_draft.prefers_reduced_motion());
                    Task::none()
                }
                SettingsMsg::LowSpecModeChanged(val) => {
                    self.settings_draft.low_spec_mode = if val == strings::settings::OPT_LOW_SPEC_ON {
                        Some(true)
                    } else if val == strings::settings::OPT_LOW_SPEC_OFF {
                        Some(false)
                    } else {
                        None
                    };
                    self.motion
                        .set_reduced(self.settings_draft.prefers_reduced_motion());
                    Task::none()
                }
                SettingsMsg::BotUserChanged(v) => {
                    self.settings_draft.bot_user = v;
                    Task::none()
                }
                SettingsMsg::BotPasswordChanged(v) => {
                    self.settings_draft.bot_password = v;
                    Task::none()
                }
                SettingsMsg::VerifyBotPassword => {
                    if let Err(err) = self.settings_draft.validate_bot_credentials() {
                        self.bot_status = Some((false, err));
                        return Task::none();
                    }
                    self.bot_verifying = true;
                    self.bot_status = None;
                    let base_dir = self.project_root.clone();
                    let game = self
                        .active_tab()
                        .map(|t| t.game.clone())
                        .unwrap_or_else(|| "hsr".to_string());
                    let user = self.settings_draft.bot_user.clone();
                    let pass = self.settings_draft.bot_password.clone();
                    Task::perform(
                        async move {
                            let api = FandomApiService::new(&base_dir);
                            let res = api.verify_bot_password(&game, &user, &pass).await;
                            (res.success, res.message)
                        },
                        |(ok, msg)| Message::BotVerifyFinished(ok, msg),
                    )
                }
                SettingsMsg::AiProviderChanged(label) => {
                    let preset = find_preset_by_label(&label);
                    self.settings_draft.ai_provider = preset.id.to_string();
                    if preset.id != "custom" {
                        self.settings_draft.ai_base_url = preset.base_url.to_string();
                        self.settings_draft.ai_model = preset.default_model.to_string();
                    }
                    self.ai_status = None;
                    self.ai_models.clear();
                    Task::none()
                }
                SettingsMsg::AiBaseUrlChanged(v) => {
                    self.settings_draft.ai_base_url = v;
                    Task::none()
                }
                SettingsMsg::AiModelChanged(v) => {
                    self.settings_draft.ai_model = v;
                    Task::none()
                }
                SettingsMsg::AiApiKeyChanged(v) => {
                    self.settings_draft.ai_api_key = v;
                    Task::none()
                }
                SettingsMsg::AiDirectOverwriteToggled(v) => {
                    self.settings_draft.ai_direct_overwrite = v;
                    Task::none()
                }
                SettingsMsg::AiSystemPromptChanged(v) => {
                    self.settings_draft.ai_system_prompt = v;
                    Task::none()
                }
                SettingsMsg::FetchAiModels => {
                    let cfg = Self::build_ai_request_config(&self.settings_draft);
                    self.ai_fetching_models = true;
                    self.ai_status = None;
                    Task::perform(
                        async move { fetch_models(&cfg).await },
                        Message::AiModelsFetched,
                    )
                }
                SettingsMsg::TestAiConnection => {
                    let cfg = Self::build_ai_request_config(&self.settings_draft);
                    if let Err(err) = cfg.validate() {
                        self.ai_status = Some((false, err));
                        return Task::none();
                    }
                    self.ai_testing = true;
                    self.ai_status = None;
                    Task::perform(
                        async move {
                            match test_connection(&cfg).await {
                                Ok(msg) => (true, msg),
                                Err(err) => (false, err),
                            }
                        },
                        |(ok, msg)| Message::AiTestFinished(ok, msg),
                    )
                }
                SettingsMsg::CheckAppUpdate => {
                    self.checking_app_update = true;
                    Task::perform(
                        async move {
                            check_latest_release(DEFAULT_GITHUB_REPO, env!("CARGO_PKG_VERSION")).await
                        },
                        Message::AppUpdateChecked,
                    )
                }
                SettingsMsg::ApplyAppUpdate => {
                    let zip_url = self
                        .update_check_result
                        .as_ref()
                        .and_then(|r| r.as_ref().ok())
                        .and_then(|info| info.zip_download_url.clone());
                    let Some(url) = zip_url else {
                        self.push_notification(false, stt::NO_ZIP_ASSET);
                        return Task::none();
                    };
                    self.applying_app_update = true;
                    let target_dir = self.app_dir.clone();
                    let running_exe = std::env::current_exe().ok();
                    Task::perform(
                        async move {
                            download_and_apply_zip_update(&url, &target_dir, running_exe.as_deref())
                                .await
                                .map(|files| files.len())
                        },
                        Message::AppUpdateApplied,
                    )
                }
                SettingsMsg::OpenReleasesPage => {
                    let url = self
                        .update_check_result
                        .as_ref()
                        .and_then(|r| r.as_ref().ok())
                        .map(|i| i.html_url.clone())
                        .unwrap_or_else(|| RELEASES_FALLBACK_URL.to_string());
                    open_external_url(&url);
                    Task::none()
                }
                SettingsMsg::OpenExternalUrl(url) => {
                    if !url.is_empty() {
                        open_external_url(url);
                    }
                    Task::none()
                }
                SettingsMsg::OpenOnboarding => {
                    self.enter_onboarding(true);
                    self.sync_preview_task()
                }
                SettingsMsg::OpenBotGuide => {
                    self.open_guides(Some("botpassword"), true);
                    self.sync_preview_task()
                }
                SettingsMsg::SaveAndClose => {
                    self.settings = self.settings_draft.clone();
                    let s = self.settings.effective_ui_scale();
                    self.ui_scale = if s <= 0.0 {
                        compute_screen_scale(
                            self.last_physical_size.width,
                            self.last_physical_size.height,
                        )
                    } else {
                        s
                    };
                    self.editor_font_size = self.settings.font_size_px();
                    self.motion.set_reduced(self.settings.prefers_reduced_motion());
                    self.discord.set_enabled(self.settings.enable_discord_rpc);
                    match self.settings.save_to_dir(&self.app_dir) {
                        Ok(()) => {
                            self.toast = Some((true, stt::SETTINGS_SAVED.into()));
                        }
                        Err(e) => {
                            let es = e.to_string();
                            self.push_notification(
                                false,
                                strings::fmt(stt::SETTINGS_SAVE_FAILED, &[("err", &es)]),
                            );
                        }
                    }
                    self.settings_open = false;
                    self.sync_preview_task()
                }
                SettingsMsg::Close => {
                    let s = self.settings.effective_ui_scale();
                    self.ui_scale = if s <= 0.0 {
                        compute_screen_scale(
                            self.last_physical_size.width,
                            self.last_physical_size.height,
                        )
                    } else {
                        s
                    };
                    self.motion.set_reduced(self.settings.prefers_reduced_motion());
                    self.settings_open = false;
                    self.sync_preview_task()
                }
            },
            Message::BotVerifyFinished(ok, msg) => {
                self.bot_verifying = false;
                self.bot_status = Some((ok, msg));
                Task::none()
            }
            Message::AiTestFinished(ok, msg) => {
                self.ai_testing = false;
                self.ai_status = Some((ok, msg));
                Task::none()
            }
            Message::AiModelsFetched(res) => {
                self.ai_fetching_models = false;
                match res {
                    Ok(models) => {
                        let cnt = models.len().to_string();
                        if self.settings_draft.ai_model.trim().is_empty() {
                            if let Some(first) = models.first() {
                                self.settings_draft.ai_model = first.id.clone();
                            }
                        }
                        self.ai_models = models;
                        self.ai_status = Some((
                            true,
                            strings::fmt(strings::settings::AI_MODELS_FETCHED, &[("count", &cnt)]),
                        ));
                    }
                    Err(err) => {
                        self.ai_status = Some((false, err));
                    }
                }
                Task::none()
            }
            Message::BulkAiChunkFinished {
                chunk_idx,
                total_chunks,
                start_offset,
                chunk_len,
                res,
            } => {
                if self.bulk_ai_cancel.load(Ordering::Relaxed) {
                    self.bulk_ai_running = false;
                    self.bulk_ai_progress = None;
                    self.finish_bulk_ai_apply(true);
                    return Task::none();
                }
                match res {
                    Ok(map) => {
                        let mut chunk_filled = 0usize;
                        for (local_1based, txt) in map {
                            if local_1based >= 1 && local_1based <= chunk_len {
                                let abs_idx = start_offset + (local_1based - 1);
                                if let Some(entry) = self.assistant_scan.prose.get_mut(abs_idx) {
                                    entry.draft_vi = txt;
                                    chunk_filled += 1;
                                }
                            }
                        }
                        self.bulk_ai_filled += chunk_filled;
                        self.bulk_ai_skipped += chunk_len.saturating_sub(chunk_filled);
                        self.sync_scan_to_tab_state();
                        self.save_session();

                        let next_idx = chunk_idx + 1;
                        if next_idx < total_chunks {
                            self.bulk_ai_progress = Some((next_idx + 1, total_chunks));
                            return self.spawn_bulk_ai_chunk(next_idx, total_chunks);
                        }
                        self.bulk_ai_running = false;
                        self.bulk_ai_progress = None;
                        self.finish_bulk_ai_apply(false);
                        Task::none()
                    }
                    Err(err) => {
                        self.bulk_ai_running = false;
                        self.bulk_ai_progress = None;
                        if self.bulk_ai_filled > 0 {
                            self.finish_bulk_ai_apply(true);
                        }
                        self.show_toast(false, err);
                        Task::none()
                    }
                }
            }
            Message::AiSelectionFinished { mode, source, res } => {
                if self.settings.ai_direct_overwrite {
                    match res {
                        Ok(output) => {
                            self.replace_editor_selection_with(&source, &output);
                            self.show_toast(true, st::AI_MODAL_BTN_REPLACE);
                        }
                        Err(err) => self.show_toast(false, err),
                    }
                    return Task::none();
                }
                if let Some(modal) = self.ai_selection_modal.as_mut() {
                    if modal.mode == mode && modal.source == source {
                        modal.loading = false;
                        modal.result = Some(res);
                    }
                }
                Task::none()
            }
            Message::AiSelectionModalReplace => {
                if let Some(modal) = self.ai_selection_modal.take() {
                    if let Some(Ok(output)) = modal.result {
                        self.replace_editor_selection_with(&modal.source, &output);
                        self.show_toast(true, st::AI_MODAL_BTN_REPLACE);
                    }
                }
                Task::none()
            }
            Message::AiSelectionModalCopy => {
                if let Some(Some(Ok(output))) = self.ai_selection_modal.as_ref().map(|m| m.result.as_ref()) {
                    let text_out = output.clone();
                    let preview: String = text_out.chars().take(40).collect();
                    self.show_toast(true, strings::fmt(stt::COPIED_TEXT, &[("preview", &preview)]));
                    return iced::clipboard::write(text_out);
                }
                Task::none()
            }
            Message::AiSelectionModalClose => {
                self.ai_selection_modal = None;
                Task::none()
            }
            Message::AssistantAiChunkFinished {
                block,
                chunk_idx,
                total_chunks,
                batch_indices,
                is_single_row,
                res,
            } => {
                if self.asst_ai_cancel.load(Ordering::Relaxed) {
                    self.asst_ai_running = None;
                    let total = self.asst_ai_queue.len();
                    let fs = self.asst_ai_filled.to_string();
                    let ts = total.to_string();
                    self.show_toast(
                        false,
                        strings::fmt(sas::AI_CANCELLED, &[("filled", &fs), ("total", &ts)]),
                    );
                    return Task::none();
                }
                match res {
                    Ok(map) => {
                        let mut chunk_filled = 0usize;
                        for (local_1based, txt) in map {
                            if let Some(&entry_idx) = batch_indices.get(local_1based.saturating_sub(1)) {
                                if self.apply_assistant_ai_entry(block, entry_idx, txt) {
                                    chunk_filled += 1;
                                }
                            }
                        }
                        self.asst_ai_filled += chunk_filled;
                        self.asst_ai_skipped += batch_indices.len().saturating_sub(chunk_filled);
                        self.sync_scan_to_tab_state();
                        self.save_session();

                        if !is_single_row && chunk_idx + 1 < total_chunks {
                            let next_idx = chunk_idx + 1;
                            self.asst_ai_running = Some((block, next_idx + 1, total_chunks));
                            return self.spawn_assistant_ai_chunk(block, next_idx, total_chunks);
                        }
                        self.asst_ai_running = None;
                        let total = if is_single_row { 1 } else { self.asst_ai_queue.len() };
                        let fs = self.asst_ai_filled.to_string();
                        let ts = total.to_string();
                        let ss = self.asst_ai_skipped.to_string();
                        self.show_toast(
                            true,
                            strings::fmt(
                                sas::AI_DONE,
                                &[("filled", &fs), ("total", &ts), ("skipped", &ss)],
                            ),
                        );
                        Task::none()
                    }
                    Err(err) => {
                        self.asst_ai_running = None;
                        self.show_toast(false, err);
                        Task::none()
                    }
                }
            }
            Message::AppUpdateChecked(res) => {
                self.checking_app_update = false;
                if let Ok(ref info) = res {
                    if info.has_newer {
                        self.push_notification(
                            true,
                            strings::fmt(stt::NEW_RELEASE_FOUND, &[("tag", &info.latest_tag)]),
                        );
                    }
                }
                self.update_check_result = Some(res);
                Task::none()
            }
            Message::AppUpdateApplied(res) => {
                self.applying_app_update = false;
                match res {
                    Ok(n) => {
                        let ns = n.to_string();
                        self.push_notification(
                            true,
                            strings::fmt(stt::UPDATE_EXTRACTED, &[("count", &ns)]),
                        );
                    }
                    Err(e) => {
                        self.push_notification(false, e);
                    }
                }
                Task::none()
            }

            // ---------- First-run Onboarding ----------
            Message::Onboarding(omsg) => match omsg {
                OnboardingMsg::GoStep(step) => {
                    if step == OnboardingStep::Environment && self.onboarding.wv2_version.is_none() {
                        self.onboarding.wv2_version = detect_webview2_version();
                    }
                    if self.onboarding.step != step {
                        let dir = if step.index() >= self.onboarding.step.index() {
                            1.0
                        } else {
                            -1.0
                        };
                        self.onboarding.step = step;
                        self.motion
                            .trigger_onb_step(dir, step.setup_index().unwrap_or(0) as f32);
                        if step == OnboardingStep::Environment && self.onboarding.wv2_version.is_some() {
                            self.motion.trigger_onb_celebrate();
                        }
                    }
                    Task::none()
                }
                OnboardingMsg::Back => {
                    if let Some(prev) = self.onboarding.step.prev() {
                        self.onboarding.step = prev;
                        self.motion
                            .trigger_onb_step(-1.0, prev.setup_index().unwrap_or(0) as f32);
                    }
                    Task::none()
                }
                OnboardingMsg::Next => {
                    if let Some(next) = self.onboarding.step.next() {
                        if next == OnboardingStep::Environment {
                            self.onboarding.wv2_version = detect_webview2_version();
                        }
                        self.onboarding.step = next;
                        self.motion
                            .trigger_onb_step(1.0, next.setup_index().unwrap_or(0) as f32);
                        if next == OnboardingStep::Environment && self.onboarding.wv2_version.is_some() {
                            self.motion.trigger_onb_celebrate();
                        }
                    }
                    Task::none()
                }
                OnboardingMsg::Skip => self.complete_onboarding(true),
                OnboardingMsg::Finish => self.complete_onboarding(false),
                OnboardingMsg::SelectTheme(target) => {
                    if self.app_theme != target {
                        self.app_theme = target;
                        self.motion.trigger_theme(self.app_theme == AppTheme::Light);
                        let _ = ThemeStore::new(&self.app_dir).save(self.app_theme);
                    }
                    Task::none()
                }
                OnboardingMsg::UiScaleChanged(label) => {
                    let parsed = parse_ui_scale_label(&label);
                    self.settings.ui_scale = parsed;
                    self.settings_draft.ui_scale = parsed;
                    self.ui_scale = if parsed <= 0.0 {
                        compute_screen_scale(
                            self.last_physical_size.width,
                            self.last_physical_size.height,
                        )
                    } else {
                        parsed
                    };
                    Task::none()
                }
                OnboardingMsg::RecheckWebView2 => {
                    self.onboarding.wv2_version = detect_webview2_version();
                    if self.onboarding.wv2_version.is_some() {
                        self.onboarding.wv2_notice = None;
                        self.motion.trigger_onb_celebrate();
                    } else {
                        self.onboarding.wv2_notice = Some((false, so::WV2_STILL_MISSING.into()));
                    }
                    Task::none()
                }
                OnboardingMsg::DownloadWebView2 => {
                    if self.onboarding.wv2_downloading {
                        return Task::none();
                    }
                    self.onboarding.wv2_downloading = true;
                    self.onboarding.wv2_notice = None;
                    self.motion.wake();
                    Task::perform(
                        download_webview2_bootstrapper(),
                        Message::OnboardingWv2Downloaded,
                    )
                }
                OnboardingMsg::OpenWebView2Page => {
                    open_url_in_browser(WEBVIEW2_DOWNLOAD_PAGE_URL);
                    Task::none()
                }
                OnboardingMsg::StartDownloadGame(gid) => {
                    self.update(Message::Home(HomeMsg::StartDownloadGame(gid)))
                }
                OnboardingMsg::CancelDownloadGame(gid) => {
                    self.update(Message::Home(HomeMsg::CancelDownloadGame(gid)))
                }
                OnboardingMsg::HoverGame(idx, hovered) => {
                    if let Some(sp) = self.motion.onb_game_hover.get_mut(idx) {
                        let target = if hovered { 1.0 } else { 0.0 };
                        if self.motion.reduced {
                            sp.snap(target);
                        } else {
                            sp.set_target(target);
                            self.motion.wake();
                        }
                    }
                    Task::none()
                }
                OnboardingMsg::BotUserChanged(v) => {
                    self.onboarding.bot_user = v;
                    self.onboarding.bot_dirty = true;
                    self.onboarding.bot_verified = false;
                    self.onboarding.bot_status = None;
                    Task::none()
                }
                OnboardingMsg::BotPasswordChanged(v) => {
                    self.onboarding.bot_password = v;
                    self.onboarding.bot_dirty = true;
                    self.onboarding.bot_verified = false;
                    self.onboarding.bot_status = None;
                    Task::none()
                }
                OnboardingMsg::VerifyBot => {
                    let mut tmp = self.settings.clone();
                    tmp.bot_user = self.onboarding.bot_user.clone();
                    tmp.bot_password = self.onboarding.bot_password.clone();
                    if let Err(err) = tmp.validate_bot_credentials() {
                        self.onboarding.bot_status = Some((false, err));
                        self.onboarding.bot_verified = false;
                        return Task::none();
                    }
                    self.onboarding.bot_verifying = true;
                    self.onboarding.bot_verified = false;
                    self.onboarding.bot_status = None;
                    self.motion.wake();
                    let base_dir = self.project_root.clone();
                    let user = self.onboarding.bot_user.clone();
                    let pass = self.onboarding.bot_password.clone();
                    Task::perform(
                        async move {
                            let api = FandomApiService::new(&base_dir);
                            let res = api.verify_bot_password("hsr", &user, &pass).await;
                            (res.success, res.message)
                        },
                        |(ok, msg)| Message::OnboardingBotVerified(ok, msg),
                    )
                }
                OnboardingMsg::OpenBotGuide => {
                    self.open_guides(Some("botpassword"), false);
                    self.sync_preview_task()
                }
            },
            Message::OnboardingWv2Downloaded(res) => {
                self.onboarding.wv2_downloading = false;
                match res {
                    Ok(path) => match launch_installer(&path) {
                        Ok(()) => {
                            self.onboarding.wv2_notice =
                                Some((true, so::WV2_LAUNCHED_NOTICE.into()));
                        }
                        Err(e) => {
                            let es = e.to_string();
                            self.onboarding.wv2_notice = Some((
                                false,
                                strings::fmt(so::WV2_DOWNLOAD_FAILED, &[("err", &es)]),
                            ));
                        }
                    },
                    Err(err) => {
                        self.onboarding.wv2_notice = Some((false, err));
                    }
                }
                Task::none()
            }
            Message::OnboardingBotVerified(ok, msg) => {
                self.onboarding.bot_verifying = false;
                self.onboarding.bot_verified = ok;
                self.onboarding.bot_status = Some((ok, msg));
                if ok {
                    self.motion.trigger_onb_celebrate();
                }
                Task::none()
            }

            // ---------- Home Dashboard ----------
            Message::Home(hmsg) => match hmsg {
                HomeMsg::OpenGameTranslate(gid) => {
                    if self.deleting_game.as_ref().is_some_and(|d| d.game_id == gid) {
                        return Task::none();
                    }
                    if let Some(tab) = self.active_tab_mut() {
                        tab.game = gid;
                    }
                    self.update(Message::SwitchScreen(Screen::Translate))
                }
                HomeMsg::StartDownloadGame(gid) => {
                    if self.download_cancels.contains_key(&gid)
                        || self.deleting_game.as_ref().is_some_and(|d| d.game_id == gid)
                    {
                        return Task::none();
                    }
                    self.confirm_action = Some(ConfirmAction::DownloadGame(gid.clone()));
                    self.download_size_checking = true;
                    self.download_size_result = None;
                    self.motion.wake();
                    let root = self.project_root.clone();
                    let gid_req = gid.clone();
                    let gid_cb = gid;
                    Task::batch([
                        self.sync_preview_task(),
                        Task::perform(
                            async move {
                                let dl = DownloadService::new(&root);
                                dl.fetch_game_download_size(&gid_req).await
                            },
                            move |res| Message::DownloadSizeChecked(gid_cb.clone(), res),
                        ),
                    ])
                }
                HomeMsg::CancelDownloadGame(gid) => {
                    if let Some(flag) = self.download_cancels.get(&gid) {
                        flag.store(true, Ordering::Relaxed);
                    }
                    if let Some(card) = self.games.iter_mut().find(|g| g.game_id == gid) {
                        card.dl_closing = true;
                        card.dl_spring.set_target_with(0.0, SpringConfig::MODAL_OUT);
                        card.progress_msg = sh::DOWNLOADING_CANCELLING.into();
                        self.motion.wake();
                    }
                    Task::none()
                }
                HomeMsg::HoverGame(idx, hovered) => {
                    if let Some(sp) = self.motion.game_hover.get_mut(idx) {
                        let target = if hovered { 1.0 } else { 0.0 };
                        if self.motion.reduced {
                            sp.snap(target);
                        } else {
                            sp.set_target(target);
                            self.motion.wake();
                        }
                    }
                    Task::none()
                }
                HomeMsg::AskDeleteGame(gid) => {
                    if self.deleting_game.is_some() {
                        return Task::none();
                    }
                    self.confirm_action = Some(ConfirmAction::DeleteGame(gid));
                    self.sync_preview_task()
                }
                HomeMsg::CheckGitUpdates => {
                    self.checking_updates = true;
                    let root = self.project_root.clone();
                    Task::perform(
                        async move {
                            let dl = DownloadService::new(&root);
                            let mut found = Vec::new();
                            for gid in ["genshin", "hsr", "zzz"] {
                                let v = dl.check_git_latest_version(gid).await;
                                if !v.is_empty() {
                                    let _ = dl.set_detected_update(gid, &v);
                                    found.push((gid.to_string(), v));
                                }
                            }
                            found
                        },
                        Message::GitUpdatesChecked,
                    )
                }
                HomeMsg::SelectChartGame(gid) => {
                    if self.selected_chart_game != gid {
                        self.selected_chart_game = gid;
                        self.motion.trigger_chart_reveal();
                    }
                    Task::none()
                }
                HomeMsg::RefreshStats => {
                    self.stats_loading = true;
                    self.refresh_local_disk_state();
                    spawn_stats_task(self.project_root.clone(), true)
                }
                HomeMsg::RefreshCalendar => {
                    self.calendar_loading = true;
                    spawn_calendar_task(
                        self.project_root.clone(),
                        self.calendar_filter.clone(),
                        true,
                    )
                }
                HomeMsg::CalendarPrevMonth => {
                    if self.calendar_month == 1 {
                        self.calendar_month = 12;
                        self.calendar_year -= 1;
                    } else {
                        self.calendar_month -= 1;
                    }
                    self.motion.trigger_calendar_month(-1);
                    Task::none()
                }
                HomeMsg::CalendarNextMonth => {
                    if self.calendar_month == 12 {
                        self.calendar_month = 1;
                        self.calendar_year += 1;
                    } else {
                        self.calendar_month += 1;
                    }
                    self.motion.trigger_calendar_month(1);
                    Task::none()
                }
                HomeMsg::CalendarToday => {
                    let today = Local::now().date_naive();
                    self.calendar_year = today.year();
                    self.calendar_month = today.month();
                    self.calendar_selected_date = today;
                    self.motion.trigger_calendar_day();
                    Task::none()
                }
                HomeMsg::CalendarFilterGame(f) => {
                    self.calendar_filter = f.clone();
                    self.calendar_loading = true;
                    spawn_calendar_task(self.project_root.clone(), f, false)
                }
                HomeMsg::CalendarSelectDate(d) => {
                    self.calendar_selected_date = d;
                    self.calendar_year = d.year();
                    self.calendar_month = d.month();
                    self.motion.trigger_calendar_day();
                    Task::none()
                }
                HomeMsg::RecentSearchChanged(s) => {
                    self.recent_search = s;
                    Task::none()
                }
                HomeMsg::OpenRecentFile(path) => {
                    let proj = ProjectService::new(&self.project_root);
                    let res = proj.load_file(&path);
                    if res.ok {
                        let resolved_str = res.path.to_string_lossy().to_string();
                        if let Some(existing) = self.tabs.iter().find(|t| {
                            t.file_path
                                .as_deref()
                                .is_some_and(|p| p.eq_ignore_ascii_case(&resolved_str))
                        }) {
                            self.active_tab_id = existing.id;
                        } else {
                            self.tab_counter += 1;
                            let id = self.tab_counter;
                            let name = res
                                .path
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| {
                                    let id_s = id.to_string();
                                    strings::fmt(sa::UNTITLED_FILE_PREFIX, &[("id", &id_s)])
                                });
                            let body = if !res.target.is_empty() {
                                res.target.clone()
                            } else {
                                res.source.clone()
                            };
                            let mut tab = EditorTab::new(
                                id,
                                if res.game.is_empty() { "hsr" } else { &res.game },
                            );
                            tab.title = name;
                            tab.title_en = res.title_en;
                            tab.title_vi = res.title_vi;
                            tab.file_path = Some(resolved_str);
                            tab.source_content = res.source;
                            tab.content = text_editor::Content::with_text(&body);
                            tab.assistant_state = res.assistant_state;
                            self.tabs.push(tab);
                            self.active_tab_id = id;
                        }
                        self.save_session();
                        self.update(Message::SwitchScreen(Screen::Translate))
                    } else {
                        self.push_notification(false, res.message);
                        Task::none()
                    }
                }
                HomeMsg::StartRenameFile(path, name) => {
                    self.renaming_path = Some(path);
                    self.rename_draft = name;
                    Task::none()
                }
                HomeMsg::RenameInputChanged(v) => {
                    self.rename_draft = v;
                    Task::none()
                }
                HomeMsg::ConfirmRenameFile => {
                    if let Some(old_path) = self.renaming_path.take() {
                        let proj = ProjectService::new(&self.project_root);
                        let hist = HistoryService::new(&self.project_root);
                        match proj.rename_file(std::path::Path::new(&old_path), &self.rename_draft) {
                            Ok(new_path) => {
                                let _ = hist.remove_entry(&old_path);
                                let new_name = new_path
                                    .file_name()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                let ext = new_path
                                    .extension()
                                    .map(|e| e.to_string_lossy().to_ascii_uppercase())
                                    .unwrap_or_default();
                                let _ = hist.add_entry(
                                    "saves",
                                    &new_path.to_string_lossy(),
                                    &new_name,
                                    &ext,
                                );
                                self.refresh_local_disk_state();
                                self.toast = Some((
                                    true,
                                    strings::fmt(stt::FILE_RENAMED, &[("name", &new_name)]),
                                ));
                            }
                            Err(e) => {
                                let es = e.to_string();
                                self.push_notification(
                                    false,
                                    strings::fmt(stt::FILE_RENAME_FAILED, &[("err", &es)]),
                                );
                            }
                        }
                    }
                    self.rename_draft.clear();
                    Task::none()
                }
                HomeMsg::CancelRenameFile => {
                    self.renaming_path = None;
                    self.rename_draft.clear();
                    Task::none()
                }
                HomeMsg::AskDeleteFile(path, name) => {
                    self.confirm_action = Some(ConfirmAction::DeleteFile { path, name });
                    self.sync_preview_task()
                }
            },

            Message::StatsLoaded(stats) => {
                self.stats = stats;
                self.stats_loading = false;
                self.motion.trigger_chart_reveal();
                Task::none()
            }
            Message::CalendarLoaded((events, failed)) => {
                self.calendar_events = events;
                self.calendar_loading = false;
                self.calendar_failed = failed;
                Task::none()
            }
            Message::GitUpdatesChecked(found) => {
                self.checking_updates = false;
                self.refresh_local_disk_state();
                if found.is_empty() {
                    self.push_notification(false, stt::GIT_CHECK_FAILED);
                } else {
                    let summary = found
                        .into_iter()
                        .map(|(g, v)| format!("{}: {v}", g.to_uppercase()))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    self.push_notification(
                        true,
                        strings::fmt(stt::GIT_VERSIONS_SUMMARY, &[("summary", &summary)]),
                    );
                }
                Task::none()
            }
            Message::StartupGitUpdatesChecked => {
                self.refresh_local_disk_state();
                let updates: Vec<String> = self
                    .games
                    .iter()
                    .filter(|g| g.has_update)
                    .filter_map(|g| {
                        g.detected_version
                            .as_ref()
                            .map(|v| format!("{}: {v}", g.short_name))
                    })
                    .collect();
                if !updates.is_empty() && self.screen != Screen::Onboarding {
                    let summary = updates.join(" · ");
                    self.push_notification(
                        true,
                        strings::fmt(stt::STARTUP_UPDATES_AVAILABLE, &[("summary", &summary)]),
                    );
                }
                Task::none()
            }
            Message::DownloadTick(gid, pct, msg) => {
                if let Some(card) = self.games.iter_mut().find(|g| g.game_id == gid) {
                    card.progress_pct = card.progress_pct.max(pct);
                    card.progress_spring.set_target(card.progress_pct as f32);
                    card.progress_msg = msg;
                    self.motion.wake();
                }
                Task::none()
            }
            Message::DownloadFinished(gid, res) => {
                self.download_cancels.remove(&gid);
                if let Some(card) = self.games.iter_mut().find(|g| g.game_id == gid) {
                    if card.downloading {
                        card.dl_closing = true;
                        card.dl_spring.set_target_with(0.0, SpringConfig::MODAL_OUT);
                        self.motion.wake();
                    }
                }
                match res {
                    Ok(count) => {
                        let cnt = count.to_string();
                        let gup = gid.to_uppercase();
                        self.push_notification(
                            true,
                            strings::fmt(stt::GAME_IMPORTED, &[("count", &cnt), ("game", &gup)]),
                        );
                    }
                    Err(e) => {
                        self.push_notification(false, e);
                    }
                }
                self.refresh_local_disk_state();
                Task::none()
            }

            // ---------- Translate Workspace ----------
            Message::Translate(tmsg) => self.handle_translate_msg(tmsg),

            Message::WikiEnFetched {
                tab_id,
                game,
                title_en,
                wikitext,
                title_vi,
                existing_vi,
                vi_check_failed,
            } => {
                self.fetching_en = false;
                match wikitext {
                    Some(wt) => {
                        if let Some((vi_title, base_timestamp)) = existing_vi {
                            self.confirm_action = Some(ConfirmAction::ExistingViArticle {
                                tab_id,
                                game,
                                title_en,
                                title_vi: vi_title,
                                base_timestamp,
                                en_wikitext: wt,
                            });
                            return self.sync_preview_task();
                        }
                        self.apply_en_wikitext_to_tab(
                            tab_id,
                            game,
                            title_en,
                            title_vi,
                            wt,
                            vi_check_failed,
                        )
                    }
                    None => {
                        // Auto-skip to next item if current title belongs to active queue
                        let should_advance = self.queue_index >= 0
                            && (self.queue_index as usize) + 1 < self.queue.len()
                            && self
                                .queue
                                .get(self.queue_index as usize)
                                .is_some_and(|q| q.eq_ignore_ascii_case(&title_en));
                        if should_advance {
                            self.queue_index += 1;
                            let next_title = self.queue[self.queue_index as usize].clone();
                            if let Some(tab) = self.active_tab_mut() {
                                tab.title_en = next_title.clone();
                            }
                            self.push_notification(
                                false,
                                strings::fmt(
                                    stt::EN_MISSING_SKIP,
                                    &[("title", &title_en), ("next", &next_title)],
                                ),
                            );
                            return self.fetch_en_for_active_tab(false);
                        }
                        self.push_notification(
                            false,
                            strings::fmt(
                                stt::EN_NOT_FOUND,
                                &[("title", &title_en), ("game", &game)],
                            ),
                        );
                        Task::none()
                    }
                }
            }
            Message::WikiViFetched {
                tab_id,
                game,
                title_en,
                title_vi,
                en_wikitext,
                vi_wikitext,
            } => {
                self.fetching_en = false;
                match vi_wikitext {
                    Some(vi_wt) => {
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                            let prev = tab.content.text();
                            if !prev.is_empty() {
                                tab.push_undo_snapshot(prev);
                            }
                            tab.game = game;
                            tab.title_en = title_en;
                            tab.title_vi = title_vi.clone();
                            if tab.file_path.is_none() {
                                tab.title = title_vi.clone();
                            }
                            tab.source_content = en_wikitext;
                            tab.set_text_and_refresh(&vi_wt);
                            tab.dirty = true;
                            tab.preview_html = None;
                        }
                        self.save_session();
                        self.toast = Some((
                            true,
                            strings::fmt(stt::VI_FETCHED, &[("title", &title_vi)]),
                        ));
                        if self.preview_mode != PreviewMode::EditorOnly {
                            return self.refresh_preview_task();
                        }
                        Task::none()
                    }
                    None => {
                        self.toast = Some((
                            false,
                            strings::fmt(stt::VI_FETCH_FAILED, &[("title", &title_vi)]),
                        ));
                        Task::none()
                    }
                }
            }

            Message::RecentChangesLoaded(changes) => {
                self.recent_changes_loading = false;
                if !changes.is_empty() {
                    self.recent_changes = changes;
                }
                Task::none()
            }

            Message::PreviewParsed {
                tab_id,
                game,
                wikitext,
                result,
            } => {
                self.preview_loading = false;
                match result {
                    Ok(body_html) => {
                        let key = preview_cache_key(&game, &wikitext);
                        self.preview_cache.insert(key, body_html.clone());
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                            tab.preview_html = Some(body_html);
                            tab.last_parsed_wikitext = wikitext;
                            tab.last_parsed_game = game;
                        }
                        self.preview_error = None;
                        self.sync_preview_task()
                    }
                    Err(e) => {
                        self.preview_error = Some(e.clone());
                        self.push_notification(false, e);
                        self.sync_preview_task()
                    }
                }
            }

            Message::WebViewSynced(res) => {
                if let WebViewSyncResult::Unavailable(msg) = res {
                    self.webview_unavailable = Some(msg);
                }
                Task::none()
            }

            Message::PublishPageChecked(chk) => {
                self.publish_checking = false;
                self.publish_page_check = Some(chk);
                Task::none()
            }
            Message::QuickViChecked(title_vi, chk) => {
                if chk.check_failed {
                    self.push_notification(false, st::PUBLISH_CHECK_FAILED);
                } else if chk.exists {
                    let ts = chk
                        .base_timestamp
                        .as_deref()
                        .unwrap_or(st::PUBLISH_PAGE_UNKNOWN_TS);
                    self.show_toast(
                        true,
                        strings::fmt(stt::QUICK_VI_EXISTS, &[("title", &title_vi), ("ts", ts)]),
                    );
                } else {
                    self.show_toast(
                        true,
                        strings::fmt(stt::QUICK_VI_NEW, &[("title", &title_vi)]),
                    );
                }
                Task::none()
            }

            Message::PublishFinished(res) => {
                self.publishing = false;
                self.publish_feedback = Some((res.success, res.message.clone()));
                if res.success {
                    self.push_notification(true, res.message);
                    return self.fetch_recent_changes_task();
                }
                Task::none()
            }
            Message::ClipboardReadForPaste(Some(txt)) => {
                if let Some(tab) = self.active_tab_mut() {
                    let prev = tab.content.text();
                    tab.push_undo_snapshot(prev);
                    tab.content
                        .perform(text_editor::Action::Edit(text_editor::Edit::Paste(
                            Arc::new(txt),
                        )));
                    tab.dirty = true;
                }
                Task::none()
            }
            Message::ClipboardReadForPaste(None) => Task::none(),

            Message::AutoSaveTick => {
                if self.session_dirty {
                    self.flush_session_now();
                }
                Task::none()
            }

            Message::RecentChangesTick => self.fetch_recent_changes_task(),

            Message::DiscordTick => {
                self.discord.tick_reconnect();
                let is_idle = get_system_idle_seconds() >= 300;
                if is_idle != self.discord_last_idle {
                    self.refresh_discord_presence();
                }
                Task::none()
            }

            Message::SetAssistantViewMode(mode) => {
                self.assistant_mode = mode;
                let mut task = Task::none();
                if mode != AssistantViewMode::Off {
                    task = self.spawn_rescan_active_tab_assistant();
                } else {
                    self.dragging_pill = None;
                    self.assistant_scanning = false;
                }
                self.refresh_discord_presence();
                Task::batch([task, self.sync_preview_task()])
            }

            Message::Assistant(amsg) => self.handle_assistant_msg(amsg),
            Message::AssistantScanFinished { seq, tab_id, scan } => {
                if seq == self.assistant_scan_seq {
                    self.assistant_scanning = false;
                    if self.active_tab_id == tab_id {
                        self.assistant_scan = scan;
                    }
                }
                Task::none()
            }
            Message::AssistantAutoLookupFinished { tab_id, matches } => {
                self.assistant_lookup_loading = false;
                if self.active_tab_id == tab_id {
                    let mut filled = 0usize;
                    for w in &mut self.assistant_scan.wikilinks {
                        if w.draft_vi.trim().is_empty() {
                            if let Some(vi) = matches.get(&w.target) {
                                w.draft_vi = vi.clone();
                                w.matched_db = true;
                                filled += 1;
                            }
                        }
                    }
                    for ib in &mut self.assistant_scan.infobox {
                        if ib.draft_vi.trim().is_empty() {
                            if let Some(vi) = matches.get(&ib.source_val) {
                                ib.draft_vi = vi.clone();
                                ib.matched_db = true;
                                filled += 1;
                            }
                        }
                    }
                    for t in &mut self.assistant_scan.templates {
                        if t.draft_vi.trim().is_empty() {
                            if let Some(vi) = matches.get(&t.source_val) {
                                t.draft_vi = vi.clone();
                                t.matched_db = true;
                                filled += 1;
                            }
                        }
                    }
                    for ar in &mut self.assistant_scan.auto_rules {
                        if ar.draft_vi.trim().is_empty() {
                            if let Some(vi) = matches.get(&ar.source_text) {
                                ar.draft_vi = vi.clone();
                                ar.matched_db = true;
                                filled += 1;
                            }
                        }
                    }
                    if filled > 0 {
                        self.sync_scan_to_tab_state();
                        self.save_session();
                    }
                    self.show_toast(
                        filled > 0,
                        if filled > 0 {
                            let count_s = filled.to_string();
                            strings::fmt(
                                stt::ASSISTANT_AUTO_LOOKUP_FILLED,
                                &[("count", &count_s)],
                            )
                        } else {
                            stt::ASSISTANT_AUTO_LOOKUP_NONE.to_string()
                        },
                    );
                }
                Task::none()
            }

            Message::Lookup(lmsg) => self.handle_lookup_msg(lmsg),

            Message::ToggleShortcutsModal => {
                self.shortcuts_modal_open = !self.shortcuts_modal_open;
                if self.shortcuts_modal_open {
                    self.palette_open = false;
                }
                self.sync_preview_task()
            }

            Message::ConfirmDialogAccept => {
                if self.deleting_game.is_some() {
                    return Task::none();
                }
                if let Some(ConfirmAction::DeleteGame(gid)) = self.confirm_action.clone() {
                    self.deleting_game = Some(DeleteGameState {
                        game_id: gid.clone(),
                        pct: 3,
                        msg: scf::DELETE_GAME_PROGRESS_DB.into(),
                        progress_spring: Spring::new(3.0, SpringConfig::PROGRESS),
                    });
                    self.motion.wake();
                    let root = self.project_root.clone();
                    let gid_tick = gid.clone();
                    let gid_done = gid.clone();
                    return Task::sip(
                        delete_game_sipper(root, gid),
                        move |DownloadProgress::Tick { pct, msg }| {
                            Message::DeleteGameTick(gid_tick.clone(), pct, msg)
                        },
                        move |res| Message::DeleteGameFinished(gid_done.clone(), res),
                    );
                }
                if let Some(act) = self.confirm_action.take() {
                    self.download_size_checking = false;
                    self.download_size_result = None;
                    match act {
                        ConfirmAction::DownloadGame(gid) => {
                            let dl_task = self.begin_download_game(gid);
                            return Task::batch([dl_task, self.sync_preview_task()]);
                        }
                        ConfirmAction::DeleteGame(_) => unreachable!(),
                        ConfirmAction::DeleteFile { path, name } => {
                            let proj = ProjectService::new(&self.project_root);
                            let hist = HistoryService::new(&self.project_root);
                            let _ = proj.delete_file(std::path::Path::new(&path));
                            let _ = hist.remove_entry(&path);
                            self.refresh_local_disk_state();
                            self.push_notification(
                                true,
                                strings::fmt(stt::FILE_DELETED, &[("name", &name)]),
                            );
                        }
                        ConfirmAction::CloseDirtyTab { id, .. } => {
                            return self.force_close_tab(id);
                        }
                        ConfirmAction::CloseAppUnsaved { .. } => {
                            return self.perform_exit();
                        }
                        ConfirmAction::ExistingViArticle {
                            tab_id,
                            game,
                            title_en,
                            title_vi,
                            en_wikitext,
                            ..
                        } => {
                            self.fetching_en = true;
                            let base_dir = self.project_root.clone();
                            let g_req = game.clone();
                            let vi_req = title_vi.clone();
                            return Task::perform(
                                async move {
                                    let api = FandomApiService::new(&base_dir);
                                    api.fetch_wiki_vi_content(&g_req, &vi_req).await
                                },
                                move |vi_wikitext| Message::WikiViFetched {
                                    tab_id,
                                    game,
                                    title_en,
                                    title_vi,
                                    en_wikitext,
                                    vi_wikitext,
                                },
                            );
                        }
                    }
                }
                self.sync_preview_task()
            }
            Message::ConfirmDialogSaveAllAndExit => {
                self.confirm_action = None;
                self.save_all_dirty_tabs();
                self.perform_exit()
            }
            Message::ConfirmDialogCancel => {
                if self.deleting_game.is_some() {
                    return Task::none();
                }
                let cancelled = self.confirm_action.take();
                self.download_size_checking = false;
                self.download_size_result = None;
                if let Some(ConfirmAction::ExistingViArticle {
                    tab_id,
                    game,
                    title_en,
                    title_vi,
                    en_wikitext,
                    ..
                }) = cancelled
                {
                    return self.apply_en_wikitext_to_tab(
                        tab_id,
                        game,
                        title_en,
                        Some(title_vi),
                        en_wikitext,
                        false,
                    );
                }
                self.sync_preview_task()
            }
            Message::DownloadSizeChecked(gid, res) => {
                if matches!(self.confirm_action, Some(ConfirmAction::DownloadGame(ref cur)) if cur == &gid) {
                    self.download_size_checking = false;
                    self.download_size_result = Some((gid, res));
                }
                Task::none()
            }
            Message::DeleteGameTick(gid, pct, msg) => {
                if let Some(ref mut del) = self.deleting_game {
                    if del.game_id == gid {
                        del.pct = del.pct.max(pct).clamp(0, 100);
                        del.progress_spring.set_target(del.pct as f32);
                        del.msg = msg;
                        self.motion.wake();
                    }
                }
                Task::none()
            }
            Message::DeleteGameFinished(gid, res) => {
                self.deleting_game = None;
                self.confirm_action = None;
                self.refresh_local_disk_state();
                let gup = gid.to_uppercase();
                match res {
                    Ok(()) => {
                        self.push_notification(
                            true,
                            strings::fmt(stt::GAME_DELETED, &[("game", &gup)]),
                        );
                    }
                    Err(err) => {
                        self.push_notification(
                            false,
                            strings::fmt(scf::DELETE_GAME_FAILED, &[("game", &gup), ("err", &err)]),
                        );
                    }
                }
                self.sync_preview_task()
            }

            Message::ToggleNotifications => {
                if self.notif_panel_open {
                    self.notif_panel_open = false;
                } else {
                    self.notif_panel_open = true;
                    self.dismiss_toast();
                    for n in &mut self.notifications {
                        n.read = true;
                    }
                }
                self.sync_preview_task()
            }
            Message::CloseNotifications => {
                self.notif_panel_open = false;
                for n in &mut self.notifications {
                    n.read = true;
                }
                self.sync_preview_task()
            }
            Message::ClearNotifications => {
                if !self.notifications.is_empty() {
                    self.motion.notif_clearing = true;
                    self.motion.notif_clear.snap(1.0);
                    self.motion
                        .notif_clear
                        .set_target_with(0.0, SpringConfig::MODAL_OUT);
                    self.motion.wake();
                }
                Task::none()
            }
            Message::DismissToast => {
                self.dismiss_toast();
                Task::none()
            }
            Message::ToastAutoHideTick => {
                if let Some(deadline) = self.toast_hide_at {
                    if Instant::now() >= deadline {
                        self.dismiss_toast();
                    }
                }
                Task::none()
            }
            Message::AnimFrame(now) => {
                let dt = now
                    .saturating_duration_since(self.motion.last_frame)
                    .as_secs_f32()
                    .clamp(0.0005, 0.05);
                let outcome = self.motion.tick(now, self.any_loading());

                if let Some(ref mut del) = self.deleting_game {
                    del.progress_spring.step(dt);
                }

                // Advance Home game download springs on the same vsync clock
                for card in &mut self.games {
                    if !card.downloading {
                        continue;
                    }
                    card.dl_spring.step(dt);
                    card.progress_spring.step(dt);
                    if card.dl_closing && !card.dl_spring.is_active() && card.dl_spring.value <= 0.01 {
                        card.downloading = false;
                        card.dl_closing = false;
                        card.progress_pct = 0;
                        card.progress_spring.snap(0.0);
                        card.dl_spring.snap(0.0);
                        card.progress_msg.clear();
                    }
                }

                if outcome.notif_clear_finished {
                    self.notifications.clear();
                }
                if self.confirm_action.is_none() && !self.motion.confirm.is_mounted() {
                    self.last_confirm_action = None;
                }
                if self.guides.lightbox.is_none() && !self.motion.guide_lightbox.is_mounted() {
                    self.guides.last_lightbox = None;
                }
                if self.active_toast.is_none() && !self.motion.toast.is_mounted() {
                    self.last_toast = None;
                }
                if outcome.panels_just_settled
                    || outcome.modal_just_closed
                    || outcome.theme_crossed_midpoint
                {
                    return self.sync_preview_task();
                }
                Task::none()
            }
            Message::SidebarResizeMove(x) => {
                if self.resizing_sidebar {
                    self.sidebar_width = x.clamp(240.0, 460.0);
                }
                Task::none()
            }
            Message::SidebarResizeEnd => {
                if self.resizing_sidebar {
                    self.resizing_sidebar = false;
                    self.settings.sidebar_width = self.sidebar_width;
                    self.settings_draft.sidebar_width = self.sidebar_width;
                    let _ = self.settings.save_to_dir(&self.app_dir);
                    return self.sync_preview_task();
                }
                Task::none()
            }
            Message::TabDragMove(x) => {
                if let Some((tab_id, ref mut span_opt)) = self.dragging_tab {
                    match *span_opt {
                        None => *span_opt = Some((x, x)),
                        Some((ref mut anchor, ref mut cur)) => {
                            *cur = x;
                            let dx = x - *anchor;
                            if dx.abs() >= 65.0 {
                                if let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) {
                                    if dx < 0.0 && pos > 0 {
                                        self.tabs.swap(pos, pos - 1);
                                        *anchor = x;
                                    } else if dx > 0.0 && pos + 1 < self.tabs.len() {
                                        self.tabs.swap(pos, pos + 1);
                                        *anchor = x;
                                    }
                                }
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::TabDragEnd => {
                if self.dragging_tab.take().is_some() {
                    self.save_session();
                }
                Task::none()
            }

            Message::KeyPressed(key, mods) => self.handle_key_shortcut(key, mods),
        }
    }

    fn handle_translate_msg(&mut self, msg: TranslateMsg) -> Task<Message> {
        if !matches!(
            msg,
            TranslateMsg::EditorCursorMoved(_) | TranslateMsg::OpenContextMenu
        ) {
            self.editor_context_menu = None;
        }
        match msg {
            TranslateMsg::HoverTab(id) => {
                self.hovered_tab_id = id;
                Task::none()
            }
            TranslateMsg::TabDragStart(id) => {
                self.dragging_tab = Some((id, None));
                self.update(Message::Translate(TranslateMsg::SelectTab(id)))
            }
            TranslateMsg::Assistant(amsg) => self.handle_assistant_msg(amsg),
            TranslateMsg::Lookup(lmsg) => self.update(Message::Lookup(lmsg)),
            TranslateMsg::FocusEditor => operation::focus(editor_input_id()),
            TranslateMsg::EditorScrolled(vp) => {
                self.editor_scroll_offset = vp.absolute_offset().y;
                self.editor_viewport_height = vp.bounds().height;
                Task::none()
            }
            TranslateMsg::EditorCursorMoved(pt) => {
                self.editor_cursor_pos = pt;
                Task::none()
            }
            TranslateMsg::OpenContextMenu => {
                if self.assistant_mode == AssistantViewMode::Off && !self.has_overlay_open() {
                    self.editor_context_menu = Some(last_window_cursor_pos());
                }
                Task::none()
            }
            TranslateMsg::CloseContextMenu => {
                self.editor_context_menu = None;
                Task::none()
            }
            TranslateMsg::AiSelectionAction(mode) => {
                self.editor_context_menu = None;
                let Some((game, sel)) = self.active_tab().and_then(|t| {
                    t.content
                        .selection()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .map(|s| (t.game.clone(), s))
                }) else {
                    self.show_toast(false, st::AI_MODAL_NEED_SELECTION);
                    return Task::none();
                };
                let cfg = Self::build_ai_request_config(&self.settings);
                if let Err(err) = cfg.validate() {
                    self.show_toast(false, err);
                    return Task::none();
                }
                let hints = self.collect_ai_glossary_hints(&sel, &game);
                if !self.settings.ai_direct_overwrite {
                    self.ai_selection_modal = Some(AiSelectionModal {
                        mode,
                        source: sel.clone(),
                        result: None,
                        loading: true,
                    });
                }
                let src_for_msg = sel.clone();
                Task::perform(
                    async move { transform_selection(&cfg, mode, &sel, &hints).await },
                    move |res| Message::AiSelectionFinished {
                        mode,
                        source: src_for_msg,
                        res,
                    },
                )
            }
            TranslateMsg::LookupSelectedInDb => {
                self.editor_context_menu = None;
                let sel = self
                    .active_tab()
                    .and_then(|t| t.content.selection())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                self.lookup_drawer_open = true;
                self.lookup_tab = LookupTab::Database;
                if let Some(term) = sel {
                    self.db_query = term;
                    self.db_page = 1;
                    return Task::batch([
                        self.sync_preview_task(),
                        self.update(Message::Lookup(LookupMsg::DbSearchSubmit)),
                    ]);
                }
                self.sync_preview_task()
            }
            TranslateMsg::SelectTab(id) => {
                if self.active_tab_id != id {
                    self.active_tab_id = id;
                    self.motion.trigger_editor_tab_fade();
                }
                self.dragging_pill = None;
                let mut rescan_task = Task::none();
                if self.assistant_mode != AssistantViewMode::Off {
                    rescan_task = self.spawn_rescan_active_tab_assistant();
                }
                self.refresh_discord_presence();
                self.save_session();
                if self.assistant_mode == AssistantViewMode::Off
                    && self.preview_mode != PreviewMode::EditorOnly
                {
                    let needs_parse = self
                        .active_tab()
                        .is_some_and(|t| t.preview_html.is_none());
                    if needs_parse {
                        return Task::batch([rescan_task, self.refresh_preview_task()]);
                    }
                    return Task::batch([rescan_task, self.sync_preview_task()]);
                }
                rescan_task
            }
            TranslateMsg::NewTab => {
                self.tab_counter += 1;
                let id = self.tab_counter;
                let game = self
                    .active_tab()
                    .map(|t| t.game.clone())
                    .unwrap_or_else(|| "hsr".to_string());
                self.tabs.push(EditorTab::new(id, &game));
                self.active_tab_id = id;
                self.motion.trigger_tab_open(id);
                self.motion.trigger_editor_tab_fade();
                self.save_session();
                self.sync_preview_task()
            }
            TranslateMsg::CloseTab(id) => {
                let is_dirty = self.tabs.iter().find(|t| t.id == id).is_some_and(|t| {
                    t.dirty && !t.content.text().trim().is_empty()
                });
                if is_dirty {
                    let title = self
                        .tabs
                        .iter()
                        .find(|t| t.id == id)
                        .map(|t| t.title.clone())
                        .unwrap_or_default();
                    self.confirm_action = Some(ConfirmAction::CloseDirtyTab { id, title });
                    self.sync_preview_task()
                } else {
                    self.force_close_tab(id)
                }
            }

            TranslateMsg::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
                self.sync_preview_task()
            }
            TranslateMsg::SidebarResizeStart => {
                self.resizing_sidebar = true;
                self.sync_preview_task()
            }
            TranslateMsg::SidebarDividerHover(hovered) => {
                self.sidebar_divider_hovered = hovered;
                Task::none()
            }
            TranslateMsg::SelectGame(gid) => {
                let installed = self.games.iter().any(|g| g.game_id == gid && g.installed);
                if let Some(tab) = self.active_tab_mut() {
                    tab.game = gid;
                }
                if !installed {
                    self.show_toast(false, stt::GAME_NOT_DOWNLOADED);
                }
                self.fetch_recent_changes_task()
            }
            TranslateMsg::TitleEnChanged(v) => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.title_en = v;
                }
                Task::none()
            }
            TranslateMsg::TitleViChanged(v) => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.title_vi = v;
                }
                Task::none()
            }
            TranslateMsg::FetchWikiEn => self.fetch_en_for_active_tab(true),
            TranslateMsg::CheckWikiVi => {
                let Some(tab) = self.active_tab() else {
                    return Task::none();
                };
                let title_vi = tab.title_vi.trim().to_string();
                if title_vi.is_empty() {
                    return Task::none();
                }
                let game = tab.game.clone();
                let base_dir = self.project_root.clone();
                let title_echo = title_vi.clone();
                Task::perform(
                    async move {
                        let api = FandomApiService::new(&base_dir);
                        let chk = api.check_wiki_vi_page_exists(&game, &title_vi).await;
                        (title_echo, chk)
                    },
                    |(t, c)| Message::QuickViChecked(t, c),
                )
            }
            TranslateMsg::RefreshRecentChanges => self.fetch_recent_changes_task(),
            TranslateMsg::ClickRecentChange(title) => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.title_vi = title.clone();
                }
                self.toast = Some((true, strings::fmt(stt::VI_TITLE_FILLED, &[("title", &title)])));
                Task::none()
            }
            TranslateMsg::OpenRecentChangeUrl(title) => {
                let game = self
                    .active_tab()
                    .map(|t| t.game.as_str())
                    .unwrap_or("hsr");
                let sub = ether_core::fandom_api::get_subdomain(game);
                let slug = title.trim().replace(' ', "_");
                let url = format!("https://{sub}.fandom.com/vi/wiki/{slug}");
                open_external_url(&url);
                Task::none()
            }

            // Queue
            TranslateMsg::OpenQueueModal => {
                self.queue_modal_open = true;
                self.sync_preview_task()
            }
            TranslateMsg::CloseQueueModal => {
                self.queue_modal_open = false;
                self.sync_preview_task()
            }
            TranslateMsg::QueueInputAction(act) => {
                self.queue_input.perform(act);
                Task::none()
            }
            TranslateMsg::AppendQueueFromInput => {
                let raw = self.queue_input.text();
                let parsed = parse_queue_input_titles(&raw);
                let mut added = 0usize;
                for title in parsed {
                    if !self.queue.iter().any(|q| q.eq_ignore_ascii_case(&title)) {
                        self.queue.push(title);
                        added += 1;
                    }
                }
                self.queue_input = text_editor::Content::new();
                if self.queue_index < 0 && !self.queue.is_empty() {
                    self.queue_index = 0;
                }
                self.save_session();
                let added_s = added.to_string();
                self.toast = Some((true, strings::fmt(stt::QUEUE_ADDED, &[("count", &added_s)])));
                Task::none()
            }
            TranslateMsg::ClearQueue => {
                self.queue.clear();
                self.queue_index = -1;
                self.save_session();
                Task::none()
            }
            TranslateMsg::QueuePrev => {
                if self.queue.is_empty() {
                    return Task::none();
                }
                let next = if self.queue_index <= 0 {
                    (self.queue.len() - 1) as i32
                } else {
                    self.queue_index - 1
                };
                self.queue_index = next;
                let title = self.queue[next as usize].clone();
                if let Some(tab) = self.active_tab_mut() {
                    tab.title_en = title;
                }
                self.fetch_en_for_active_tab(false)
            }
            TranslateMsg::QueueNext => {
                if self.queue.is_empty() {
                    return Task::none();
                }
                let next = if self.queue_index < 0 || (self.queue_index as usize) + 1 >= self.queue.len()
                {
                    0
                } else {
                    self.queue_index + 1
                };
                self.queue_index = next;
                let title = self.queue[next as usize].clone();
                if let Some(tab) = self.active_tab_mut() {
                    tab.title_en = title;
                }
                self.fetch_en_for_active_tab(false)
            }
            TranslateMsg::QueueJumpTo(idx) => {
                if let Some(title) = self.queue.get(idx).cloned() {
                    self.queue_index = idx as i32;
                    self.queue_modal_open = false;
                    if let Some(tab) = self.active_tab_mut() {
                        tab.title_en = title;
                    }
                    return Task::batch([self.fetch_en_for_active_tab(false), self.sync_preview_task()]);
                }
                Task::none()
            }
            TranslateMsg::QueueRemove(idx) => {
                if idx < self.queue.len() {
                    self.queue.remove(idx);
                    if self.queue.is_empty() {
                        self.queue_index = -1;
                    } else if self.queue_index as usize >= self.queue.len() {
                        self.queue_index = (self.queue.len() - 1) as i32;
                    }
                    self.save_session();
                }
                Task::none()
            }

            // Editor & Formatting
            TranslateMsg::EditorAction(action) => {
                let is_paste = matches!(
                    action,
                    text_editor::Action::Edit(text_editor::Edit::Paste(_))
                );
                let is_edit = action.is_edit();
                let mut should_precount = false;
                let mut cursor_line_after: Option<usize> = None;
                let max_undo = if self.settings.effective_low_spec_mode() {
                    30
                } else {
                    60
                };
                let find_q_opt = self.find_open.then(|| self.find_query.clone());
                let find_cs = self.find_case_sensitive;
                if let Some(tab) = self.active_tab_mut() {
                    let prev_line = tab.content.cursor().position.line;
                    if is_edit {
                        tab.maybe_push_undo_snapshot(is_paste, max_undo);
                        tab.dirty = true;
                    }
                    tab.content.perform(action);
                    if is_edit {
                        tab.refresh_text_caches(find_q_opt.as_deref(), find_cs);
                    }
                    let next_line = tab.content.cursor().position.line;
                    if next_line != prev_line || is_edit {
                        cursor_line_after = Some(next_line);
                    }
                    if is_paste && tab.cached_byte_len > 2_000 {
                        should_precount = true;
                    }
                }
                if is_edit {
                    self.session_dirty = true;
                }
                let mut tasks: Vec<Task<Message>> = Vec::new();
                if let Some(line) = cursor_line_after {
                    let line_px =
                        (self.editor_font_size * self.settings.line_height_scale()).max(16.0);
                    let cursor_top = 14.0 + (line as f32) * line_px;
                    let cursor_bottom = cursor_top + line_px + 14.0;
                    let view_h = if self.editor_viewport_height > 1.0 {
                        self.editor_viewport_height
                    } else {
                        (self.last_physical_size.height / self.ui_scale.max(0.5) - 240.0).max(200.0)
                    };
                    let target_y = if cursor_bottom > self.editor_scroll_offset + view_h {
                        Some((cursor_bottom - view_h).max(0.0))
                    } else if cursor_top < self.editor_scroll_offset {
                        Some((cursor_top - 14.0).max(0.0))
                    } else {
                        None
                    };
                    if let Some(y) = target_y {
                        self.editor_scroll_offset = y;
                        tasks.push(operation::scroll_to(
                            editor_scroll_id(),
                            iced::widget::scrollable::AbsoluteOffset {
                                x: None,
                                y: Some(y),
                            },
                        ));
                    }
                }
                if should_precount {
                    tasks.push(self.spawn_rescan_active_tab_assistant());
                }
                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            }
            TranslateMsg::SaveActiveTab => {
                let Some(tab) = self.active_tab() else {
                    return Task::none();
                };
                let target_name = Self::tab_default_save_name(tab);
                self.save_active_tab_to_path(target_name);
                Task::none()
            }
            TranslateMsg::PasteClipboard => iced::clipboard::read().map(Message::ClipboardReadForPaste),
            TranslateMsg::CopySelection => {
                if let Some(tab) = self.active_tab() {
                    let sel = tab
                        .content
                        .selection()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| tab.content.text());
                    return iced::clipboard::write(sel);
                }
                Task::none()
            }
            TranslateMsg::CutSelection => {
                if let Some(tab) = self.active_tab_mut() {
                    let sel = tab.content.selection().unwrap_or_default();
                    if !sel.is_empty() {
                        let prev = tab.content.text();
                        tab.push_undo_snapshot(prev);
                        tab.content
                            .perform(text_editor::Action::Edit(text_editor::Edit::Delete));
                        tab.dirty = true;
                        return iced::clipboard::write(sel);
                    }
                }
                Task::none()
            }
            TranslateMsg::SelectAllEditor => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.content.perform(text_editor::Action::SelectAll);
                }
                Task::none()
            }
            TranslateMsg::DeleteSelection => {
                if let Some(tab) = self.active_tab_mut() {
                    let prev = tab.content.text();
                    tab.push_undo_snapshot(prev);
                    if tab.content.selection().is_some_and(|s| !s.is_empty()) {
                        tab.content
                            .perform(text_editor::Action::Edit(text_editor::Edit::Delete));
                    } else {
                        tab.content = text_editor::Content::new();
                    }
                    tab.dirty = true;
                }
                Task::none()
            }
            TranslateMsg::OpenLookupGlossary => {
                self.lookup_drawer_open = true;
                self.lookup_tab = LookupTab::Glossary;
                self.sync_preview_task()
            }
            TranslateMsg::Undo => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.undo();
                }
                Task::none()
            }
            TranslateMsg::Redo => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.redo();
                }
                Task::none()
            }
            TranslateMsg::WrapSelection(kind) => {
                if let Some(tab) = self.active_tab_mut() {
                    let prev = tab.content.text();
                    tab.push_undo_snapshot(prev);
                    let sel = tab.content.selection().unwrap_or_default();
                    let trimmed = sel.trim();
                    let wrapped = match kind {
                        WrapKind::Wikilink => format!("[[{trimmed}]]"),
                        WrapKind::PipeLink => {
                            if trimmed.is_empty() {
                                "[[|]]".to_string()
                            } else {
                                format!("[[{trimmed}|{trimmed}]]")
                            }
                        }
                        WrapKind::Bold => format!("'''{trimmed}'''"),
                        WrapKind::Italic => format!("''{trimmed}''"),
                    };
                    tab.content
                        .perform(text_editor::Action::Edit(text_editor::Edit::Paste(
                            Arc::new(wrapped),
                        )));
                    tab.dirty = true;
                }
                Task::none()
            }
            TranslateMsg::ToggleSyntaxMode => {
                self.syntax_mode = match self.syntax_mode {
                    SyntaxMode::WikiText => SyntaxMode::WikiLink,
                    SyntaxMode::WikiLink => SyntaxMode::WikiText,
                };
                Task::none()
            }
            TranslateMsg::ToggleWordWrap => {
                self.word_wrap = !self.word_wrap;
                Task::none()
            }
            TranslateMsg::ZoomIn => {
                self.editor_font_size = (self.editor_font_size + 1.0).min(28.0);
                Task::none()
            }
            TranslateMsg::ZoomOut => {
                self.editor_font_size = (self.editor_font_size - 1.0).max(10.0);
                Task::none()
            }
            TranslateMsg::ZoomReset => {
                self.editor_font_size = self.settings.font_size_px();
                Task::none()
            }

            // Find & Replace
            TranslateMsg::ToggleFindBar => {
                self.find_open = !self.find_open;
                if self.find_open {
                    Task::batch([operation::focus(find_input_id()), self.sync_preview_task()])
                } else {
                    self.sync_preview_task()
                }
            }
            TranslateMsg::FindQueryChanged(q) => {
                self.find_query = q;
                let fq = self.find_query.clone();
                let fcs = self.find_case_sensitive;
                if let Some(tab) = self.active_tab_mut() {
                    tab.refresh_find_cache(&fq, fcs);
                }
                Task::none()
            }
            TranslateMsg::ReplaceQueryChanged(r) => {
                self.replace_query = r;
                Task::none()
            }
            TranslateMsg::ToggleFindCaseSensitive => {
                self.find_case_sensitive = !self.find_case_sensitive;
                let fq = self.find_query.clone();
                let fcs = self.find_case_sensitive;
                if let Some(tab) = self.active_tab_mut() {
                    tab.refresh_find_cache(&fq, fcs);
                }
                Task::none()
            }
            TranslateMsg::ReplaceNext => {
                let q = self.find_query.clone();
                let rep = self.replace_query.clone();
                let cs = self.find_case_sensitive;
                if let Some(tab) = self.active_tab_mut() {
                    let cur = tab.content.text();
                    if let Some(updated) = replace_first_occurrence(&cur, &q, &rep, cs) {
                        tab.push_undo_snapshot(cur);
                        tab.content = text_editor::Content::with_text(&updated);
                        tab.dirty = true;
                    }
                }
                Task::none()
            }
            TranslateMsg::ReplaceAll => {
                let q = self.find_query.clone();
                let rep = self.replace_query.clone();
                let cs = self.find_case_sensitive;
                let mut replaced_count = 0usize;
                if let Some(tab) = self.active_tab_mut() {
                    let cur = tab.content.text();
                    let (updated, n) = replace_all_occurrences(&cur, &q, &rep, cs);
                    if n > 0 {
                        tab.push_undo_snapshot(cur);
                        tab.content = text_editor::Content::with_text(&updated);
                        tab.dirty = true;
                        replaced_count = n;
                    }
                }
                if replaced_count > 0 {
                    let rc_s = replaced_count.to_string();
                    self.toast = Some((true, strings::fmt(stt::REPLACED_COUNT, &[("count", &rc_s)])));
                }
                Task::none()
            }

            // Preview & Workspace Modes
            TranslateMsg::SetPreviewMode(mode) => {
                self.assistant_mode = AssistantViewMode::Off;
                self.dragging_pill = None;
                self.preview_mode = mode;
                self.refresh_discord_presence();
                if mode == PreviewMode::EditorOnly {
                    return self.sync_preview_task();
                }
                let needs_parse = self.active_tab().is_some_and(|t| {
                    t.preview_html.is_none() || t.last_parsed_wikitext != t.content.text()
                });
                if needs_parse {
                    Task::batch([self.sync_preview_task(), self.refresh_preview_task()])
                } else {
                    self.sync_preview_task()
                }
            }
            TranslateMsg::ToggleAssistantMode => {
                let next = if self.assistant_mode == AssistantViewMode::Off {
                    AssistantViewMode::Full
                } else {
                    AssistantViewMode::Off
                };
                self.update(Message::SetAssistantViewMode(next))
            }
            TranslateMsg::ToggleLookupDrawer => {
                self.lookup_drawer_open = !self.lookup_drawer_open;
                if self.lookup_drawer_open {
                    self.refresh_glossary_list();
                    if self.assistant_scan.prose.is_empty() {
                        self.rescan_active_tab_assistant();
                    }
                }
                self.sync_preview_task()
            }
            TranslateMsg::RefreshPreview => self.refresh_preview_task(),
            TranslateMsg::OpenPreviewInBrowser => {
                if let Some(tab) = self.active_tab() {
                    let body = tab
                        .preview_html
                        .as_deref()
                        .unwrap_or(st::PREVIEW_BROWSER_EMPTY_HTML);
                    let title = if !tab.title_vi.trim().is_empty() {
                        tab.title_vi.as_str()
                    } else {
                        tab.title.as_str()
                    };
                    let full = build_fandom_preview_html(body, title, &tab.game, self.app_theme);
                    match open_html_in_browser_fallback(&full) {
                        Ok(_) => {
                            self.toast = Some((true, stt::PREVIEW_OPENED_BROWSER.into()));
                        }
                        Err(e) => {
                            let es = e.to_string();
                            self.push_notification(
                                false,
                                strings::fmt(stt::PREVIEW_BROWSER_FAILED, &[("err", &es)]),
                            );
                        }
                    }
                }
                Task::none()
            }
            TranslateMsg::PreviewBoundsChanged(rect) => {
                self.preview_bounds = Some(rect);
                self.sync_preview_task()
            }

            // Publish Modal
            TranslateMsg::OpenPublishModal => {
                self.publish_modal_open = true;
                self.publish_feedback = None;
                self.publish_page_check = None;
                let Some(tab) = self.active_tab() else {
                    self.publish_qa_report = None;
                    return self.sync_preview_task();
                };
                let qa_report = lint_wikitext(&tab.source_content, &tab.content.text());
                let title_vi = tab.title_vi.trim().to_string();
                let game = tab.game.clone();
                self.publish_qa_report = Some(qa_report);
                if title_vi.is_empty() {
                    return self.sync_preview_task();
                }
                self.publish_checking = true;
                let base_dir = self.project_root.clone();
                let check_task = Task::perform(
                    async move {
                        let api = FandomApiService::new(&base_dir);
                        api.check_wiki_vi_page_exists(&game, &title_vi).await
                    },
                    Message::PublishPageChecked,
                );
                Task::batch([self.sync_preview_task(), check_task])
            }
            TranslateMsg::QaJumpToLine(line_1based) => {
                self.publish_modal_open = false;
                let target_line = line_1based.saturating_sub(1);
                if let Some(tab) = self.active_tab_mut() {
                    use iced::widget::text_editor::{Action, Motion};
                    tab.content.perform(Action::Move(Motion::DocumentStart));
                    for _ in 0..target_line {
                        tab.content.perform(Action::Move(Motion::Down));
                    }
                    tab.content.perform(Action::Move(Motion::Home));
                }
                let line_px = (self.editor_font_size * self.settings.line_height_scale()).max(16.0);
                let y = (14.0 + (target_line as f32) * line_px - 28.0).max(0.0);
                self.editor_scroll_offset = y;
                Task::batch([
                    self.sync_preview_task(),
                    operation::scroll_to(
                        editor_scroll_id(),
                        iced::widget::scrollable::AbsoluteOffset {
                            x: None,
                            y: Some(y),
                        },
                    ),
                ])
            }
            TranslateMsg::QaRestoreFilenames => {
                let Some(tab) = self.active_tab_mut() else {
                    return Task::none();
                };
                let before = tab.content.text();
                let restored = restore_original_filenames(&tab.source_content, &before);
                if restored != before {
                    tab.push_undo_snapshot(before);
                    tab.set_text_and_refresh(&restored);
                    tab.dirty = true;
                    self.publish_qa_report =
                        Some(lint_wikitext(&tab.source_content, &restored));
                    self.show_toast(true, st::QA_RESTORED_TOAST);
                } else {
                    self.publish_qa_report =
                        Some(lint_wikitext(&tab.source_content, &before));
                }
                Task::none()
            }
            TranslateMsg::ClosePublishModal => {
                self.publish_modal_open = false;
                self.sync_preview_task()
            }
            TranslateMsg::PublishSummaryChanged(s) => {
                self.publish_summary = s;
                Task::none()
            }
            TranslateMsg::ConfirmPublish => {
                let Some((game, title_vi, content)) = self
                    .active_tab()
                    .map(|t| (t.game.clone(), t.title_vi.clone(), t.content.text()))
                else {
                    return Task::none();
                };
                if content.trim().is_empty() {
                    self.publish_feedback =
                        Some((false, st::PUBLISH_CONTENT_EMPTY_SHORT.to_string()));
                    return Task::none();
                }
                if let Err(err) = self.settings.validate_bot_credentials() {
                    self.publish_feedback = Some((false, err));
                    return Task::none();
                }
                self.publishing = true;
                self.publish_feedback = None;
                let base_dir = self.project_root.clone();
                let summary = self.publish_summary.clone();
                let user = self.settings.bot_user.clone();
                let pass = self.settings.bot_password.clone();
                let base_ts = self
                    .publish_page_check
                    .as_ref()
                    .and_then(|c| c.base_timestamp.clone());
                let start_ts = self
                    .publish_page_check
                    .as_ref()
                    .and_then(|c| c.start_timestamp.clone());

                Task::perform(
                    async move {
                        let api = FandomApiService::new(&base_dir);
                        api.publish_wiki_vi(
                            &game,
                            &user,
                            &pass,
                            &title_vi,
                            &content,
                            &summary,
                            base_ts.as_deref(),
                            start_ts.as_deref(),
                        )
                        .await
                    },
                    Message::PublishFinished,
                )
            }
            TranslateMsg::OpenBotSettings => {
                self.publish_modal_open = false;
                self.update(Message::OpenSettings(SettingsTab::FandomBot))
            }
            TranslateMsg::OpenPublishedWikiPage => {
                if let Some(tab) = self.active_tab() {
                    let title_vi = tab.title_vi.trim();
                    if !title_vi.is_empty() {
                        let sub = ether_core::fandom_api::get_subdomain(&tab.game);
                        let slug = title_vi.replace(' ', "_");
                        let url = format!("https://{sub}.fandom.com/vi/wiki/{slug}");
                        open_external_url(&url);
                    }
                }
                Task::none()
            }
        }
    }

    fn handle_assistant_msg(&mut self, msg: AssistantMsg) -> Task<Message> {
        match msg {
            AssistantMsg::SwitchTab(tab) => {
                self.assistant_tab = tab;
                self.dragging_pill = None;
                Task::none()
            }
            AssistantMsg::AiTranslateBlock(block) => {
                if self.asst_ai_running.is_some() {
                    return Task::none();
                }
                let cfg = Self::build_ai_request_config(&self.settings);
                if let Err(err) = cfg.validate() {
                    self.show_toast(false, err);
                    return Task::none();
                }
                let queue = self.collect_assistant_ai_queue(block, None);
                if queue.is_empty() {
                    self.show_toast(false, sas::AI_NO_EMPTY);
                    return Task::none();
                }
                let total_chunks = queue.len().div_ceil(BULK_AI_CHUNK_SIZE);
                self.asst_ai_cancel.store(false, Ordering::Relaxed);
                self.asst_ai_queue = queue;
                self.asst_ai_filled = 0;
                self.asst_ai_skipped = 0;
                self.asst_ai_running = Some((block, 1, total_chunks));
                self.spawn_assistant_ai_chunk(block, 0, total_chunks)
            }
            AssistantMsg::AiTranslateRow(block, idx) => {
                if self.asst_ai_running.is_some() {
                    return Task::none();
                }
                let cfg = Self::build_ai_request_config(&self.settings);
                if let Err(err) = cfg.validate() {
                    self.show_toast(false, err);
                    return Task::none();
                }
                let queue = self.collect_assistant_ai_queue(block, Some(idx));
                if queue.is_empty() {
                    self.show_toast(false, sas::AI_NO_EMPTY);
                    return Task::none();
                }
                self.asst_ai_cancel.store(false, Ordering::Relaxed);
                let src = queue[0].1.clone();
                self.asst_ai_queue = queue;
                self.asst_ai_filled = 0;
                self.asst_ai_skipped = 0;
                self.asst_ai_running = Some((block, 0, 0));
                let mode = Self::assistant_ai_mode(block);
                let game = self
                    .active_tab()
                    .map(|t| t.game.clone())
                    .unwrap_or_else(|| "hsr".to_string());
                let hints = self.collect_ai_glossary_hints(&src, &game);
                let sources = vec![src];
                Task::perform(
                    async move { translate_strings_batch(&cfg, mode, &sources, &hints).await },
                    move |res| Message::AssistantAiChunkFinished {
                        block,
                        chunk_idx: 0,
                        total_chunks: 1,
                        batch_indices: vec![idx],
                        is_single_row: true,
                        res,
                    },
                )
            }
            AssistantMsg::AiCancel => {
                self.asst_ai_cancel.store(true, Ordering::Relaxed);
                self.asst_ai_running = None;
                let total = self.asst_ai_queue.len();
                let fs = self.asst_ai_filled.to_string();
                let ts = total.to_string();
                self.show_toast(
                    false,
                    strings::fmt(sas::AI_CANCELLED, &[("filled", &fs), ("total", &ts)]),
                );
                Task::none()
            }
            AssistantMsg::AutoLookupAll => {
                let Some(tab) = self.active_tab() else {
                    return Task::none();
                };
                let tab_id = tab.id;
                let game = tab.game.clone();
                let mut terms: Vec<String> = Vec::new();
                for w in &self.assistant_scan.wikilinks {
                    if w.draft_vi.trim().is_empty() {
                        terms.push(w.target.clone());
                    }
                }
                for ib in &self.assistant_scan.infobox {
                    if ib.draft_vi.trim().is_empty() {
                        terms.push(ib.source_val.clone());
                    }
                }
                for t in &self.assistant_scan.templates {
                    if t.draft_vi.trim().is_empty() {
                        terms.push(t.source_val.clone());
                    }
                }
                for ar in &self.assistant_scan.auto_rules {
                    if ar.draft_vi.trim().is_empty() {
                        terms.push(ar.source_text.clone());
                    }
                }
                if terms.is_empty() {
                    self.show_toast(true, stt::ASSISTANT_AUTO_LOOKUP_NO_EMPTY);
                    return Task::none();
                }
                self.assistant_lookup_loading = true;
                let root = self.project_root.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let db = DatabaseService::new(&root);
                            let mut query_terms: Vec<String> = Vec::new();
                            for t in &terms {
                                query_terms.push(t.clone());
                                if t.contains(';') {
                                    for p in t.split(';') {
                                        let pt = p.trim();
                                        if !pt.is_empty() {
                                            query_terms.push(pt.to_string());
                                        }
                                    }
                                }
                            }
                            let raw = db.batch_get_exact_matches(Some(&game), &query_terms);
                            let lookup_one = |k: &str| -> Option<String> {
                                raw.get(k).and_then(|rec| {
                                    let vi = if !rec.name_vi.trim().is_empty() {
                                        rec.name_vi.clone()
                                    } else {
                                        rec.description_vi.clone()
                                    };
                                    if vi.trim().is_empty() { None } else { Some(vi) }
                                })
                            };
                            let mut out = HashMap::new();
                            for t in &terms {
                                if let Some(vi) = lookup_one(t) {
                                    out.insert(t.clone(), vi);
                                } else if t.contains(';') {
                                    let mut parts_vi = Vec::new();
                                    let mut any = false;
                                    for p in t.split(';') {
                                        let pt = p.trim();
                                        if pt.is_empty() {
                                            parts_vi.push(String::new());
                                        } else if let Some(vi) = lookup_one(pt) {
                                            any = true;
                                            parts_vi.push(vi);
                                        } else {
                                            parts_vi.push(pt.to_string());
                                        }
                                    }
                                    if any {
                                        out.insert(t.clone(), parts_vi.join(";"));
                                    }
                                }
                            }
                            out
                        })
                        .await
                        .unwrap_or_default()
                    },
                    move |matches| Message::AssistantAutoLookupFinished { tab_id, matches },
                )
            }
            AssistantMsg::OpenHomeForDownload => self.update(Message::SwitchScreen(Screen::Home)),
            AssistantMsg::ToggleBlock(blk) => {
                match blk {
                    AutoBlock::Wikilinks => self.open_wikilinks = !self.open_wikilinks,
                    AutoBlock::Infobox => self.open_infobox = !self.open_infobox,
                    AutoBlock::Templates => self.open_templates = !self.open_templates,
                    AutoBlock::AutoRules => self.open_auto_rules = !self.open_auto_rules,
                }
                Task::none()
            }
            AssistantMsg::ToggleHideMatched(blk) => {
                match blk {
                    AutoBlock::Wikilinks => {
                        self.hide_matched_wikilinks = !self.hide_matched_wikilinks;
                    }
                    AutoBlock::Infobox => {
                        self.hide_matched_infobox = !self.hide_matched_infobox;
                    }
                    AutoBlock::Templates => {
                        self.hide_matched_templates = !self.hide_matched_templates;
                    }
                    AutoBlock::AutoRules => {}
                }
                Task::none()
            }
            AssistantMsg::ToggleRefsSection => {
                self.open_refs = !self.open_refs;
                Task::none()
            }
            AssistantMsg::WikilinkDraftChanged(idx, v) => {
                if let Some(w) = self.assistant_scan.wikilinks.get_mut(idx) {
                    w.draft_vi = v;
                }
                self.sync_scan_to_tab_state();
                Task::none()
            }
            AssistantMsg::InfoboxDraftChanged(idx, v) => {
                if let Some(ib) = self.assistant_scan.infobox.get_mut(idx) {
                    ib.draft_vi = v;
                }
                self.sync_scan_to_tab_state();
                Task::none()
            }
            AssistantMsg::TemplateDraftChanged(idx, v) => {
                if let Some(tp) = self.assistant_scan.templates.get_mut(idx) {
                    tp.draft_vi = v;
                }
                self.sync_scan_to_tab_state();
                Task::none()
            }
            AssistantMsg::AutoRuleDraftChanged(idx, v) => {
                if let Some(ar) = self.assistant_scan.auto_rules.get_mut(idx) {
                    ar.draft_vi = v;
                }
                self.sync_scan_to_tab_state();
                Task::none()
            }
            AssistantMsg::InterwikiToggle(idx) => {
                if let Some(iw) = self.assistant_scan.interwiki.get_mut(idx) {
                    iw.enabled = !iw.enabled;
                }
                Task::none()
            }
            AssistantMsg::InterwikiTitleChanged(idx, v) => {
                if let Some(iw) = self.assistant_scan.interwiki.get_mut(idx) {
                    iw.title = v;
                }
                self.sync_scan_to_tab_state();
                Task::none()
            }
            AssistantMsg::InterwikiNewLangChanged(v) => {
                self.new_iw_lang = v;
                Task::none()
            }
            AssistantMsg::InterwikiNewTitleChanged(v) => {
                self.new_iw_title = v;
                Task::none()
            }
            AssistantMsg::InterwikiAdd => {
                let code = self.new_iw_lang.trim().to_lowercase();
                let title = self.new_iw_title.trim().to_string();
                if !code.is_empty() && !title.is_empty() {
                    if let Some(existing) = self
                        .assistant_scan
                        .interwiki
                        .iter_mut()
                        .find(|i| i.lang_code.eq_ignore_ascii_case(&code))
                    {
                        existing.title = title;
                        existing.enabled = true;
                    } else {
                        self.assistant_scan.interwiki.push(
                            ether_core::assistant::InterwikiEntry {
                                lang_code: code,
                                title,
                                enabled: true,
                                applied: false,
                            },
                        );
                    }
                    self.new_iw_lang.clear();
                    self.new_iw_title.clear();
                    self.sync_scan_to_tab_state();
                }
                Task::none()
            }
            AssistantMsg::RefDraftChanged(idx, v) => {
                if let Some(r) = self.assistant_scan.refs.get_mut(idx) {
                    r.draft_vi = v;
                }
                self.sync_scan_to_tab_state();
                Task::none()
            }
            AssistantMsg::ProseDraftChanged(idx, v) => {
                if let Some(p) = self.assistant_scan.prose.get_mut(idx) {
                    p.draft_vi = v;
                }
                self.sync_scan_to_tab_state();
                Task::none()
            }
            AssistantMsg::ApplyWikilinks => {
                self.apply_assistant_block("wikilink", sas::LABEL_WIKILINKS, |wt, s| {
                    apply_wikilinks(wt, &s.wikilinks)
                });
                self.motion.trigger_assistant_flash("wikilinks", true);
                Task::none()
            }
            AssistantMsg::RevertWikilinks => {
                self.revert_assistant_block("wikilink", sas::LABEL_WIKILINKS);
                self.motion.trigger_assistant_flash("wikilinks", false);
                Task::none()
            }
            AssistantMsg::ApplyInfobox => {
                self.apply_assistant_block("infobox", sas::LABEL_INFOBOX, |wt, s| {
                    apply_infobox(wt, &s.infobox)
                });
                self.motion.trigger_assistant_flash("infobox", true);
                Task::none()
            }
            AssistantMsg::RevertInfobox => {
                self.revert_assistant_block("infobox", sas::LABEL_INFOBOX);
                self.motion.trigger_assistant_flash("infobox", false);
                Task::none()
            }
            AssistantMsg::ApplyTemplates => {
                self.apply_assistant_block("template", sas::LABEL_TEMPLATES, |wt, s| {
                    apply_templates(wt, &s.templates)
                });
                self.motion.trigger_assistant_flash("templates", true);
                Task::none()
            }
            AssistantMsg::RevertTemplates => {
                self.revert_assistant_block("template", sas::LABEL_TEMPLATES);
                self.motion.trigger_assistant_flash("templates", false);
                Task::none()
            }
            AssistantMsg::ApplyAutoRules => {
                self.apply_assistant_block("auto", sas::LABEL_AUTO_RULES, |wt, s| {
                    apply_auto_rules(wt, &s.auto_rules)
                });
                self.motion.trigger_assistant_flash("auto", true);
                Task::none()
            }
            AssistantMsg::RevertAutoRules => {
                self.revert_assistant_block("auto", sas::LABEL_AUTO_RULES);
                self.motion.trigger_assistant_flash("auto", false);
                Task::none()
            }
            AssistantMsg::ApplyInterwiki => {
                self.apply_assistant_block("interwiki", sas::LABEL_INTERWIKI, |wt, s| {
                    apply_interwiki(wt, &s.interwiki)
                });
                self.motion.trigger_assistant_flash("interwiki", true);
                Task::none()
            }
            AssistantMsg::RevertInterwiki => {
                self.revert_assistant_block("interwiki", sas::LABEL_INTERWIKI);
                self.motion.trigger_assistant_flash("interwiki", false);
                Task::none()
            }
            AssistantMsg::ApplyRefs => {
                self.apply_assistant_block("ref", sas::LABEL_REFS, |wt, s| {
                    apply_refs(wt, &s.refs)
                });
                self.motion.trigger_assistant_flash("refs", true);
                Task::none()
            }
            AssistantMsg::RevertRefs => {
                self.revert_assistant_block("ref", sas::LABEL_REFS);
                self.motion.trigger_assistant_flash("refs", false);
                Task::none()
            }
            AssistantMsg::ApplyProse => {
                self.apply_assistant_block("prose", sas::LABEL_PROSE, |wt, s| {
                    apply_prose(wt, &s.prose)
                });
                self.motion.trigger_assistant_flash("prose", true);
                Task::none()
            }
            AssistantMsg::RevertProse => {
                self.revert_assistant_block("prose", sas::LABEL_PROSE);
                self.motion.trigger_assistant_flash("prose", false);
                Task::none()
            }
            AssistantMsg::ApplyAll => {
                self.apply_assistant_block("global", sas::LABEL_ALL, |wt, s| {
                    let t1 = apply_wikilinks(wt, &s.wikilinks);
                    let t2 = apply_infobox(&t1, &s.infobox);
                    let t3 = apply_templates(&t2, &s.templates);
                    let t4 = apply_auto_rules(&t3, &s.auto_rules);
                    let t5 = apply_refs(&t4, &s.refs);
                    let t6 = apply_prose(&t5, &s.prose);
                    apply_interwiki(&t6, &s.interwiki)
                });
                self.motion.trigger_assistant_flash("all", true);
                Task::none()
            }
            AssistantMsg::RevertAll => {
                self.revert_assistant_block("global", sas::LABEL_ALL);
                self.motion.trigger_assistant_flash("all", false);
                Task::none()
            }
            AssistantMsg::StartDragPill { en, vi } => {
                self.dragging_pill = Some(DraggingPill {
                    en,
                    vi,
                    word_count: 1,
                });
                Task::none()
            }
            AssistantMsg::AdjustDragWordCount(delta) => {
                if let Some(ref mut drag) = self.dragging_pill {
                    let next = (drag.word_count as isize + delta).clamp(1, 15) as usize;
                    drag.word_count = next;
                }
                Task::none()
            }
            AssistantMsg::DropPillOnProse(idx) => {
                if let Some(drag) = self.dragging_pill.take() {
                    if let Some(p) = self.assistant_scan.prose.get_mut(idx) {
                        p.draft_vi = apply_pill_to_text(
                            &p.draft_vi,
                            &drag.en,
                            &drag.vi,
                            drag.word_count,
                        );
                    }
                    self.sync_scan_to_tab_state();
                }
                Task::none()
            }
            AssistantMsg::QuickInsertPill { prose_idx, en, vi } => {
                self.dragging_pill = None;
                if let Some(p) = self.assistant_scan.prose.get_mut(prose_idx) {
                    p.draft_vi = apply_pill_to_text(&p.draft_vi, &en, &vi, 1);
                }
                self.sync_scan_to_tab_state();
                Task::none()
            }
            AssistantMsg::CancelDragPill => {
                self.dragging_pill = None;
                Task::none()
            }
            AssistantMsg::LookupTerm(term) => {
                self.lookup_drawer_open = true;
                self.lookup_tab = LookupTab::Database;
                self.db_query = term;
                self.db_page = 1;
                self.run_db_lookup();
                self.sync_preview_task()
            }
            AssistantMsg::PinLookupFlag(phrase) => {
                let clean = phrase.trim().to_string();
                if clean.is_empty() {
                    return Task::none();
                }
                let lines = find_flag_lines(&self.assistant_scan.prose, &clean);
                if let Some(tab) = self.active_tab_mut() {
                    let st = tab
                        .assistant_state
                        .get_or_insert_with(AssistantState::default);
                    if !st
                        .lookup_flags
                        .iter()
                        .any(|f| f.phrase.eq_ignore_ascii_case(&clean))
                    {
                        st.lookup_flags.push(LookupFlag {
                            phrase: clean.clone(),
                            is_done: false,
                            lines,
                        });
                        st.active_lookup_flag_index = (st.lookup_flags.len() as i32) - 1;
                    }
                }
                self.lookup_drawer_open = true;
                self.lookup_tab = LookupTab::Database;
                self.db_query = clean;
                self.db_page = 1;
                self.run_db_lookup();
                self.save_session();
                self.sync_preview_task()
            }
        }
    }

    fn handle_lookup_msg(&mut self, msg: LookupMsg) -> Task<Message> {
        match msg {
            LookupMsg::SwitchTab(tab) => {
                self.lookup_tab = tab;
                if tab == LookupTab::Glossary {
                    self.refresh_glossary_list();
                } else if tab == LookupTab::BulkPrompt && self.assistant_scan.prose.is_empty() {
                    self.rescan_active_tab_assistant();
                }
                Task::none()
            }
            LookupMsg::DbQueryChanged(q) => {
                self.db_query = q;
                Task::none()
            }
            LookupMsg::DbSearchSubmit => {
                self.db_page = 1;
                self.run_db_lookup();
                Task::none()
            }
            LookupMsg::DbGameFilter(g) => {
                self.db_game = g;
                self.db_page = 1;
                self.run_db_lookup();
                Task::none()
            }
            LookupMsg::DbColumnFilter(c) => {
                self.db_column = c;
                self.db_page = 1;
                self.run_db_lookup();
                Task::none()
            }
            LookupMsg::DbToggleCaseSensitive => {
                self.db_case_sensitive = !self.db_case_sensitive;
                self.db_page = 1;
                self.run_db_lookup();
                Task::none()
            }
            LookupMsg::DbPrevPage => {
                if self.db_page > 1 {
                    self.db_page -= 1;
                    self.run_db_lookup();
                }
                Task::none()
            }
            LookupMsg::DbNextPage => {
                let total_pages =
                    ((self.db_result.total_count.max(0) as usize).div_ceil(20)).max(1);
                if self.db_page < total_pages {
                    self.db_page += 1;
                    self.run_db_lookup();
                }
                Task::none()
            }
            LookupMsg::CopyText(txt) => {
                let preview: String = txt.chars().take(60).collect();
                self.toast = Some((true, strings::fmt(stt::COPIED_TEXT, &[("preview", &preview)])));
                iced::clipboard::write(txt)
            }
            LookupMsg::PinDbToGlossary { en, vi } => {
                let cat = self
                    .active_tab()
                    .map(|t| t.game.clone())
                    .unwrap_or_else(|| "global".to_string());
                let mut svc = GlossaryService::new(&self.project_root);
                svc.add_term(&cat, &en, &vi);
                match svc.save() {
                    Ok(()) => {
                        self.refresh_glossary_list();
                        self.toast = Some((
                            true,
                            strings::fmt(
                                stt::GLOSSARY_PINNED,
                                &[("cat", &cat), ("en", &en), ("vi", &vi)],
                            ),
                        ));
                    }
                    Err(e) => {
                        let es = e.to_string();
                        self.push_notification(
                            false,
                            strings::fmt(stt::GLOSSARY_SAVE_FAILED, &[("err", &es)]),
                        );
                    }
                }
                Task::none()
            }
            LookupMsg::FlagInputChanged(v) => {
                self.flag_input = v;
                Task::none()
            }
            LookupMsg::AddLookupFlag => {
                let phrase = self.flag_input.trim().to_string();
                self.flag_input.clear();
                if phrase.is_empty() {
                    return Task::none();
                }
                let lines = find_flag_lines(&self.assistant_scan.prose, &phrase);
                if let Some(tab) = self.active_tab_mut() {
                    let st = tab
                        .assistant_state
                        .get_or_insert_with(AssistantState::default);
                    st.lookup_flags.push(LookupFlag {
                        phrase: phrase.clone(),
                        is_done: false,
                        lines,
                    });
                    st.active_lookup_flag_index = (st.lookup_flags.len() as i32) - 1;
                }
                self.db_query = phrase;
                self.db_page = 1;
                self.run_db_lookup();
                self.save_session();
                self.motion.trigger_lookup_flag_pop();
                Task::none()
            }
            LookupMsg::SelectLookupFlag(idx) => {
                let phrase = self.active_tab_mut().and_then(|tab| {
                    let st = tab.assistant_state.as_mut()?;
                    let fl = st.lookup_flags.get(idx)?;
                    st.active_lookup_flag_index = idx as i32;
                    Some(fl.phrase.clone())
                });
                if let Some(p) = phrase {
                    self.db_query = p;
                    self.db_page = 1;
                    self.run_db_lookup();
                    self.save_session();
                }
                Task::none()
            }
            LookupMsg::ToggleLookupFlagDone(idx) => {
                if let Some(tab) = self.active_tab_mut() {
                    if let Some(st) = tab.assistant_state.as_mut() {
                        if let Some(fl) = st.lookup_flags.get_mut(idx) {
                            fl.is_done = !fl.is_done;
                        }
                    }
                }
                self.save_session();
                Task::none()
            }
            LookupMsg::RemoveLookupFlag(idx) => {
                if let Some(tab) = self.active_tab_mut() {
                    if let Some(st) = tab.assistant_state.as_mut() {
                        if idx < st.lookup_flags.len() {
                            st.lookup_flags.remove(idx);
                            if st.lookup_flags.is_empty() {
                                st.active_lookup_flag_index = -1;
                            } else if st.active_lookup_flag_index as usize >= st.lookup_flags.len() {
                                st.active_lookup_flag_index = (st.lookup_flags.len() as i32) - 1;
                            }
                        }
                    }
                }
                self.save_session();
                Task::none()
            }
            LookupMsg::PrevLookupFlag => {
                let target_idx = self.active_tab().and_then(|t| {
                    let st = t.assistant_state.as_ref()?;
                    if st.lookup_flags.is_empty() {
                        return None;
                    }
                    let next = if st.active_lookup_flag_index <= 0 {
                        st.lookup_flags.len() - 1
                    } else {
                        (st.active_lookup_flag_index - 1) as usize
                    };
                    Some(next)
                });
                if let Some(idx) = target_idx {
                    return self.handle_lookup_msg(LookupMsg::SelectLookupFlag(idx));
                }
                Task::none()
            }
            LookupMsg::NextLookupFlag => {
                let target_idx = self.active_tab().and_then(|t| {
                    let st = t.assistant_state.as_ref()?;
                    if st.lookup_flags.is_empty() {
                        return None;
                    }
                    let next = if st.active_lookup_flag_index < 0
                        || (st.active_lookup_flag_index as usize) + 1 >= st.lookup_flags.len()
                    {
                        0
                    } else {
                        (st.active_lookup_flag_index + 1) as usize
                    };
                    Some(next)
                });
                if let Some(idx) = target_idx {
                    return self.handle_lookup_msg(LookupMsg::SelectLookupFlag(idx));
                }
                Task::none()
            }
            LookupMsg::GlossaryCategoryFilter(c) => {
                self.glossary_category = c;
                self.refresh_glossary_list();
                Task::none()
            }
            LookupMsg::GlossarySearchChanged(q) => {
                self.glossary_search = q;
                self.refresh_glossary_list();
                Task::none()
            }
            LookupMsg::GlossaryNewEnChanged(v) => {
                self.glossary_new_en = v;
                Task::none()
            }
            LookupMsg::GlossaryNewViChanged(v) => {
                self.glossary_new_vi = v;
                Task::none()
            }
            LookupMsg::GlossaryNewCatChanged(v) => {
                self.glossary_new_cat = v;
                Task::none()
            }
            LookupMsg::GlossaryAddTerm => {
                let en = self.glossary_new_en.trim().to_string();
                let vi = self.glossary_new_vi.trim().to_string();
                let cat = self.glossary_new_cat.trim().to_string();
                if en.is_empty() || vi.is_empty() {
                    self.toast = Some((false, stt::GLOSSARY_NEED_BOTH.into()));
                    return Task::none();
                }
                let mut svc = GlossaryService::new(&self.project_root);
                svc.add_term(&cat, &en, &vi);
                match svc.save() {
                    Ok(()) => {
                        self.glossary_new_en.clear();
                        self.glossary_new_vi.clear();
                        self.refresh_glossary_list();
                        self.motion.trigger_glossary_add_pop();
                        self.toast = Some((
                            true,
                            strings::fmt(stt::GLOSSARY_SAVED, &[("en", &en), ("vi", &vi)]),
                        ));
                    }
                    Err(e) => {
                        let es = e.to_string();
                        self.push_notification(
                            false,
                            strings::fmt(stt::GLOSSARY_SAVE_FAILED, &[("err", &es)]),
                        );
                    }
                }
                Task::none()
            }
            LookupMsg::GlossaryRemoveTerm { category, source } => {
                let mut svc = GlossaryService::new(&self.project_root);
                svc.remove_term(Some(&category), &source);
                match svc.save() {
                    Ok(()) => {
                        self.refresh_glossary_list();
                        self.toast = Some((
                            true,
                            strings::fmt(stt::GLOSSARY_REMOVED, &[("source", &source)]),
                        ));
                    }
                    Err(e) => {
                        let es = e.to_string();
                        self.push_notification(
                            false,
                            strings::fmt(stt::GLOSSARY_REMOVE_FAILED, &[("err", &es)]),
                        );
                    }
                }
                Task::none()
            }
            LookupMsg::BulkPromptTemplateAction(act) => {
                self.bulk_prompt_template.perform(act);
                Task::none()
            }
            LookupMsg::BulkResetTemplate => {
                self.bulk_prompt_template =
                    text_editor::Content::with_text(DEFAULT_BULK_PROSE_PROMPT);
                self.settings.custom_batch_prompt = None;
                let _ = self.settings.save_to_dir(&self.app_dir);
                Task::none()
            }
            LookupMsg::BulkGenerateAndCopy => {
                if self.assistant_scan.prose.is_empty() {
                    self.rescan_active_tab_assistant();
                }
                if self.assistant_scan.prose.is_empty() {
                    self.toast = Some((false, stt::BULK_NO_PROSE.into()));
                    return Task::none();
                }
                let custom = self.bulk_prompt_template.text();
                self.settings.custom_batch_prompt = Some(custom.clone());
                let _ = self.settings.save_to_dir(&self.app_dir);
                let hints: Vec<(String, String)> = self
                    .assistant_scan
                    .wikilinks
                    .iter()
                    .filter(|w| !w.draft_vi.trim().is_empty())
                    .map(|w| (w.target.clone(), w.draft_vi.clone()))
                    .collect();
                let prompt = build_bulk_prose_prompt(Some(&custom), &self.assistant_scan.prose, &hints);
                let pcnt = self.assistant_scan.prose.len().to_string();
                self.toast = Some((
                    true,
                    strings::fmt(stt::BULK_PROMPT_COPIED, &[("count", &pcnt)]),
                ));
                iced::clipboard::write(prompt)
            }
            LookupMsg::BulkAiRun => {
                if self.bulk_ai_running {
                    return Task::none();
                }
                let cfg = Self::build_ai_request_config(&self.settings);
                if let Err(err) = cfg.validate() {
                    self.show_toast(false, err);
                    return Task::none();
                }
                if self.assistant_scan.prose.is_empty() {
                    self.rescan_active_tab_assistant();
                }
                if self.assistant_scan.prose.is_empty() {
                    self.show_toast(false, stt::BULK_NO_PROSE);
                    return Task::none();
                }
                let total = self.assistant_scan.prose.len();
                let total_chunks = total.div_ceil(BULK_AI_CHUNK_SIZE);
                self.bulk_ai_cancel.store(false, Ordering::Relaxed);
                self.bulk_ai_running = true;
                self.bulk_ai_progress = Some((1, total_chunks));
                self.bulk_ai_filled = 0;
                self.bulk_ai_total = total;
                self.bulk_ai_skipped = 0;
                self.spawn_bulk_ai_chunk(0, total_chunks)
            }
            LookupMsg::BulkAiCancel => {
                self.bulk_ai_cancel.store(true, Ordering::Relaxed);
                self.bulk_ai_running = false;
                self.bulk_ai_progress = None;
                self.finish_bulk_ai_apply(true);
                Task::none()
            }
            LookupMsg::BulkPasteAction(act) => {
                self.bulk_paste_output.perform(act);
                Task::none()
            }
            LookupMsg::OpenHomeForDownload => self.update(Message::SwitchScreen(Screen::Home)),
            LookupMsg::BulkApplyPastedOutput => {
                let raw = self.bulk_paste_output.text();
                let parsed = parse_bulk_prose_output(&raw);
                if parsed.is_empty() {
                    self.toast = Some((false, stt::BULK_PARSE_FAILED.into()));
                    return Task::none();
                }
                let mut filled = 0usize;
                for (num, txt) in parsed {
                    if let Some(entry) = self.assistant_scan.prose.get_mut(num.saturating_sub(1)) {
                        entry.draft_vi = txt;
                        filled += 1;
                    }
                }
                self.sync_scan_to_tab_state();
                self.save_session();
                let filled_s = filled.to_string();
                self.toast = Some((
                    true,
                    strings::fmt(stt::BULK_APPLIED, &[("count", &filled_s)]),
                ));
                Task::none()
            }
        }
    }

    fn handle_key_shortcut(&mut self, key: Key, mods: Modifiers) -> Task<Message> {
        if mods.alt()
            && !mods.control()
            && !mods.shift()
            && self.screen == Screen::Translate
            && !self.has_overlay_open()
            && matches!(&key, Key::Character(c) if c.eq_ignore_ascii_case("z"))
        {
            return self.update(Message::Translate(TranslateMsg::ToggleWordWrap));
        }
        if self.screen == Screen::Onboarding
            || (self.screen == Screen::Guides && self.guides.return_screen == Screen::Onboarding)
        {
            if matches!(key, Key::Named(keyboard::key::Named::Escape)) {
                if self.confirm_action.is_some() {
                    return self.update(Message::ConfirmDialogCancel);
                }
                if self.screen == Screen::Guides {
                    if self.guides.lightbox.is_some() {
                        self.guides.lightbox = None;
                        return Task::none();
                    }
                    return self.exit_guides();
                }
                return self.update(Message::Onboarding(OnboardingMsg::Skip));
            }
            return Task::none();
        }
        let ctrl = mods.control();

        if ctrl {
            if let Key::Character(ref ch) = key {
                match ch.to_ascii_lowercase().as_str() {
                    "/" => return self.update(Message::TogglePalette),
                    "1" if !self.has_overlay_open() => {
                        return self.update(Message::SwitchScreen(Screen::Home));
                    }
                    "2" if !self.has_overlay_open() => {
                        return self.update(Message::SwitchScreen(Screen::Translate));
                    }
                    "," => return self.update(Message::OpenSettings(SettingsTab::System)),
                    "t" if mods.shift() => return self.update(Message::ToggleTheme),
                    "o" if !self.has_overlay_open() => {
                        return self.update(Message::RunCommand(CommandId::OpenProjectFile));
                    }
                    "s" if mods.shift() && self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::RunCommand(CommandId::SaveActiveTabAs));
                    }
                    "s" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::SaveActiveTab));
                    }
                    "n" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::NewTab));
                    }
                    "w" if self.screen == Screen::Translate && !self.has_overlay_open() && self.active_tab_id > 0 => {
                        return self.update(Message::Translate(TranslateMsg::CloseTab(self.active_tab_id)));
                    }
                    "f" | "h" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::ToggleFindBar));
                    }
                    "\\" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::ToggleSidebar));
                    }
                    "b" if mods.shift() && self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::ToggleSidebar));
                    }
                    "b" if self.screen == Screen::Translate && !self.has_overlay_open() && self.assistant_mode == AssistantViewMode::Off => {
                        return self.update(Message::Translate(TranslateMsg::WrapSelection(WrapKind::Bold)));
                    }
                    "i" if self.screen == Screen::Translate && !self.has_overlay_open() && self.assistant_mode == AssistantViewMode::Off => {
                        return self.update(Message::Translate(TranslateMsg::WrapSelection(WrapKind::Italic)));
                    }
                    "k" if mods.shift() && self.screen == Screen::Translate && !self.has_overlay_open() && self.assistant_mode == AssistantViewMode::Off => {
                        return self.update(Message::Translate(TranslateMsg::WrapSelection(WrapKind::PipeLink)));
                    }
                    "k" if self.screen == Screen::Translate && !self.has_overlay_open() && self.assistant_mode == AssistantViewMode::Off => {
                        return self.update(Message::Translate(TranslateMsg::WrapSelection(WrapKind::Wikilink)));
                    }
                    "a" if mods.shift() && !self.has_overlay_open() => {
                        self.set_screen(Screen::Translate);
                        return self.update(Message::Translate(TranslateMsg::ToggleAssistantMode));
                    }
                    "l" if !self.has_overlay_open() => {
                        self.set_screen(Screen::Translate);
                        return self.update(Message::Translate(TranslateMsg::ToggleLookupDrawer));
                    }
                    "p" if mods.shift() && self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::RefreshPreview));
                    }
                    "u" if mods.shift() && self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::OpenPublishModal));
                    }
                    "z" if self.screen == Screen::Translate
                        && !self.has_overlay_open()
                        && self.assistant_mode == AssistantViewMode::Off
                        && !self.find_open =>
                    {
                        return self.update(Message::Translate(TranslateMsg::Undo));
                    }
                    "y" if self.screen == Screen::Translate
                        && !self.has_overlay_open()
                        && self.assistant_mode == AssistantViewMode::Off
                        && !self.find_open =>
                    {
                        return self.update(Message::Translate(TranslateMsg::Redo));
                    }
                    "=" | "+" if mods.alt() => {
                        return self.update(Message::UiScaleStep(0.1));
                    }
                    "-" if mods.alt() => {
                        return self.update(Message::UiScaleStep(-0.1));
                    }
                    "0" if mods.alt() => {
                        return self.update(Message::UiScaleReset);
                    }
                    "=" | "+" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::ZoomIn));
                    }
                    "-" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::ZoomOut));
                    }
                    "0" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::ZoomReset));
                    }
                    _ => {}
                }
            }
        }

        if !ctrl && !mods.alt() && !self.has_overlay_open() {
            if let Key::Character(ref ch) = key {
                if ch.as_str() == "/" {
                    return self.update(Message::TogglePalette);
                }
            }
        }

        if let Key::Named(named) = key {
            match named {
                keyboard::key::Named::Escape => {
                    if self.dragging_pill.is_some() {
                        self.dragging_pill = None;
                        return Task::none();
                    }
                    if self.palette_open {
                        return self.update(Message::ClosePalette);
                    }
                    if self.editor_context_menu.is_some() {
                        self.editor_context_menu = None;
                        return Task::none();
                    }
                    if self.shortcuts_modal_open {
                        return self.update(Message::ToggleShortcutsModal);
                    }
                    if self.confirm_action.is_some() {
                        return self.update(Message::ConfirmDialogCancel);
                    }
                    if self.settings_open {
                        return self.update(Message::Settings(SettingsMsg::Close));
                    }
                    if self.notif_panel_open {
                        return self.update(Message::CloseNotifications);
                    }
                    if self.queue_modal_open {
                        return self.update(Message::Translate(TranslateMsg::CloseQueueModal));
                    }
                    if self.ai_selection_modal.is_some() {
                        self.ai_selection_modal = None;
                        return Task::none();
                    }
                    if self.publish_modal_open {
                        return self.update(Message::Translate(TranslateMsg::ClosePublishModal));
                    }
                    if self.find_open {
                        return self.update(Message::Translate(TranslateMsg::ToggleFindBar));
                    }
                    if self.screen == Screen::Translate
                        && self.assistant_mode != AssistantViewMode::Off
                    {
                        return self.update(Message::SetAssistantViewMode(AssistantViewMode::Off));
                    }
                    if self.renaming_path.is_some() {
                        return self.update(Message::Home(HomeMsg::CancelRenameFile));
                    }
                    if self.screen == Screen::Guides {
                        if self.guides.lightbox.is_some() {
                            self.guides.lightbox = None;
                            return Task::none();
                        }
                        return self.exit_guides();
                    }
                }
                keyboard::key::Named::ArrowUp if self.palette_open => {
                    return self.update(Message::PaletteMove(-1));
                }
                keyboard::key::Named::ArrowDown if self.palette_open => {
                    return self.update(Message::PaletteMove(1));
                }
                keyboard::key::Named::Tab
                    if ctrl && self.screen == Screen::Translate && !self.has_overlay_open() && self.tabs.len() > 1 =>
                {
                    if let Some(pos) = self.tabs.iter().position(|t| t.id == self.active_tab_id) {
                        let next_pos = if mods.shift() {
                            (pos + self.tabs.len() - 1) % self.tabs.len()
                        } else {
                            (pos + 1) % self.tabs.len()
                        };
                        let next_id = self.tabs[next_pos].id;
                        return self.update(Message::Translate(TranslateMsg::SelectTab(next_id)));
                    }
                }
                keyboard::key::Named::F1 => {
                    return self.update(Message::ToggleShortcutsModal);
                }
                keyboard::key::Named::F2 if !self.has_overlay_open() => {
                    self.set_screen(Screen::Translate);
                    return self.update(Message::Translate(TranslateMsg::ToggleAssistantMode));
                }
                keyboard::key::Named::F11 if !self.has_overlay_open() => {
                    return self.update(Message::RunCommand(CommandId::ToggleFocusMode));
                }
                keyboard::key::Named::F5 if !self.has_overlay_open() => {
                    if self.screen == Screen::Home {
                        return self.update(Message::RunCommand(CommandId::RefreshDashboard));
                    } else {
                        return self.update(Message::Translate(TranslateMsg::RefreshRecentChanges));
                    }
                }
                _ => {}
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let reduced = self.motion.reduced;
        let theme_t = self.motion.theme_t();
        let p = Palette::lerp(
            Palette::for_theme(AppTheme::Dark),
            Palette::for_theme(AppTheme::Light),
            theme_t,
        );
        let spinner_angle = self.motion.spinner_angle;
        let pulse_alpha = self.motion.pulse_alpha();

        let titlebar = self.view_titlebar(p);
        let bot_configured = self.settings.validate_bot_credentials().is_ok();

        let screen_t = self.motion.screen_enter.value.clamp(0.0, 1.0);
        let p_screen = p.with_alpha(screen_t);

        let raw_content: Element<'_, Message> = match self.screen {
            Screen::Onboarding => view_onboarding(OnboardingViewProps {
                palette: p_screen,
                app_logo: self.app_logo.clone(),
                app_theme: self.app_theme,
                ui_scale_setting: self.settings.effective_ui_scale(),
                logical_width: self.last_physical_size.width / self.ui_scale.max(0.5),
                step: self.onboarding.step,
                is_replay: self.onboarding.is_replay,
                wv2_version: self.onboarding.wv2_version.as_deref(),
                wv2_downloading: self.onboarding.wv2_downloading,
                wv2_notice: self.onboarding.wv2_notice.as_ref(),
                games: &self.games,
                bot_user: &self.onboarding.bot_user,
                bot_password: &self.onboarding.bot_password,
                bot_dirty: self.onboarding.bot_dirty,
                bot_verified: self.onboarding.bot_verified,
                bot_verifying: self.onboarding.bot_verifying,
                bot_status: self.onboarding.bot_status.as_ref(),
                existing_bot_user: &self.settings.bot_user,
                reduced,
                spinner_angle,
                pulse_alpha,
                step_enter: self.motion.onb_step_enter.value,
                step_dir: self.motion.onb_step_dir,
                step_progress: self.motion.onb_progress.value,
                celebrate_pop: self.motion.onb_celebrate.value,
                game_hover: [
                    self.motion.onb_game_hover[0].value,
                    self.motion.onb_game_hover[1].value,
                    self.motion.onb_game_hover[2].value,
                ],
            })
            .map(Message::Onboarding),
            Screen::Guides => view_guides(GuidesViewProps {
                palette: p_screen,
                selected_id: self.guides.selected_id,
                search_query: &self.guides.search_query,
                selected_category: &self.guides.selected_category,
                parsed_items: self.guides.parsed.items(),
                lightbox: self
                    .guides
                    .lightbox
                    .as_ref()
                    .or(self.guides.last_lightbox.as_ref()),
                lightbox_anim: self.motion.guide_lightbox,
                guide_enter: self.motion.guide_enter.value,
                reduced,
            })
            .map(Message::Guides),
            Screen::Home => {
                let (card_delays, recent_d, cal_delays, growth_d) = if self.motion.home_stagger_cold {
                    ([0.0, 0.055, 0.11], 0.14, [0.07, 0.10, 0.13], 0.12)
                } else {
                    ([0.0, 0.025, 0.05], 0.04, [0.02, 0.04, 0.06], 0.04)
                };
                let game_stagger = [
                    self.motion.home_item_t(card_delays[0]),
                    self.motion.home_item_t(card_delays[1]),
                    self.motion.home_item_t(card_delays[2]),
                ];
                let game_hover = [
                    self.motion.game_hover[0].value,
                    self.motion.game_hover[1].value,
                    self.motion.game_hover[2].value,
                ];
                let calendar_stagger = [
                    self.motion.home_item_t(cal_delays[0]),
                    self.motion.home_item_t(cal_delays[1]),
                    self.motion.home_item_t(cal_delays[2]),
                ];
                let chart_points = [
                    self.motion.chart_points[0].value,
                    self.motion.chart_points[1].value,
                    self.motion.chart_points[2].value,
                    self.motion.chart_points[3].value,
                    self.motion.chart_points[4].value,
                ];
                view_home(HomeViewProps {
                    palette: p_screen,
                    games: &self.games,
                    checking_updates: self.checking_updates,
                    stats: &self.stats,
                    stats_loading: self.stats_loading,
                    selected_chart_game: &self.selected_chart_game,
                    calendar_events: &self.calendar_events,
                    calendar_loading: self.calendar_loading,
                    calendar_failed: self.calendar_failed,
                    calendar_year: self.calendar_year,
                    calendar_month: self.calendar_month,
                    calendar_selected_date: self.calendar_selected_date,
                    calendar_filter: &self.calendar_filter,
                    recent_files: &self.recent_files,
                    recent_search: &self.recent_search,
                    renaming_path: self.renaming_path.as_deref(),
                    rename_draft: &self.rename_draft,
                    storage: &self.storage,
                    reduced,
                    spinner_angle,
                    pulse_alpha,
                    game_stagger,
                    game_hover,
                    recent_stagger: self.motion.home_item_t(recent_d),
                    calendar_stagger,
                    growth_stagger: self.motion.home_item_t(growth_d),
                    chart_reveal: self.motion.chart_reveal,
                    chart_points,
                    calendar_slide: self.motion.calendar_slide.value,
                    calendar_dir: self.motion.calendar_dir,
                    calendar_day_pop: self.motion.calendar_day_pop.value,
                })
                .map(Message::Home)
            }
            Screen::Translate => {
                let effective_preview = if self.assistant_mode == AssistantViewMode::Off {
                    self.preview_mode
                } else {
                    PreviewMode::EditorOnly
                };
                let panels_animating =
                    self.motion.any_translate_panel_animating() || self.resizing_sidebar;
                let effective_theme = if theme_t >= 0.5 {
                    AppTheme::Light
                } else {
                    AppTheme::Dark
                };

                let st_opt = self.active_tab().and_then(|t| t.assistant_state.as_ref());
                let active_game_db_ok = self.active_tab().is_some_and(|t| {
                    self.games.iter().any(|g| g.game_id == t.game && g.installed)
                });
                let avail_games = [
                    self.games.iter().any(|g| g.game_id == "genshin" && g.installed),
                    self.games.iter().any(|g| g.game_id == "hsr" && g.installed),
                    self.games.iter().any(|g| g.game_id == "zzz" && g.installed),
                ];
                let lookup_game_db_ok = if self.db_game == "all" {
                    self.games.iter().any(|g| g.installed)
                } else {
                    self.games.iter().any(|g| g.game_id == self.db_game && g.installed)
                };
                let flash_ref = self
                    .motion
                    .assistant_flash
                    .as_ref()
                    .map(|f| (f.tag.as_str(), f.positive, f.intensity));
                let asst_t = self.motion.assistant_split.value.clamp(0.0, 1.0);
                let assistant_mask: Option<Element<'_, TranslateMsg>> = if asst_t > 0.01 {
                    let p_mask = p_screen.with_alpha(asst_t);
                    Some(
                        view_assistant(AssistantViewProps {
                            palette: p_mask,
                            active_tab: self.assistant_tab,
                            scan: &self.assistant_scan,
                            game_db_available: active_game_db_ok,
                            scanning: self.assistant_scanning,
                            auto_lookup_loading: self.assistant_lookup_loading,
                            hide_matched_wikilinks: self.hide_matched_wikilinks,
                            hide_matched_infobox: self.hide_matched_infobox,
                            hide_matched_templates: self.hide_matched_templates,
                            has_backup_wikilink: st_opt
                                .is_some_and(|s| s.backup_wikilink.is_some()),
                            has_backup_infobox: st_opt
                                .is_some_and(|s| s.backup_infobox.is_some()),
                            has_backup_template: st_opt
                                .is_some_and(|s| s.backup_template.is_some()),
                            has_backup_auto: st_opt.is_some_and(|s| s.backup_auto.is_some()),
                            has_backup_interwiki: st_opt
                                .is_some_and(|s| s.backup_interwiki.is_some()),
                            has_backup_ref: st_opt.is_some_and(|s| s.backup_ref.is_some()),
                            has_backup_prose: st_opt.is_some_and(|s| s.backup_prose.is_some()),
                            has_backup_global: st_opt.is_some_and(|s| s.backup_global.is_some()),
                            new_iw_lang: &self.new_iw_lang,
                            new_iw_title: &self.new_iw_title,
                            dragging_pill: self.dragging_pill.as_ref(),
                            ai_running: self.asst_ai_running,
                            tab_pill_pos: self.motion.assistant_pill.value,
                            acc_wikilinks: self.motion.acc_wikilinks.value,
                            acc_infobox: self.motion.acc_infobox.value,
                            acc_templates: self.motion.acc_templates.value,
                            acc_auto_rules: self.motion.acc_auto_rules.value,
                            acc_refs: self.motion.acc_refs.value,
                            flash: flash_ref,
                            reduced,
                        })
                        .map(TranslateMsg::Assistant),
                    )
                } else {
                    None
                };

                let drawer_t = self.motion.lookup_drawer.value.clamp(0.0, 1.0);
                let lookup_drawer: Option<Element<'_, TranslateMsg>> =
                    if self.lookup_drawer_open || drawer_t > 0.01 {
                        let empty_flags: &[LookupFlag] = &[];
                        let flags = st_opt
                            .map(|s| s.lookup_flags.as_slice())
                            .unwrap_or(empty_flags);
                        let active_flag_index = st_opt
                            .map(|s| s.active_lookup_flag_index)
                            .unwrap_or(-1);
                        let p_drawer = p_screen.with_alpha(drawer_t);
                        Some(
                            view_lookup_drawer(LookupDrawerProps {
                                palette: p_drawer,
                                active_tab: self.lookup_tab,
                                db_query: &self.db_query,
                                db_game: &self.db_game,
                                db_column: &self.db_column,
                                db_case_sensitive: self.db_case_sensitive,
                                db_page: self.db_page,
                                db_result: &self.db_result,
                                game_db_available: lookup_game_db_ok,
                                available_games: avail_games,
                                flags,
                                active_flag_index,
                                flag_input: &self.flag_input,
                                glossary_category: &self.glossary_category,
                                glossary_search: &self.glossary_search,
                                glossary_items: &self.glossary_items,
                                glossary_new_en: &self.glossary_new_en,
                                glossary_new_vi: &self.glossary_new_vi,
                                glossary_new_cat: &self.glossary_new_cat,
                                prose_count: self.assistant_scan.prose.len(),
                                bulk_prompt_template: &self.bulk_prompt_template,
                                bulk_paste_output: &self.bulk_paste_output,
                                bulk_ai_running: self.bulk_ai_running,
                                bulk_ai_progress: self.bulk_ai_progress,
                                tab_pill_pos: self.motion.lookup_pill.value,
                                flag_pop: self.motion.lookup_flag_pop.value,
                                glossary_pop: self.motion.glossary_add_pop.value,
                                reduced,
                            })
                            .map(TranslateMsg::Lookup),
                        )
                    } else {
                        None
                    };

                view_translate(TranslateViewProps {
                    palette: p_screen,
                    app_theme: effective_theme,
                    sidebar_open: self.sidebar_open && !self.focus_mode,
                    focus_mode: self.focus_mode,
                    sidebar_width: self.sidebar_width,
                    resizing_sidebar: self.resizing_sidebar,
                    sidebar_divider_hovered: self.sidebar_divider_hovered,
                    tabs: &self.tabs,
                    active_tab_id: self.active_tab_id,
                    hovered_tab_id: self.hovered_tab_id,
                    dragging_tab_dx: self.dragging_tab.map(|(id, span)| {
                        let dx = span
                            .map(|(anchor, cur)| (cur - anchor).clamp(-65.0, 65.0))
                            .unwrap_or(0.0);
                        (id, dx)
                    }),
                    tab_open_anim: self
                        .motion
                        .tab_open_id
                        .map(|id| (id, self.motion.tab_open.value)),
                    tab_close_anim: self
                        .motion
                        .closing_tab
                        .as_ref()
                        .map(|(idx, title, s)| (*idx, title.as_str(), s.value)),
                    syntax_mode: self.syntax_mode,
                    word_wrap: self.word_wrap,
                    low_spec_mode: self.settings.effective_low_spec_mode(),
                    editor_font_size: self.editor_font_size,
                    editor_line_height: self.settings.line_height_scale(),
                    editor_font_family: self.settings.clean_font_family(),
                    preview_mode: effective_preview,
                    assistant_active: self.assistant_mode != AssistantViewMode::Off,
                    assistant_scanning: self.assistant_scanning,
                    lookup_drawer_open: self.lookup_drawer_open,
                    preview_loading: self.preview_loading,
                    preview_error: self.preview_error.as_deref(),
                    webview_unavailable: self.webview_unavailable.as_deref(),
                    fetching_en: self.fetching_en,
                    recent_changes: &self.recent_changes,
                    recent_changes_loading: self.recent_changes_loading,
                    queue: &self.queue,
                    queue_index: self.queue_index,
                    find_open: self.find_open,
                    find_query: &self.find_query,
                    replace_query: &self.replace_query,
                    find_case_sensitive: self.find_case_sensitive,
                    bot_configured,
                    bot_user: &self.settings.bot_user,
                    last_saved_time: &self.last_saved_time,
                    sidebar_t: self.motion.sidebar.value,
                    find_bar_t: self.motion.find_bar.value,
                    editor_tab_fade: self.motion.editor_tab_fade.value,
                    assistant_mask,
                    assistant_mask_t: asst_t,
                    lookup_drawer,
                    lookup_drawer_t: drawer_t,
                    reduced,
                    spinner_angle,
                    pulse_alpha,
                    panels_animating,
                })
                .map(Message::Translate)
            }
        };

        let screen_ox = if !reduced && screen_t < 0.998 {
            (1.0 - screen_t) * self.motion.screen_dir * 20.0
        } else {
            0.0
        };
        let content: Element<'_, Message> = MotionBox::new(raw_content)
            .offset(screen_ox, 0.0)
            .into();

        let main_col = column![titlebar, container(content).width(Fill).height(Fill)].height(Fill);

        let base: Element<'_, Message> = container(main_col)
            .width(Fill)
            .height(Fill)
            .style(theme::app_shell_style(p))
            .into();

        let mut layers: Vec<Element<'_, Message>> = vec![base];

        if self.motion.notif.is_mounted() {
            layers.push(self.view_notifications_panel(p));
        }

        if self.motion.toast.is_mounted() {
            if let Some((ok, msg)) = self.active_toast.as_ref().or(self.last_toast.as_ref()) {
                layers.push(self.view_toast_pill(p, *ok, msg));
            }
        }

        if self.motion.queue.is_mounted() {
            layers.push(
                opaque(
                    view_queue_modal(
                        p,
                        self.motion.queue,
                        reduced,
                        &self.queue_input,
                        &self.queue,
                        self.queue_index,
                    )
                    .map(Message::Translate),
                ),
            );
        }

        if self.motion.publish.is_mounted() {
            let (game, title_vi, content_empty) = self
                .active_tab()
                .map(|t| (t.game.as_str(), t.title_vi.as_str(), t.content.text().trim().is_empty()))
                .unwrap_or(("hsr", "", true));
            layers.push(
                opaque(
                    view_publish_modal(
                        p,
                        self.motion.publish,
                        reduced,
                        spinner_angle,
                        pulse_alpha,
                        game,
                        title_vi,
                        content_empty,
                        &self.publish_summary,
                        &self.settings.bot_user,
                        bot_configured,
                        self.publish_checking,
                        self.publish_page_check.as_ref(),
                        self.publish_qa_report.as_ref(),
                        self.publishing,
                        self.publish_feedback.as_ref(),
                    )
                    .map(Message::Translate),
                ),
            );
        }

        if self.motion.settings.is_mounted() {
            let credits_stagger = [
                self.motion.credits_item_t(0.0),
                self.motion.credits_item_t(0.05),
                self.motion.credits_item_t(0.10),
                self.motion.credits_item_t(0.15),
            ];
            layers.push(
                opaque(
                    view_settings_modal(
                        p,
                        self.app_logo.clone(),
                        self.motion.settings,
                        reduced,
                        self.motion.settings_pill.value,
                        credits_stagger,
                        spinner_angle,
                        pulse_alpha,
                        self.app_theme,
                        self.settings_tab,
                        &self.settings_draft,
                        self.bot_verifying,
                        self.bot_status.as_ref(),
                        self.ai_testing,
                        self.ai_status.as_ref(),
                        self.ai_fetching_models,
                        &self.ai_models,
                        self.checking_app_update,
                        self.applying_app_update,
                        self.update_check_result.as_ref(),
                    )
                    .map(Message::Settings),
                ),
            );
        }

        if self.motion.shortcuts.is_mounted() {
            layers.push(opaque(self.view_shortcuts_modal(
                p,
                self.motion.shortcuts,
                reduced,
            )));
        }

        if self.motion.confirm.is_mounted() {
            if let Some(ref action) = self.confirm_action.as_ref().or(self.last_confirm_action.as_ref()) {
                layers.push(opaque(self.view_confirm_modal(
                    p,
                    action,
                    self.motion.confirm,
                    reduced,
                    spinner_angle,
                    pulse_alpha,
                )));
            }
        }

        if self.motion.palette.is_mounted() {
            layers.push(opaque(view_palette(
                p,
                self.motion.palette,
                reduced,
                self.motion.palette_highlight.value,
                self.screen == Screen::Translate,
                self.palette_category,
                &self.palette_query,
                self.palette_selected,
                Message::PaletteQueryChanged,
                Message::PaletteCategoryChanged,
                Message::PaletteSubmit,
                Message::RunCommand,
                Message::ClosePalette,
            )));
        }

        if let Some(ref modal) = self.ai_selection_modal {
            layers.push(opaque(self.view_ai_selection_modal(p, modal, spinner_angle, reduced, pulse_alpha)));
        }

        if let Some(pos) = self.editor_context_menu {
            layers.push(self.view_editor_context_menu(p, pos));
        }

        if !self.window_maximized {
            layers.push(view_resize_handles());
        }

        stack(layers).width(Fill).height(Fill).into()
    }

    fn assistant_ai_mode(block: AssistantAiBlock) -> AssistantAiMode {
        match block {
            AssistantAiBlock::Wikilinks
            | AssistantAiBlock::Infobox
            | AssistantAiBlock::Templates => AssistantAiMode::Term,
            AssistantAiBlock::AutoRules
            | AssistantAiBlock::Refs
            | AssistantAiBlock::Prose => AssistantAiMode::Prose,
        }
    }

    fn collect_assistant_ai_queue(
        &self,
        block: AssistantAiBlock,
        only_idx: Option<usize>,
    ) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        let match_idx = |i: usize| only_idx.is_none_or(|o| o == i);
        match block {
            AssistantAiBlock::Wikilinks => {
                for (i, w) in self.assistant_scan.wikilinks.iter().enumerate() {
                    if match_idx(i) && !w.matched_db && w.draft_vi.trim().is_empty() {
                        out.push((i, w.target.clone()));
                    }
                }
            }
            AssistantAiBlock::Infobox => {
                for (i, ib) in self.assistant_scan.infobox.iter().enumerate() {
                    if match_idx(i) && !ib.matched_db && ib.draft_vi.trim().is_empty() {
                        out.push((i, ib.source_val.clone()));
                    }
                }
            }
            AssistantAiBlock::Templates => {
                for (i, t) in self.assistant_scan.templates.iter().enumerate() {
                    if match_idx(i) && !t.matched_db && t.draft_vi.trim().is_empty() {
                        out.push((i, t.source_val.clone()));
                    }
                }
            }
            AssistantAiBlock::AutoRules => {
                for (i, ar) in self.assistant_scan.auto_rules.iter().enumerate() {
                    if match_idx(i) && !ar.matched_db && ar.draft_vi.trim().is_empty() {
                        let src = if ar.rule_id == "rule_header" || ar.rule_id == "rule_dialogue" {
                            ar.raw_line.clone()
                        } else {
                            ar.source_text.clone()
                        };
                        out.push((i, src));
                    }
                }
            }
            AssistantAiBlock::Refs => {
                for (i, r) in self.assistant_scan.refs.iter().enumerate() {
                    if match_idx(i) && r.draft_vi.trim().is_empty() {
                        out.push((i, r.inner_en.clone()));
                    }
                }
            }
            AssistantAiBlock::Prose => {
                for (i, p) in self.assistant_scan.prose.iter().enumerate() {
                    if match_idx(i) && p.draft_vi.trim().is_empty() {
                        out.push((i, p.source_text.clone()));
                    }
                }
            }
        }
        out
    }

    fn apply_assistant_ai_entry(
        &mut self,
        block: AssistantAiBlock,
        idx: usize,
        val: String,
    ) -> bool {
        let cleaned = val.trim();
        if cleaned.is_empty() {
            return false;
        }
        match block {
            AssistantAiBlock::Wikilinks => {
                if let Some(w) = self.assistant_scan.wikilinks.get_mut(idx) {
                    if w.draft_vi.trim().is_empty() {
                        w.draft_vi = cleaned.to_string();
                        w.ai_filled = true;
                        return true;
                    }
                }
            }
            AssistantAiBlock::Infobox => {
                if let Some(ib) = self.assistant_scan.infobox.get_mut(idx) {
                    if ib.draft_vi.trim().is_empty() {
                        ib.draft_vi = cleaned.to_string();
                        ib.ai_filled = true;
                        return true;
                    }
                }
            }
            AssistantAiBlock::Templates => {
                if let Some(t) = self.assistant_scan.templates.get_mut(idx) {
                    if t.draft_vi.trim().is_empty() {
                        t.draft_vi = cleaned.to_string();
                        t.ai_filled = true;
                        return true;
                    }
                }
            }
            AssistantAiBlock::AutoRules => {
                if let Some(ar) = self.assistant_scan.auto_rules.get_mut(idx) {
                    if ar.draft_vi.trim().is_empty() {
                        ar.draft_vi = cleaned.to_string();
                        ar.ai_filled = true;
                        return true;
                    }
                }
            }
            AssistantAiBlock::Refs => {
                if let Some(r) = self.assistant_scan.refs.get_mut(idx) {
                    if r.draft_vi.trim().is_empty() {
                        r.draft_vi = cleaned.to_string();
                        r.ai_filled = true;
                        return true;
                    }
                }
            }
            AssistantAiBlock::Prose => {
                if let Some(p) = self.assistant_scan.prose.get_mut(idx) {
                    if p.draft_vi.trim().is_empty() {
                        p.draft_vi = cleaned.to_string();
                        p.ai_filled = true;
                        return true;
                    }
                }
            }
        }
        false
    }

    fn spawn_assistant_ai_chunk(
        &self,
        block: AssistantAiBlock,
        chunk_idx: usize,
        total_chunks: usize,
    ) -> Task<Message> {
        let start = chunk_idx * BULK_AI_CHUNK_SIZE;
        let end = (start + BULK_AI_CHUNK_SIZE).min(self.asst_ai_queue.len());
        let slice = &self.asst_ai_queue[start..end];
        let batch_indices: Vec<usize> = slice.iter().map(|(i, _)| *i).collect();
        let sources: Vec<String> = slice.iter().map(|(_, s)| s.clone()).collect();
        let combined = sources.join("\n");
        let game = self
            .active_tab()
            .map(|t| t.game.clone())
            .unwrap_or_else(|| "hsr".to_string());
        let hints = self.collect_ai_glossary_hints(&combined, &game);
        let cfg = Self::build_ai_request_config(&self.settings);
        let mode = Self::assistant_ai_mode(block);

        Task::perform(
            async move { translate_strings_batch(&cfg, mode, &sources, &hints).await },
            move |res| Message::AssistantAiChunkFinished {
                block,
                chunk_idx,
                total_chunks,
                batch_indices,
                is_single_row: false,
                res,
            },
        )
    }

    fn build_ai_request_config(cfg: &AppSettingsConfig) -> AiRequestConfig {
        AiRequestConfig {
            provider_id: cfg.ai_provider.clone(),
            base_url: cfg.ai_base_url.clone(),
            model: cfg.ai_model.clone(),
            api_key: cfg.ai_api_key.clone(),
            system_prompt: cfg.ai_system_prompt.clone(),
        }
    }

    fn collect_ai_glossary_hints(&self, text_sample: &str, game_id: &str) -> Vec<(String, String)> {
        let low = text_sample.to_lowercase();
        let mut hints: Vec<(String, String)> = Vec::new();
        let mut seen = std::collections::HashSet::new();

        // 1. Assistant wikilink drafts already matched on this article
        for w in &self.assistant_scan.wikilinks {
            if !w.draft_vi.trim().is_empty() && low.contains(&w.target.to_lowercase()) {
                let k = w.target.to_lowercase();
                if seen.insert(k) {
                    hints.push((w.target.clone(), w.draft_vi.clone()));
                }
            }
        }
        // 2. Priority Glossary matches (cached in memory — zero disk I/O per AI request)
        for (en, vi) in self.glossary_cache.flat() {
            if hints.len() >= 40 {
                break;
            }
            let k = en.to_lowercase();
            if k.len() >= 2 && low.contains(&k) && seen.insert(k) {
                hints.push((en.clone(), vi.clone()));
            }
        }
        // 3. Exact TextMap DB hit for the snippet itself if short
        if hints.len() < 40 && text_sample.len() <= 120 {
            let db = DatabaseService::new(&self.project_root);
            if let Some(vi) = db.get_translation_by_source_text(Some(game_id), text_sample, "en_to_vi") {
                let k = text_sample.to_lowercase();
                if seen.insert(k) {
                    hints.push((text_sample.to_string(), vi));
                }
            }
        }
        hints.truncate(40);
        hints
    }

    fn spawn_bulk_ai_chunk(&self, chunk_idx: usize, total_chunks: usize) -> Task<Message> {
        let start_offset = chunk_idx * BULK_AI_CHUNK_SIZE;
        let end_offset = (start_offset + BULK_AI_CHUNK_SIZE).min(self.assistant_scan.prose.len());
        let chunk: Vec<_> = self.assistant_scan.prose[start_offset..end_offset].to_vec();
        let chunk_len = chunk.len();
        let combined: String = chunk.iter().map(|p| p.source_text.as_str()).collect::<Vec<_>>().join("\n");
        let game = self
            .active_tab()
            .map(|t| t.game.clone())
            .unwrap_or_else(|| "hsr".to_string());
        let hints = self.collect_ai_glossary_hints(&combined, &game);
        let cfg = Self::build_ai_request_config(&self.settings);

        Task::perform(
            async move { translate_prose_batch(&cfg, &chunk, &hints).await },
            move |res| Message::BulkAiChunkFinished {
                chunk_idx,
                total_chunks,
                start_offset,
                chunk_len,
                res,
            },
        )
    }

    fn finish_bulk_ai_apply(&mut self, cancelled: bool) {
        let filled_s = self.bulk_ai_filled.to_string();
        let total_s = self.bulk_ai_total.to_string();
        let skipped_s = self.bulk_ai_skipped.to_string();
        if self.settings.ai_direct_overwrite && self.bulk_ai_filled > 0 {
            let scan_prose = self.assistant_scan.prose.clone();
            if let Some(tab) = self.active_tab_mut() {
                let before = tab.content.text();
                let after = apply_prose(&before, &scan_prose);
                if after != before {
                    tab.push_undo_snapshot(before);
                    tab.set_text_and_refresh(&after);
                    tab.dirty = true;
                }
            }
            self.save_session();
            self.show_toast(
                true,
                strings::fmt(
                    strings::lookup::BULK_AI_DIRECT_DONE,
                    &[("filled", &filled_s), ("total", &total_s)],
                ),
            );
            return;
        }
        if cancelled {
            self.show_toast(
                false,
                strings::fmt(
                    strings::lookup::BULK_AI_CANCELLED,
                    &[("filled", &filled_s), ("total", &total_s)],
                ),
            );
        } else {
            self.show_toast(
                true,
                strings::fmt(
                    strings::lookup::BULK_AI_DONE,
                    &[
                        ("filled", &filled_s),
                        ("total", &total_s),
                        ("skipped", &skipped_s),
                    ],
                ),
            );
        }
    }

    fn replace_editor_selection_with(&mut self, source: &str, replacement: &str) {
        if let Some(tab) = self.active_tab_mut() {
            let before = tab.content.text();
            if before.contains(source) {
                tab.push_undo_snapshot(before.clone());
                let after = before.replacen(source, replacement, 1);
                tab.set_text_and_refresh(&after);
                tab.dirty = true;
            }
        }
        self.save_session();
    }

    fn view_ai_selection_modal<'a>(
        &self,
        p: Palette,
        modal: &'a AiSelectionModal,
        spinner_angle: f32,
        reduced: bool,
        pulse_alpha: f32,
    ) -> Element<'a, Message> {
        let title = match modal.mode {
            SelectionAiMode::Translate => st::AI_MODAL_TITLE_TRANSLATE,
            SelectionAiMode::Polish => st::AI_MODAL_TITLE_POLISH,
        };
        let mut body = column![
            row![
                Icon::Sparkles.view(18.0, p.accent),
                text(title)
                    .font(theme::FONT_BOLD)
                    .size(theme::TEXT_MODAL_TITLE)
                    .color(p.text_primary),
                space::horizontal(),
                button(Icon::Close.view(16.0, p.text_secondary))
                    .padding(6)
                    .on_press(Message::AiSelectionModalClose)
                    .style(theme::ghost_btn(p, false)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(12);

        if modal.loading {
            body = body.push(
                container(
                    row![
                        spinner(16.0, p.accent, spinner_angle, reduced, pulse_alpha),
                        text(st::AI_MODAL_LOADING)
                            .size(theme::TEXT_CONTROL)
                            .color(p.text_secondary),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([16, 14])
                .width(Fill)
                .style(theme::subpanel_style(p)),
            );
        } else if let Some(ref res) = modal.result {
            match res {
                Ok(output) => {
                    body = body.push(
                        container(
                            iced::widget::scrollable(
                                text(output.as_str())
                                    .size(theme::TEXT_BODY)
                                    .color(p.text_primary)
                                    .wrapping(text::Wrapping::WordOrGlyph),
                            )
                            .width(Fill)
                            .direction(theme::thin_v_scroll())
                            .style(theme::thin_scrollable(p)),
                        )
                        .max_height(260.0)
                        .padding([12, 14])
                        .width(Fill)
                        .style(theme::subpanel_style(p)),
                    );
                    body = body.push(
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
                    );
                }
                Err(err) => {
                    body = body.push(
                        container(
                            row![
                                Icon::Alert.view(15.0, p.danger),
                                text(err.as_str())
                                    .size(theme::TEXT_CONTROL)
                                    .color(p.danger),
                            ]
                            .spacing(8),
                        )
                        .padding([12, 14])
                        .width(Fill)
                        .style(theme::pill_badge_style(p.danger_soft, p.danger, p.danger)),
                    );
                }
            }
        }

        let has_ok = matches!(modal.result, Some(Ok(_)));
        let mut footer = row![space::horizontal()].spacing(8);
        footer = footer.push(
            button(text(sc::CLOSE).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                .padding([8, 14])
                .on_press(Message::AiSelectionModalClose)
                .style(theme::subtle_btn(p)),
        );
        if has_ok {
            footer = footer.push(
                button(text(st::AI_MODAL_BTN_COPY).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                    .padding([8, 14])
                    .on_press(Message::AiSelectionModalCopy)
                    .style(theme::subtle_btn(p)),
            );
            footer = footer.push(
                button(text(st::AI_MODAL_BTN_REPLACE).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL))
                    .padding([8, 16])
                    .on_press(Message::AiSelectionModalReplace)
                    .style(theme::primary_btn(p)),
            );
        }
        body = body.push(footer);

        let dialog = container(body)
            .width(Length::Fixed(540.0))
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

    fn view_editor_context_menu<'a>(&self, p: Palette, pos: Point) -> Element<'a, Message> {
        let menu_w = 246.0_f32;
        let min_visible_h = 120.0_f32;
        let edge_pad = 12.0_f32;
        let scale = self.ui_scale.max(0.5);
        let view_w = self.last_physical_size.width / scale;
        let view_h = self.last_physical_size.height / scale;
        let max_x = (view_w - menu_w - edge_pad).max(8.0);
        let left = (pos.x + 2.0).clamp(8.0, max_x);
        let max_top = (view_h - min_visible_h - edge_pad).max(8.0);
        let top = (pos.y + 2.0).clamp(8.0, max_top);
        let avail_h = (view_h - top - edge_pad).max(80.0);

        let mi = |icon: Icon, label: &'static str, shortcut: &'static str, msg: Message| {
            button(
                row![
                    icon.view(14.0, p.text_secondary),
                    text(label).size(theme::TEXT_CONTROL).color(p.text_primary),
                    space::horizontal(),
                    text(shortcut).size(theme::TEXT_META).color(p.text_muted),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding([6, 12])
            .on_press(msg)
            .style(theme::ghost_btn(p, false))
        };
        let sep = || {
            container(space::vertical().height(1))
                .width(Fill)
                .padding([3, 8])
                .style(theme::divider_style(p))
        };

        let items = column![
            mi(Icon::Undo, st::RIBBON_UNDO, "Ctrl+Z", Message::Translate(TranslateMsg::Undo)),
            mi(Icon::Redo, st::RIBBON_REDO, "Ctrl+Y", Message::Translate(TranslateMsg::Redo)),
            sep(),
            mi(Icon::Scissors, st::RIBBON_CUT, "Ctrl+X", Message::Translate(TranslateMsg::CutSelection)),
            mi(Icon::Copy, st::RIBBON_COPY, "Ctrl+C", Message::Translate(TranslateMsg::CopySelection)),
            mi(Icon::Clipboard, st::RIBBON_PASTE, "Ctrl+V", Message::Translate(TranslateMsg::PasteClipboard)),
            mi(Icon::Trash, st::RIBBON_DELETE, "Del", Message::Translate(TranslateMsg::DeleteSelection)),
            sep(),
            mi(Icon::ExternalLink, st::CTX_WIKILINK, "Ctrl+K", Message::Translate(TranslateMsg::WrapSelection(WrapKind::Wikilink))),
            mi(Icon::List, st::CTX_PIPELINK, "Ctrl+Shift+K", Message::Translate(TranslateMsg::WrapSelection(WrapKind::PipeLink))),
            mi(Icon::Edit, st::RIBBON_BOLD, "Ctrl+B", Message::Translate(TranslateMsg::WrapSelection(WrapKind::Bold))),
            mi(Icon::Edit, st::RIBBON_ITALIC, "Ctrl+I", Message::Translate(TranslateMsg::WrapSelection(WrapKind::Italic))),
            sep(),
            mi(Icon::Check, st::CTX_SELECT_ALL, "Ctrl+A", Message::Translate(TranslateMsg::SelectAllEditor)),
            mi(Icon::Search, st::CTX_LOOKUP_DB, "", Message::Translate(TranslateMsg::LookupSelectedInDb)),
            sep(),
            mi(Icon::Sparkles, st::CTX_AI_TRANSLATE, "", Message::Translate(TranslateMsg::AiSelectionAction(SelectionAiMode::Translate))),
            mi(Icon::Sparkles, st::CTX_AI_POLISH, "", Message::Translate(TranslateMsg::AiSelectionAction(SelectionAiMode::Polish))),
        ]
        .spacing(1);

        let card = container(
            iced::widget::scrollable(items)
                .width(Fill)
                .height(Length::Shrink)
                .direction(theme::thin_v_scroll())
                .style(theme::thin_scrollable(p)),
        )
        .width(Length::Fixed(menu_w))
        .max_height(avail_h)
        .padding([5, 4])
        .style(theme::modal_style(p));

        let dismiss = mouse_area(container(space::horizontal()).width(Fill).height(Fill))
            .on_press(Message::Translate(TranslateMsg::CloseContextMenu))
            .on_right_press(Message::Translate(TranslateMsg::CloseContextMenu));

        let positioned = container(opaque(card))
            .padding(iced::Padding {
                top,
                right: 0.0,
                bottom: 0.0,
                left,
            })
            .width(Fill)
            .height(Fill);

        stack![dismiss, positioned].width(Fill).height(Fill).into()
    }

    fn view_toast_pill<'a>(&self, p: Palette, ok: bool, msg: &'a str) -> Element<'a, Message> {
        let anim = self.motion.toast;
        let reduced = self.motion.reduced;
        let pf = p.with_alpha(anim.alpha());
        let (fg, bg, icon) = if ok {
            (pf.success, pf.success_soft, Icon::Check)
        } else {
            (pf.danger, pf.danger_soft, Icon::Alert)
        };

        let card = container(
            row![
                container(icon.view(13.0, fg))
                    .padding(5)
                    .style(theme::pill_badge_style(bg, fg, fg)),
                container(
                    text(msg)
                        .size(theme::TEXT_CONTROL)
                        .color(pf.text_primary)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .width(Fill),
                )
                .width(Fill)
                .clip(true),
                button(Icon::Close.view(13.0, pf.text_muted))
                    .padding([4, 5])
                    .on_press(Message::DismissToast)
                    .style(theme::ghost_btn(pf, false)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([10, 12])
        .width(Length::Fixed(360.0))
        .clip(true)
        .style(theme::modal_style(pf));

        let animated: Element<'a, Message> = MotionBox::new(card)
            .scale(anim.scale(reduced))
            .offset(0.0, anim.offset_y(-10.0, reduced))
            .into();

        container(opaque(animated))
            .width(Fill)
            .height(Fill)
            .padding(iced::Padding {
                top: 52.0,
                right: 16.0,
                bottom: 0.0,
                left: 0.0,
            })
            .align_x(Alignment::End)
            .align_y(Alignment::Start)
            .into()
    }

    fn view_notifications_panel(&self, p: Palette) -> Element<'_, Message> {
        let anim = self.motion.notif;
        let reduced = self.motion.reduced;
        let p_fade = p.with_alpha(anim.alpha());
        let mut header = row![
            Icon::Bell.view(16.0, p_fade.accent),
            text(sn::PANEL_TITLE)
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_SECTION_TITLE)
                .color(p_fade.text_primary),
            space::horizontal(),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if !self.notifications.is_empty() {
            header = header.push(
                button(
                    text(sn::BTN_CLEAR_ALL)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_META)
                        .color(p_fade.text_secondary),
                )
                .padding([4, 8])
                .on_press(Message::ClearNotifications)
                .style(theme::ghost_btn(p_fade, false)),
            );
        }
        header = header.push(
            button(Icon::Close.view(14.0, p_fade.text_secondary))
                .padding([4, 6])
                .on_press(Message::CloseNotifications)
                .style(theme::ghost_btn(p_fade, false)),
        );

        let body: Element<'_, Message> = if self.notifications.is_empty() {
            container(
                text(sn::EMPTY)
                    .size(theme::TEXT_BODY)
                    .color(p_fade.text_secondary),
            )
            .padding([24, 12])
            .width(Fill)
            .align_x(Alignment::Center)
            .into()
        } else {
            let clear_ease = if self.motion.notif_clearing {
                self.motion.notif_clear.value.clamp(0.0, 1.0)
            } else {
                1.0
            };
            let p_item = p_fade.with_alpha(clear_ease);
            let mut list = column![].spacing(6);
            for item in &self.notifications {
                let (fg, bg, icon) = if item.ok {
                    (p_item.success, p_item.success_soft, Icon::Check)
                } else {
                    (p_item.danger, p_item.danger_soft, Icon::Alert)
                };
                let _ = item.id;
                let row_card = container(
                    row![
                        container(icon.view(13.0, fg))
                            .padding(5)
                            .style(theme::pill_badge_style(bg, fg, fg)),
                        column![
                            text(&item.message)
                                .size(theme::TEXT_BODY)
                                .color(p_item.text_primary)
                                .wrapping(text::Wrapping::WordOrGlyph)
                                .width(Fill),
                            text(&item.time_str)
                                .size(theme::TEXT_META)
                                .color(p_item.text_muted),
                        ]
                        .spacing(2)
                        .width(Fill),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Start),
                )
                .padding([8, 10])
                .width(Fill)
                .clip(true)
                .style(theme::subpanel_style(p_item));

                let item_el: Element<'_, Message> = if !reduced && clear_ease < 0.998 {
                    MotionBox::new(row_card)
                        .offset((1.0 - clear_ease) * 24.0, 0.0)
                        .into()
                } else {
                    row_card.into()
                };
                list = list.push(item_el);
            }
            iced::widget::scrollable(list)
                .height(Length::Shrink)
                .style(theme::thin_scrollable(p_fade))
                .into()
        };

        let panel = container(column![header, body].spacing(10))
            .padding([12, 14])
            .width(Length::Fixed(370.0))
            .max_height(380.0)
            .style(theme::modal_style(p_fade));

        let animated_panel: Element<'_, Message> = MotionBox::new(panel)
            .scale(anim.scale(reduced))
            .offset(0.0, anim.offset_y(-12.0, reduced))
            .into();

        let backdrop = mouse_area(space::horizontal().width(Fill).height(Fill))
            .on_press(Message::CloseNotifications);

        let positioned = container(opaque(animated_panel))
            .width(Fill)
            .height(Fill)
            .padding(iced::Padding {
                top: 46.0,
                right: 16.0,
                bottom: 0.0,
                left: 0.0,
            })
            .align_x(Alignment::End)
            .align_y(Alignment::Start);

        opaque(stack![backdrop, positioned].width(Fill).height(Fill)).into()
    }

    fn view_titlebar(&self, p: Palette) -> Element<'_, Message> {
        let logo = image(self.app_logo.clone())
            .width(Length::Fixed(16.0))
            .height(Length::Fixed(16.0));

        let brand = row![
            logo,
            text(sa::NAME)
                .font(theme::FONT_BOLD)
                .size(15.5)
                .color(p.text_primary),
            container(
                text(sa::VERSION_BADGE)
                    .font(theme::FONT_SEMIBOLD)
                    .size(12)
                    .color(p.text_secondary),
            )
            .padding([2, 8])
            .style(theme::pill_badge_style(p.bg_elevated, p.border_strong, p.text_secondary)),
        ]
        .spacing(9)
        .align_y(Alignment::Center);

        let nav_row = row![
            theme::with_tooltip(
                button(
                    container(Icon::Home.view(
                        17.0,
                        if self.screen == Screen::Home {
                            p.accent
                        } else {
                            p.text_secondary
                        },
                    ))
                    .width(Fill)
                    .align_x(Alignment::Center),
                )
                .width(FillPortion(1))
                .padding([6, 0])
                .on_press(Message::SwitchScreen(Screen::Home))
                .style(theme::pill_tab_btn(p, self.screen == Screen::Home)),
                stip::NAV_HOME,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
            theme::with_tooltip(
                button(
                    container(Icon::Translate.view(
                        17.0,
                        if self.screen == Screen::Translate {
                            p.accent
                        } else {
                            p.text_secondary
                        },
                    ))
                    .width(Fill)
                    .align_x(Alignment::Center),
                )
                .width(FillPortion(1))
                .padding([6, 0])
                .on_press(Message::SwitchScreen(Screen::Translate))
                .style(theme::pill_tab_btn(p, self.screen == Screen::Translate)),
                stip::NAV_TRANSLATE,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
        ]
        .width(Length::Fixed(116.0))
        .align_y(Alignment::Center);

        let nav_pills = container(sliding_pill_bar(
            p,
            2,
            self.motion.nav_pill.value,
            7.0,
            nav_row,
        ))
        .width(Length::Fixed(116.0))
        .height(Length::Fixed(34.0));

        let cmd_trigger = button(
            row![
                Icon::Search.view(15.0, p.text_secondary),
                text(sa::CMD_QUICK_TRIGGER).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.text_secondary),
                container(text("/").font(theme::FONT_MEDIUM).size(12).color(p.text_secondary))
                    .padding([2, 6])
                    .style(theme::pill_badge_style(p.bg_surface, p.border_strong, p.text_secondary)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([5, 11])
        .on_press(Message::TogglePalette)
        .style(theme::subtle_btn(p));

        let drag_left = mouse_area(
            container(brand)
                .padding([0, 16])
                .height(Fill)
                .align_y(Alignment::Center),
        )
        .on_press(Message::DragWindow);
        let drag_spacer_l =
            mouse_area(space::horizontal().height(Fill)).on_press(Message::DragWindow);
        let drag_spacer_r =
            mouse_area(space::horizontal().height(Fill)).on_press(Message::DragWindow);

        if self.screen == Screen::Onboarding
            || (self.screen == Screen::Guides && self.guides.return_screen == Screen::Onboarding)
        {
            let min_win_controls = row![
                button(
                    container(
                        container(space::horizontal())
                            .width(Length::Fixed(12.0))
                            .height(Length::Fixed(1.8))
                            .style(move |_| container::Style {
                                background: Some(p.text_secondary.into()),
                                border: iced::Border {
                                    radius: 1.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                    )
                    .width(Length::Fixed(14.0))
                    .height(Length::Fixed(14.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
                )
                .padding([7, 10])
                .on_press(Message::MinimizeWindow)
                .style(theme::win_ctrl_btn(p, false)),
                button(Icon::Maximize.view(13.5, p.text_secondary))
                    .padding([7, 10])
                    .on_press(Message::ToggleMaximizeWindow)
                    .style(theme::win_ctrl_btn(p, false)),
                button(Icon::Close.view(14.5, p.text_secondary))
                    .padding([7, 11])
                    .on_press(Message::CloseWindow)
                    .style(theme::win_ctrl_btn(p, true)),
            ]
            .spacing(4)
            .align_y(Alignment::Center);

            return container(
                row![
                    drag_left,
                    drag_spacer_l,
                    container(min_win_controls).padding([0, 10]),
                ]
                .height(Fill)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .height(Length::Fixed(46.0))
            .style(theme::chrome_bar_style(p))
            .into();
        }

        let unread_count = self.notifications.iter().filter(|n| !n.read).count();
        let bell_rot = if self.motion.reduced {
            0.0
        } else {
            (self.motion.bell_shake.value * 0.20).clamp(-0.35, 0.35)
        };
        let bell_icon = Icon::Bell
            .view(
                16.0,
                if self.notif_panel_open {
                    p.accent
                } else if unread_count > 0 {
                    p.text_primary
                } else {
                    p.text_secondary
                },
            )
            .rotation(Radians(bell_rot));

        let bell_btn_content: Element<'_, Message> = if unread_count > 0 {
            let badge = container(
                text(unread_count.min(99).to_string())
                    .font(theme::FONT_BOLD)
                    .size(theme::TEXT_META)
                    .color(p.on_accent()),
            )
            .padding([1, 5])
            .style(theme::pill_badge_style(p.accent, p.accent, p.on_accent()));
            let badge_el: Element<'_, Message> = if self.motion.reduced {
                badge.into()
            } else {
                MotionBox::new(badge)
                    .scale(self.motion.bell_badge.value.clamp(0.75, 1.38))
                    .into()
            };
            row![bell_icon, badge_el]
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
        } else {
            bell_icon.into()
        };

        let theme_rot = if self.motion.reduced {
            0.0
        } else {
            self.motion.theme_icon_rot.value
        };
        let theme_icon = match self.app_theme {
            AppTheme::Dark => Icon::Sun.view(16.0, p.text_secondary).rotation(Radians(theme_rot)),
            AppTheme::Light => Icon::Moon.view(16.0, p.text_secondary).rotation(Radians(theme_rot)),
        };

        let win_controls = row![
            cmd_trigger,
            container(space::vertical().height(18))
                .width(Length::Fixed(1.0))
                .style(theme::divider_style(p)),
            theme::with_tooltip(
                button(bell_btn_content)
                    .padding([7, 8])
                    .on_press(Message::ToggleNotifications)
                    .style(theme::win_ctrl_btn(p, false)),
                stip::NOTIFICATIONS,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
            theme::with_tooltip(
                button(Icon::Book.view(
                    16.0,
                    if self.screen == Screen::Guides {
                        p.accent
                    } else {
                        p.text_secondary
                    },
                ))
                .padding([7, 8])
                .on_press(Message::ToggleGuides)
                .style(theme::win_ctrl_btn(p, false)),
                stip::GUIDES,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
            theme::with_tooltip(
                button(theme_icon)
                    .padding([7, 8])
                    .on_press(Message::ToggleTheme)
                    .style(theme::win_ctrl_btn(p, false)),
                stip::THEME_TOGGLE,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
            theme::with_tooltip(
                button(Icon::Settings.view(16.0, if self.settings_open { p.accent } else { p.text_secondary }))
                    .padding([7, 8])
                    .on_press(Message::OpenSettings(SettingsTab::System))
                    .style(theme::win_ctrl_btn(p, false)),
                stip::SETTINGS,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
            container(space::vertical().height(18))
                .width(Length::Fixed(1.0))
                .style(theme::divider_style(p)),
            theme::with_tooltip(
                button(
                    container(
                        container(space::horizontal())
                            .width(Length::Fixed(12.0))
                            .height(Length::Fixed(1.8))
                            .style(move |_| container::Style {
                                background: Some(p.text_secondary.into()),
                                border: iced::Border {
                                    radius: 1.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                    )
                    .width(Length::Fixed(14.0))
                    .height(Length::Fixed(14.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
                )
                .padding([7, 10])
                .on_press(Message::MinimizeWindow)
                .style(theme::win_ctrl_btn(p, false)),
                stip::MINIMIZE,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
            theme::with_tooltip(
                button(Icon::Maximize.view(13.5, p.text_secondary))
                    .padding([7, 10])
                    .on_press(Message::ToggleMaximizeWindow)
                    .style(theme::win_ctrl_btn(p, false)),
                stip::MAXIMIZE,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
            theme::with_tooltip(
                button(Icon::Close.view(14.5, p.text_secondary))
                    .padding([7, 11])
                    .on_press(Message::CloseWindow)
                    .style(theme::win_ctrl_btn(p, true)),
                stip::CLOSE_APP,
                iced::widget::tooltip::Position::Bottom,
                p,
            ),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        container(
            row![
                row![drag_left, drag_spacer_l]
                    .width(iced::FillPortion(1))
                    .height(Fill)
                    .align_y(Alignment::Center),
                nav_pills,
                row![drag_spacer_r, container(win_controls).padding([0, 10])]
                    .width(iced::FillPortion(1))
                    .height(Fill)
                    .align_y(Alignment::Center),
            ]
            .height(Fill)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .height(Length::Fixed(46.0))
        .style(theme::chrome_bar_style(p))
        .into()
    }

    fn begin_download_game(&mut self, gid: String) -> Task<Message> {
        if self.download_cancels.contains_key(&gid)
            || self.deleting_game.as_ref().is_some_and(|d| d.game_id == gid)
        {
            return Task::none();
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.download_cancels.insert(gid.clone(), cancel.clone());
        if let Some(card) = self.games.iter_mut().find(|g| g.game_id == gid) {
            card.downloading = true;
            card.dl_closing = false;
            card.progress_pct = 2;
            card.progress_spring.snap(0.0);
            card.progress_spring.set_target(2.0);
            card.dl_spring.snap(0.0);
            card.dl_spring.set_target_with(
                1.0,
                if self.motion.reduced {
                    SpringConfig::REDUCED_FADE
                } else {
                    SpringConfig::PANEL
                },
            );
            card.progress_msg = sh::DOWNLOADING_CONNECTING.into();
            self.motion.wake();
        }
        let root = self.project_root.clone();
        let gid_clone = gid.clone();
        let gid_done = gid.clone();
        Task::sip(
            download_sipper(root, gid_clone, cancel),
            move |DownloadProgress::Tick { pct, msg }| {
                Message::DownloadTick(gid.clone(), pct, msg)
            },
            move |res| Message::DownloadFinished(gid_done.clone(), res),
        )
    }

    fn view_confirm_modal<'a>(
        &self,
        p: Palette,
        action: &'a ConfirmAction,
        anim: ModalAnim,
        reduced: bool,
        spinner_angle: f32,
        pulse_alpha: f32,
    ) -> Element<'a, Message> {
        let p = p.with_alpha(anim.alpha());

        if let (ConfirmAction::DeleteGame(gid), Some(del)) = (action, self.deleting_game.as_ref()) {
            let gup = gid.to_uppercase();
            let display_pct = del.progress_spring.value.clamp(0.0, 100.0);
            let title = strings::fmt(scf::DELETE_GAME_DELETING_TITLE, &[("game", &gup)]);
            let dialog = container(
                column![
                    row![
                        spinner(19.0, p.danger, spinner_angle, reduced, pulse_alpha),
                        text(title)
                            .font(theme::FONT_BOLD)
                            .size(theme::TEXT_MODAL_TITLE)
                            .color(p.text_primary)
                            .wrapping(text::Wrapping::WordOrGlyph)
                            .width(Fill),
                        text(format!("{}%", display_pct.round() as i32))
                            .font(theme::FONT_CODE)
                            .size(theme::TEXT_CONTROL)
                            .color(p.danger),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    progress_bar(0.0..=100.0, display_pct).girth(6.0),
                    text(del.msg.clone())
                        .size(theme::TEXT_META)
                        .color(p.text_secondary)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .width(Fill),
                ]
                .spacing(14),
            )
            .width(Length::Fixed(480.0))
            .padding([20, 22])
            .style(theme::modal_style(p));

            let animated_dialog: Element<'a, Message> = MotionBox::new(dialog)
                .scale(anim.scale(reduced))
                .offset(0.0, anim.offset_y(12.0, reduced))
                .into();

            return container(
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
            .into();
        }

        let (title, body, confirm_label, is_download) = match action {
            ConfirmAction::DownloadGame(gid) => {
                let name = self
                    .games
                    .iter()
                    .find(|g| g.game_id == gid)
                    .map(|g| g.display_name)
                    .unwrap_or(gid.as_str());
                (
                    strings::fmt(scf::DOWNLOAD_GAME_TITLE, &[("game", name)]),
                    scf::DOWNLOAD_GAME_BODY.to_string(),
                    scf::DOWNLOAD_GAME_BTN,
                    true,
                )
            }
            ConfirmAction::DeleteGame(gid) => {
                let gup = gid.to_uppercase();
                (
                    strings::fmt(scf::DELETE_GAME_TITLE, &[("game", &gup)]),
                    scf::DELETE_GAME_BODY.to_string(),
                    scf::DELETE_GAME_BTN,
                    false,
                )
            }
            ConfirmAction::DeleteFile { name, .. } => (
                strings::fmt(scf::DELETE_FILE_TITLE, &[("name", name)]),
                scf::DELETE_FILE_BODY.to_string(),
                scf::DELETE_FILE_BTN,
                false,
            ),
            ConfirmAction::CloseDirtyTab { title, .. } => (
                strings::fmt(scf::CLOSE_DIRTY_TAB_TITLE, &[("title", title)]),
                scf::CLOSE_DIRTY_TAB_BODY.to_string(),
                scf::CLOSE_DIRTY_TAB_BTN,
                false,
            ),
            ConfirmAction::CloseAppUnsaved { titles } => {
                let cnt = titles.len().to_string();
                (
                    strings::fmt(scf::CLOSE_APP_TITLE, &[("count", &cnt)]),
                    scf::CLOSE_APP_BODY.to_string(),
                    scf::CLOSE_APP_BTN_DISCARD_EXIT,
                    false,
                )
            }
            ConfirmAction::ExistingViArticle {
                title_vi,
                base_timestamp,
                ..
            } => {
                let ts = base_timestamp
                    .as_deref()
                    .unwrap_or(scf::EXISTING_VI_UNKNOWN_TS);
                (
                    scf::EXISTING_VI_TITLE.to_string(),
                    strings::fmt(scf::EXISTING_VI_BODY, &[("title", title_vi), ("ts", ts)]),
                    scf::EXISTING_VI_BTN_LOAD_VI,
                    true,
                )
            }
        };

        let header_icon = if is_download {
            Icon::Download.view(19.0, p.accent)
        } else {
            Icon::Alert.view(19.0, p.danger)
        };

        let mut body_col = column![
            row![
                header_icon,
                text(title)
                    .font(theme::FONT_BOLD)
                    .size(theme::TEXT_MODAL_TITLE)
                    .color(p.text_primary)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Fill),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
            text(body)
                .size(theme::TEXT_BODY)
                .color(p.text_secondary)
                .wrapping(text::Wrapping::WordOrGlyph)
                .width(Fill),
        ]
        .spacing(14);

        if let ConfirmAction::DownloadGame(gid) = action {
            let size_banner: Element<'a, Message> = if self.download_size_checking {
                container(
                    row![
                        spinner(15.0, p.accent, spinner_angle, reduced, pulse_alpha),
                        text(scf::DOWNLOAD_GAME_SIZE_LOADING)
                            .size(theme::TEXT_META)
                            .color(p.text_secondary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(Fill)
                .padding([10, 14])
                .style(theme::pill_badge_style(p.bg_elevated, p.border, p.text_secondary))
                .into()
            } else if let Some((res_gid, res)) = self.download_size_result.as_ref() {
                if res_gid == gid {
                    match res {
                        Ok(info) => {
                            let sz = format_bytes(info.total_bytes);
                            let msg = if info.known_files >= info.file_count {
                                let cnt = info.file_count.to_string();
                                strings::fmt(
                                    scf::DOWNLOAD_GAME_SIZE_READY,
                                    &[("size", &sz), ("count", &cnt)],
                                )
                            } else {
                                let known = info.known_files.to_string();
                                let total = info.file_count.to_string();
                                strings::fmt(
                                    scf::DOWNLOAD_GAME_SIZE_PARTIAL,
                                    &[("size", &sz), ("known", &known), ("total", &total)],
                                )
                            };
                            container(
                                row![
                                    Icon::Database.view(15.0, p.accent),
                                    text(msg)
                                        .font(theme::FONT_SEMIBOLD)
                                        .size(theme::TEXT_META)
                                        .color(p.accent),
                                ]
                                .spacing(8)
                                .align_y(Alignment::Center),
                            )
                            .width(Fill)
                            .padding([10, 14])
                            .style(theme::pill_badge_style(p.accent_soft, p.accent, p.accent))
                            .into()
                        }
                        Err(err) => container(
                            row![
                                Icon::Alert.view(15.0, p.warning),
                                text(err.clone())
                                    .size(theme::TEXT_META)
                                    .color(p.warning),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        )
                        .width(Fill)
                        .padding([10, 14])
                        .style(theme::pill_badge_style(p.warning_soft, p.warning, p.warning))
                        .into(),
                    }
                } else {
                    space::vertical().height(0).into()
                }
            } else {
                space::vertical().height(0).into()
            };
            body_col = body_col.push(size_banner);
        }

        if let ConfirmAction::CloseAppUnsaved { titles } = action {
            const MAX_SHOW: usize = 5;
            let mut list_col = column![].spacing(4);
            for t in titles.iter().take(MAX_SHOW) {
                list_col = list_col.push(
                    row![
                        Icon::File.view(13.5, p.text_muted),
                        text(t.as_str())
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_META)
                            .color(p.text_primary)
                            .wrapping(text::Wrapping::WordOrGlyph)
                            .width(Fill),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                );
            }
            if titles.len() > MAX_SHOW {
                let more = (titles.len() - MAX_SHOW).to_string();
                list_col = list_col.push(
                    text(strings::fmt(scf::CLOSE_APP_MORE, &[("count", &more)]))
                        .size(theme::TEXT_META)
                        .color(p.text_muted),
                );
            }
            body_col = body_col.push(
                container(list_col)
                    .width(Fill)
                    .padding([10, 12])
                    .style(theme::subpanel_style(p)),
            );
        }

        let confirm_btn = button(
            text(confirm_label)
                .font(theme::FONT_SEMIBOLD)
                .size(theme::TEXT_CONTROL),
        )
        .padding([8, 16])
        .on_press(Message::ConfirmDialogAccept);
        let confirm_btn = if is_download {
            confirm_btn.style(theme::primary_btn(p))
        } else {
            confirm_btn.style(theme::danger_btn(p))
        };

        let cancel_label = if matches!(action, ConfirmAction::ExistingViArticle { .. }) {
            scf::EXISTING_VI_BTN_KEEP_EN
        } else {
            sc::CANCEL
        };
        let mut btn_row = row![
            space::horizontal(),
            button(text(cancel_label).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                .padding([8, 15])
                .on_press(Message::ConfirmDialogCancel)
                .style(theme::subtle_btn(p)),
            confirm_btn,
        ]
        .spacing(8);

        if matches!(action, ConfirmAction::CloseAppUnsaved { .. }) {
            btn_row = btn_row.push(
                button(
                    text(scf::CLOSE_APP_BTN_SAVE_EXIT)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                )
                .padding([8, 16])
                .on_press(Message::ConfirmDialogSaveAllAndExit)
                .style(theme::primary_btn(p)),
            );
        }

        let dialog = container(body_col.push(btn_row))
        .width(Length::Fixed(480.0))
        .padding([20, 22])
        .style(theme::modal_style(p));

        let animated_dialog: Element<'a, Message> = MotionBox::new(dialog)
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

    fn view_shortcuts_modal<'a>(
        &self,
        p: Palette,
        anim: ModalAnim,
        reduced: bool,
    ) -> Element<'a, Message> {
        let p = p.with_alpha(anim.alpha());
        let items: &[(&str, &str)] = &[
            ("Ctrl + K", ssk::DESC_PALETTE),
            ("Ctrl + 1 / Ctrl + 2", ssk::DESC_SCREENS),
            ("Ctrl + Shift + A", ssk::DESC_ASSISTANT),
            ("Ctrl + L", ssk::DESC_LOOKUP),
            ("Ctrl + S / Ctrl + N", ssk::DESC_SAVE_NEW),
            ("Ctrl + F / Ctrl + H", ssk::DESC_FIND),
            ("Ctrl + Z / Ctrl + Y", ssk::DESC_UNDO_REDO),
            ("Ctrl + K / Ctrl + Shift + K", ssk::DESC_WIKILINKS),
            ("Ctrl + B / Ctrl + I", ssk::DESC_FORMAT),
            ("Ctrl + W / Ctrl + Tab", ssk::DESC_TABS),
            ("Ctrl + \\ (Ctrl + Shift + B)", ssk::DESC_SIDEBAR),
            (ssk::KEY_SLASH_PALETTE, ssk::DESC_SLASH_PALETTE),
            ("F2 / Ctrl + Shift + A", ssk::DESC_ASSISTANT_MASK),
            ("Ctrl + Shift + P", ssk::DESC_PREVIEW),
            ("Ctrl + Shift + U", ssk::DESC_PUBLISH),
            ("Ctrl + + / - / 0", ssk::DESC_EDITOR_ZOOM),
            ("Ctrl + Cuộn chuột / Ctrl + Alt + + / - / 0", ssk::DESC_UI_SCALE),
            ("Ctrl + , / Ctrl + Shift + T", ssk::DESC_SETTINGS_THEME),
            (ssk::KEY_PILL_WHEEL, ssk::DESC_PILL_WHEEL),
            ("F5 / F1 / Esc", ssk::DESC_MISC),
        ];

        let mut list = column![].spacing(6);
        for (keys, desc) in items {
            list = list.push(
                row![
                    container(
                        text(*keys)
                            .font(theme::FONT_SEMIBOLD)
                            .size(theme::TEXT_META)
                            .color(p.accent),
                    )
                    .width(Length::Fixed(215.0))
                    .padding([4, 10])
                    .style(theme::pill_badge_style(p.bg_elevated, p.border_strong, p.accent)),
                    text(*desc).size(theme::TEXT_CONTROL).color(p.text_secondary).width(Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }

        let dialog = container(
            column![
                row![
                    Icon::Keyboard.view(19.0, p.accent),
                    text(ssk::MODAL_TITLE)
                        .font(theme::FONT_BOLD)
                        .size(theme::TEXT_MODAL_TITLE)
                        .color(p.text_primary),
                    space::horizontal(),
                    button(Icon::Close.view(17.0, p.text_secondary))
                        .padding(7)
                        .on_press(Message::ToggleShortcutsModal)
                        .style(theme::ghost_btn(p, false)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                container(space::vertical().height(1))
                    .width(Fill)
                    .style(theme::divider_style(p)),
                list,
            ]
            .spacing(12),
        )
        .width(Length::Fixed(700.0))
        .padding([18, 22])
        .style(theme::modal_style(p));

        let animated_dialog: Element<'a, Message> = MotionBox::new(dialog)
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
}

fn sidebar_resize_listener(
    event: iced::Event,
    _status: iced::event::Status,
    _win: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
            Some(Message::SidebarResizeMove(position.x))
        }
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
            Some(Message::SidebarResizeEnd)
        }
        _ => None,
    }
}

fn tab_drag_listener(
    event: iced::Event,
    _status: iced::event::Status,
    _win: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
            Some(Message::TabDragMove(position.x))
        }
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
            Some(Message::TabDragEnd)
        }
        _ => None,
    }
}

fn wheel_adjust_listener(
    event: iced::Event,
    _status: iced::event::Status,
    _win: window::Id,
) -> Option<Message> {
    if let iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta }) = event {
        let dy = match delta {
            iced::mouse::ScrollDelta::Lines { y, .. } => y,
            iced::mouse::ScrollDelta::Pixels { y, .. } => y,
        };
        if dy > 0.0 {
            return Some(Message::Assistant(AssistantMsg::AdjustDragWordCount(1)));
        } else if dy < 0.0 {
            return Some(Message::Assistant(AssistantMsg::AdjustDragWordCount(-1)));
        }
    }
    None
}

fn view_resize_handles<'a>() -> Element<'a, Message> {
    use iced::mouse::Interaction;
    use window::Direction;

    let edge = 5.0;
    let corner = 8.0;

    let handle = |dir: Direction, cursor: Interaction, w: Length, h: Length| {
        mouse_area(container(space::horizontal()).width(w).height(h))
            .interaction(cursor)
            .on_press(Message::DragResize(dir))
    };

    let top_row = row![
        handle(Direction::NorthWest, Interaction::ResizingDiagonallyDown, Length::Fixed(corner), Length::Fixed(edge)),
        handle(Direction::North, Interaction::ResizingVertically, Fill, Length::Fixed(edge)),
        handle(Direction::NorthEast, Interaction::ResizingDiagonallyUp, Length::Fixed(corner), Length::Fixed(edge)),
    ];

    let mid_row = row![
        handle(Direction::West, Interaction::ResizingHorizontally, Length::Fixed(edge), Fill),
        space::horizontal().width(Fill).height(Fill),
        handle(Direction::East, Interaction::ResizingHorizontally, Length::Fixed(edge), Fill),
    ]
    .height(Fill);

    let bot_row = row![
        handle(Direction::SouthWest, Interaction::ResizingDiagonallyUp, Length::Fixed(corner), Length::Fixed(edge)),
        handle(Direction::South, Interaction::ResizingVertically, Fill, Length::Fixed(edge)),
        handle(Direction::SouthEast, Interaction::ResizingDiagonallyDown, Length::Fixed(corner), Length::Fixed(edge)),
    ];

    column![top_row, mid_row, bot_row]
        .width(Fill)
        .height(Fill)
        .into()
}

fn spawn_file_dialog_task(
    save_mode: bool,
    default_name: Option<String>,
    initial_dir: PathBuf,
) -> Task<Message> {
    Task::perform(
        async move {
            #[cfg(windows)]
            {
                tokio::task::spawn_blocking(move || {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    let init_dir = initial_dir.to_string_lossy().replace('\'', "''");
                    let def_name = default_name.unwrap_or_default().replace('\'', "''");
                    let script = if save_mode {
                        format!(
                            "Add-Type -AssemblyName System.Windows.Forms; \
                             $d = New-Object System.Windows.Forms.SaveFileDialog; \
                             $d.Filter = 'Ether Project (*.json)|*.json|All files (*.*)|*.*'; \
                             $d.InitialDirectory = '{}'; \
                             $d.FileName = '{}'; \
                             if ($d.ShowDialog() -eq 'OK') {{ [Console]::Out.Write($d.FileName) }}",
                            init_dir, def_name
                        )
                    } else {
                        format!(
                            "Add-Type -AssemblyName System.Windows.Forms; \
                             $d = New-Object System.Windows.Forms.OpenFileDialog; \
                             $d.Filter = 'Ether Project / Wiki (*.json;*.txt;*.wiki)|*.json;*.txt;*.wiki|All files (*.*)|*.*'; \
                             $d.InitialDirectory = '{}'; \
                             if ($d.ShowDialog() -eq 'OK') {{ [Console]::Out.Write($d.FileName) }}",
                            init_dir
                        )
                    };
                    let out = std::process::Command::new("powershell")
                        .args(["-NoProfile", "-STA", "-Command", &script])
                        .creation_flags(CREATE_NO_WINDOW)
                        .output()
                        .ok()?;
                    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if path.is_empty() { None } else { Some(path) }
                })
                .await
                .ok()
                .flatten()
            }
            #[cfg(not(windows))]
            {
                let _ = (save_mode, default_name, initial_dir);
                None
            }
        },
        move |res| {
            if save_mode {
                Message::FileDialogSaveAsResult(res)
            } else {
                Message::FileDialogOpenResult(res)
            }
        },
    )
}

fn open_external_url(url: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            other => other,
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "untitled".to_string()
    } else {
        trimmed.to_string()
    }
}

fn spawn_stats_task(project_root: PathBuf, force: bool) -> Task<Message> {
    Task::perform(
        async move { fetch_parsed_fandom_stats(&project_root, force).await },
        Message::StatsLoaded,
    )
}

fn spawn_calendar_task(project_root: PathBuf, filter_game: String, force: bool) -> Task<Message> {
    Task::perform(
        async move {
            let mut svc = FandomCalendarService::new(&project_root);
            let events = svc.fetch_events(&filter_game, force).await;
            (events, svc.last_fetch_failed)
        },
        Message::CalendarLoaded,
    )
}

fn spawn_startup_git_check_task(project_root: PathBuf) -> Task<Message> {
    Task::perform(
        async move {
            let dl = DownloadService::new(&project_root);
            for gid in ["genshin", "hsr", "zzz"] {
                let v = dl.check_git_latest_version(gid).await;
                if !v.is_empty() {
                    let _ = dl.set_detected_update(gid, &v);
                }
            }
        },
        |_| Message::StartupGitUpdatesChecked,
    )
}

fn delete_game_sipper(
    project_root: PathBuf,
    game_id: String,
) -> impl Sipper<Result<(), String>, DownloadProgress> {
    sipper(async move |mut sender| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(i32, String)>();
        let worker = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let db = DatabaseService::new(&project_root);
            let dl = DownloadService::new(&project_root);
            db.delete_game_data_with_progress(&game_id, true, |msg, pct| {
                let _ = tx.send((pct.min(94), msg.to_string()));
            })
            .map_err(|e| e.to_string())?;
            let _ = tx.send((96, scf::DELETE_GAME_PROGRESS_FILES.to_string()));
            dl.delete_game_files(&game_id);
            let _ = tx.send((100, scf::DELETE_GAME_PROGRESS_FILES.to_string()));
            Ok(())
        });

        while let Some((pct, msg)) = rx.recv().await {
            sender.send(DownloadProgress::Tick { pct, msg }).await;
        }

        match worker.await {
            Ok(res) => res,
            Err(e) => Err(e.to_string()),
        }
    })
}

fn download_sipper(
    project_root: PathBuf,
    game_id: String,
    cancel: Arc<AtomicBool>,
) -> impl Sipper<Result<usize, String>, DownloadProgress> {
    sipper(async move |mut sender| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(i32, String)>();
        let worker = tokio::spawn(async move {
            let dl = DownloadService::new(&project_root);
            let db = DatabaseService::new(&project_root);
            dl.download_and_import_game(&game_id, &db, &cancel, |msg, pct| {
                let _ = tx.send((pct, msg.to_string()));
            })
            .await
        });

        while let Some((pct, msg)) = rx.recv().await {
            sender.send(DownloadProgress::Tick { pct, msg }).await;
        }

        match worker.await {
            Ok(res) => res,
            Err(e) => {
                let es = e.to_string();
                Err(strings::fmt(stt::DOWNLOAD_TASK_FAILED, &[("err", &es)]))
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::highlighter::find_match_byte_ranges;
    use crate::views::translate::{count_matches, replace_all_occurrences, replace_first_occurrence};

    #[test]
    fn find_and_replace_handles_vietnamese_utf8() {
        let txt = "Nhà Khai Phá và nhà khai phá ở Đội Tàu.";
        assert_eq!(count_matches(txt, "nhà khai phá", false), 2);
        assert_eq!(count_matches(txt, "Nhà Khai Phá", true), 1);

        let r1 = replace_first_occurrence(txt, "nhà khai phá", "Trailblazer", false).unwrap();
        assert_eq!(r1, "Trailblazer và nhà khai phá ở Đội Tàu.");

        let (ra, n) = replace_all_occurrences(txt, "nhà khai phá", "TB", false);
        assert_eq!(n, 2);
        assert_eq!(ra, "TB và TB ở Đội Tàu.");
        assert_eq!(find_match_byte_ranges("[[Kafka]]", "kafka", false).len(), 1);
    }

    #[test]
    fn preview_html_wraps_fandom_dark_and_light_css() {
        let dark = build_fandom_preview_html("<p>Xin chào</p>", "Kafka", "hsr", AppTheme::Dark);
        assert!(dark.contains("honkai-star-rail.fandom.com/vi/wiki/"));
        assert!(dark.contains("wds-tabs__tab"));
        let light = build_fandom_preview_html("<p>Xin chào</p>", "Kafka", "hsr", AppTheme::Light);
        assert!(light.contains("#ffffff"));
        assert_ne!(hash_preview_sig(&dark, AppTheme::Dark), hash_preview_sig(&light, AppTheme::Light));
    }
}
