#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod highlighter;
mod icons;
mod palette;
mod preview;
mod theme;
mod views;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate};
use iced::keyboard::{self, Key, Modifiers};
use iced::task::{Sipper, sipper};
use iced::widget::{
    button, column, container, image, mouse_area, operation, row, space, stack, text, text_editor,
};
use iced::{Alignment, Element, Fill, FillPortion, Length, Rectangle, Size, Subscription, Task, window};

use ether_core::assistant::{
    AssistantScan, DEFAULT_BULK_PROSE_PROMPT, apply_auto_rules, apply_infobox, apply_interwiki,
    apply_pill_to_text, apply_prose, apply_refs, apply_templates, apply_wikilinks,
    build_bulk_prose_prompt, find_flag_lines, parse_bulk_prose_output, scan_wikitext,
};
use ether_core::calendar::{CalendarEventItem, FandomCalendarService};
use ether_core::converter::{GameWikiStats, fetch_parsed_fandom_stats, mock_fandom_stats};
use ether_core::database::{DatabaseService, PaginatedSearchResult};
use ether_core::discord_rpc::{DiscordRpcService, get_system_idle_seconds};
use ether_core::download::{DownloadService, is_version_newer};
use ether_core::fandom_api::{
    FandomApiService, WikiPageCheckResult, WikiPublishResult, WikiRecentChangeItem,
};
use ether_core::glossary::GlossaryService;
use ether_core::history::{HistoryService, RecentFileRecord};
use ether_core::logic::{
    extract_title_from_url_or_input, extract_vietnamese_title_from_wikitext,
    parse_queue_input_titles,
};
use ether_core::paths::{exe_dir, resolve_project_root};
use ether_core::project::{ProjectService, StorageStats};
use ether_core::rules::AssistantRuleService;
use ether_core::session::{AssistantState, LookupFlag, TabSessionContainer, preview_cache_key};
use ether_core::settings::AppSettingsConfig;
use ether_core::strings::{
    self, app as sa, assistant as sas, common as sc, confirm as scf, core_discord as sd,
    home as sh, shortcuts as ssk, toast as stt, translate as st,
};
use ether_core::theme::{AppTheme, ThemeStore};
use ether_core::updater::{
    DEFAULT_GITHUB_REPO, RELEASES_FALLBACK_URL, ReleaseCheckResult, check_latest_release,
    cleanup_previous_update_backup, download_and_apply_zip_update,
};
use ether_core::wikitext::SyntaxMode;

use crate::icons::Icon;
use crate::palette::{CommandId, filter_commands, palette_input_id, view_palette};
use crate::preview::{
    WebViewSyncRequest, WebViewSyncResult, build_fandom_preview_html, destroy_child_webview,
    hash_preview_sig, open_html_in_browser_fallback, sync_child_webview,
};
use crate::theme::Palette;
use crate::views::assistant::{
    AssistantMsg, AssistantTab, AssistantViewProps, AutoBlock, DraggingPill, view_assistant,
};
use crate::views::home::{GameCardState, HomeMsg, HomeViewProps, view_home};
use crate::views::lookup::{LookupDrawerProps, LookupMsg, LookupTab, view_lookup_drawer};
use crate::views::settings::{
    SettingsMsg, SettingsTab, parse_ui_scale_label, view_settings_modal,
};
use crate::views::translate::{
    EditorTab, PreviewMode, TranslateMsg, TranslateViewProps, WrapKind, find_input_id,
    replace_all_occurrences, replace_first_occurrence, view_publish_modal, view_queue_modal,
    view_translate,
};

const APP_LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo.png");
const FONT_GSF_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Regular.ttf");
const FONT_GSF_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Medium.ttf");
const FONT_GSF_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-SemiBold.ttf");
const FONT_GSF_BOLD: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansFlex-Bold.ttf");
const FONT_GSC_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansCode-Regular.ttf");
const FONT_GSC_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansCode-Medium.ttf");
const FONT_GSC_BOLD: &[u8] = include_bytes!("../../../assets/fonts/GoogleSansCode-Bold.ttf");

pub fn main() -> iced::Result {
    let app_icon = window::icon::from_file_data(APP_LOGO_PNG, None).ok();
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
        .subscription(EtherApp::subscription)
        .window(window::Settings {
            size: Size::new(1360.0, 860.0),
            min_size: Some(Size::new(1024.0, 680.0)),
            decorations: false,
            icon: app_icon,
            ..Default::default()
        })
        .centered()
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Translate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssistantViewMode {
    Off,
    Full,
    Split,
}

#[derive(Debug, Clone)]
enum ConfirmAction {
    DeleteGame(String),
    DeleteFile { path: String, name: String },
}

#[derive(Debug, Clone)]
enum DownloadProgress {
    Tick { pct: i32, msg: String },
}

#[derive(Debug, Clone)]
enum Message {
    // Window controls
    DragWindow,
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,
    WindowResized,
    // Navigation, Theme & Global UI Scale
    SwitchScreen(Screen),
    ToggleTheme,
    UiScaleStep(f32),
    UiScaleReset,
    // Command Palette (Ctrl+K)
    TogglePalette,
    ClosePalette,
    PaletteQueryChanged(String),
    PaletteMove(isize),
    PaletteSubmit,
    RunCommand(CommandId),
    // Settings & Self-Updater
    OpenSettings(SettingsTab),
    Settings(SettingsMsg),
    BotVerifyFinished(bool, String),
    AppUpdateChecked(Result<ReleaseCheckResult, String>),
    AppUpdateApplied(Result<usize, String>),
    // Home Dashboard
    Home(HomeMsg),
    StatsLoaded(BTreeMap<String, GameWikiStats>),
    CalendarLoaded(Vec<CalendarEventItem>),
    GitUpdatesChecked(Vec<(String, String)>),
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
    PublishFinished(WikiPublishResult),
    AutoSaveTick,
    RecentChangesTick,
    DiscordTick,
    // Assistant & Lookup Drawer
    Assistant(AssistantMsg),
    SetAssistantViewMode(AssistantViewMode),
    Lookup(LookupMsg),
    // Shortcuts Modal
    ToggleShortcutsModal,
    // Confirmation Modal
    ConfirmDialogAccept,
    ConfirmDialogCancel,
    // Toast
    ClearToast,
    // Keyboard shortcut dispatch
    KeyPressed(Key, Modifiers),
}

struct EtherApp {
    project_root: PathBuf,
    app_dir: PathBuf,
    app_theme: AppTheme,
    app_logo: image::Handle,
    ui_scale: f32,
    screen: Screen,
    settings: AppSettingsConfig,
    discord: DiscordRpcService,
    discord_last_idle: bool,

    // Command Palette
    palette_open: bool,
    palette_query: String,
    palette_selected: usize,

    // Settings Modal & Self-Updater
    settings_open: bool,
    settings_tab: SettingsTab,
    settings_draft: AppSettingsConfig,
    bot_verifying: bool,
    bot_status: Option<(bool, String)>,
    checking_app_update: bool,
    applying_app_update: bool,
    update_check_result: Option<Result<ReleaseCheckResult, String>>,

    // Shortcuts Modal, Confirm Modal & Toast
    shortcuts_modal_open: bool,
    confirm_action: Option<ConfirmAction>,
    toast: Option<(bool, String)>,

    // Home Dashboard state
    games: Vec<GameCardState>,
    download_cancels: HashMap<String, Arc<AtomicBool>>,
    checking_updates: bool,
    stats: BTreeMap<String, GameWikiStats>,
    stats_loading: bool,
    selected_chart_game: String,
    calendar_events: Vec<CalendarEventItem>,
    calendar_loading: bool,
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
    publishing: bool,
    publish_feedback: Option<(bool, String)>,
    last_saved_time: String,

    // Translation Assistant state
    assistant_mode: AssistantViewMode,
    assistant_tab: AssistantTab,
    assistant_scan: AssistantScan,
    open_wikilinks: bool,
    open_infobox: bool,
    open_templates: bool,
    open_auto_rules: bool,
    open_refs: bool,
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
        let initial_ui_scale = settings.effective_ui_scale();
        let mut app = Self {
            project_root: project_root.clone(),
            app_dir: app_dir.clone(),
            app_theme,
            app_logo: image::Handle::from_bytes(APP_LOGO_PNG),
            ui_scale: initial_ui_scale,
            screen: Screen::Home,
            settings_draft: settings.clone(),
            settings,
            discord,
            discord_last_idle: false,
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            settings_open: false,
            settings_tab: SettingsTab::System,
            bot_verifying: false,
            bot_status: None,
            checking_app_update: false,
            applying_app_update: false,
            update_check_result: None,
            shortcuts_modal_open: false,
            confirm_action: None,
            toast: None,
            games: Vec::new(),
            download_cancels: HashMap::new(),
            checking_updates: false,
            stats: mock_fandom_stats(),
            stats_loading: true,
            selected_chart_game: "genshin".to_string(),
            calendar_events: Vec::new(),
            calendar_loading: true,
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
            publishing: false,
            publish_feedback: None,
            last_saved_time,
            assistant_mode: AssistantViewMode::Off,
            assistant_tab: AssistantTab::Auto,
            assistant_scan: AssistantScan::default(),
            open_wikilinks: true,
            open_infobox: true,
            open_templates: true,
            open_auto_rules: true,
            open_refs: true,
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

        #[cfg(debug_assertions)]
        if let Ok(mode) = std::env::var("ETHER_DEBUG_VIEW") {
            match mode.as_str() {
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
        (app, Task::batch([stats_task, cal_task]))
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

    fn has_overlay_open(&self) -> bool {
        self.palette_open
            || self.settings_open
            || self.shortcuts_modal_open
            || self.confirm_action.is_some()
            || self.queue_modal_open
            || self.publish_modal_open
    }

    fn refresh_discord_presence(&mut self) {
        let is_idle = get_system_idle_seconds() >= 300;
        self.discord_last_idle = is_idle;
        match self.screen {
            Screen::Home => self.discord.set_home_presence(is_idle),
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
        }
    }

    fn sync_preview_task(&self) -> Task<Message> {
        let visible = self.screen == Screen::Translate
            && self.assistant_mode == AssistantViewMode::Off
            && self.preview_mode != PreviewMode::EditorOnly
            && !self.has_overlay_open()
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

    fn fetch_en_for_active_tab(&mut self) -> Task<Message> {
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
        self.fetching_en = true;
        let base_dir = self.project_root.clone();
        let g_req = game.clone();
        let t_req = clean_title.clone();

        Task::perform(
            async move {
                let api = FandomApiService::new(&base_dir);
                let wt = api.fetch_wiki_en_content(&g_req, &t_req).await;
                let mut vi = wt
                    .as_deref()
                    .and_then(extract_vietnamese_title_from_wikitext);
                if vi.is_none() && wt.is_some() {
                    let sub = format!("{t_req}/Other Languages");
                    if let Some(ol_wt) = api.fetch_wiki_en_content(&g_req, &sub).await {
                        vi = extract_vietnamese_title_from_wikitext(&ol_wt);
                    }
                }
                (wt, vi)
            },
            move |(wikitext, title_vi)| Message::WikiEnFetched {
                tab_id,
                game,
                title_en: clean_title,
                wikitext,
                title_vi,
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

        let defs: [(&'static str, &'static str, &'static str, &'static str, u64); 3] = [
            ("genshin", sc::GAME_GENSHIN_FULL, sc::GAME_GI_BADGE, "genshin.png", self.storage.gi_json_bytes),
            ("hsr", sc::GAME_HSR_FULL, sc::GAME_HSR_SHORT, "hsr.png", self.storage.hsr_json_bytes),
            ("zzz", sc::GAME_ZZZ_FULL, sc::GAME_ZZZ_SHORT, "zzz.png", self.storage.zzz_json_bytes),
        ];

        let mut next_games = Vec::with_capacity(3);
        for (gid, name, short, img_file, json_bytes) in defs {
            let existing = self.games.iter().find(|g| g.game_id == gid);
            let installed = db.has_game_data(gid) || json_bytes > 0;
            let installed_version = dl.get_game_version(gid, "");
            let detected_version = versions.get(&format!("{gid}_detected")).cloned();
            let has_update = installed
                && detected_version
                    .as_deref()
                    .is_some_and(|det| is_version_newer(det, &installed_version));

            next_games.push(GameCardState {
                game_id: gid,
                display_name: name,
                short_name: short,
                poster_path: self.project_root.join("assets").join(img_file),
                installed,
                installed_version,
                detected_version,
                has_update,
                downloading: existing.is_some_and(|e| e.downloading),
                progress_pct: existing.map(|e| e.progress_pct).unwrap_or(0),
                progress_msg: existing.map(|e| e.progress_msg.clone()).unwrap_or_default(),
            });
        }
        self.games = next_games;
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } => {
                Some(Message::KeyPressed(key, modifiers))
            }
            _ => None,
        });

        let resizes = window::resize_events().map(|_| Message::WindowResized);

        let mut subs = vec![keys, resizes];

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

        Subscription::batch(subs)
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::DragWindow => window::oldest().and_then(window::drag),
            Message::MinimizeWindow => window::oldest().and_then(|id| window::minimize(id, true)),
            Message::ToggleMaximizeWindow => Task::batch([
                window::oldest().and_then(window::toggle_maximize),
                self.sync_preview_task(),
            ]),
            Message::CloseWindow => {
                self.save_session();
                self.discord.shutdown();
                window::oldest().and_then(|id| {
                    window::run(id, |_| destroy_child_webview())
                        .discard()
                        .chain(window::close(id))
                })
            }
            Message::WindowResized => self.sync_preview_task(),

            Message::SwitchScreen(scr) => {
                self.screen = scr;
                self.refresh_discord_presence();
                match scr {
                    Screen::Home => self.sync_preview_task(),
                    Screen::Translate => {
                        let mut tasks = vec![self.sync_preview_task()];
                        if self.recent_changes.is_empty() && !self.recent_changes_loading {
                            tasks.push(self.fetch_recent_changes_task());
                        }
                        Task::batch(tasks)
                    }
                }
            }

            Message::ToggleTheme => {
                self.app_theme = self.app_theme.toggle();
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
                self.ui_scale = 1.0;
                self.settings.ui_scale = 1.0;
                self.settings_draft.ui_scale = 1.0;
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
            Message::PaletteMove(delta) => {
                let count = filter_commands(&self.palette_query).len();
                if count > 0 {
                    let next = (self.palette_selected as isize + delta).rem_euclid(count as isize);
                    self.palette_selected = next as usize;
                }
                Task::none()
            }
            Message::PaletteSubmit => {
                let matches = filter_commands(&self.palette_query);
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
                        self.screen = Screen::Home;
                        Task::batch([
                            self.update(Message::Home(HomeMsg::CalendarToday)),
                            self.sync_preview_task(),
                        ])
                    }
                    CommandId::NewTab => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::NewTab))
                    }
                    CommandId::SaveActiveTab => {
                        self.update(Message::Translate(TranslateMsg::SaveActiveTab))
                    }
                    CommandId::FetchWikiEn => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::FetchWikiEn))
                    }
                    CommandId::OpenPublishModal => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::OpenPublishModal))
                    }
                    CommandId::OpenQueueModal => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::OpenQueueModal))
                    }
                    CommandId::ToggleFindBar => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::ToggleFindBar))
                    }
                    CommandId::PreviewModeEditor => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::SetPreviewMode(
                            PreviewMode::EditorOnly,
                        )))
                    }
                    CommandId::PreviewModeSplit => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::SetPreviewMode(
                            PreviewMode::Split,
                        )))
                    }
                    CommandId::PreviewModeFull => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::SetPreviewMode(
                            PreviewMode::PreviewOnly,
                        )))
                    }
                    CommandId::RefreshPreview => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::RefreshPreview))
                    }
                    CommandId::ToggleSidebar => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::ToggleSidebar))
                    }
                    CommandId::ToggleAssistant => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::ToggleAssistantMode))
                    }
                    CommandId::ToggleLookupDrawer => {
                        self.screen = Screen::Translate;
                        self.update(Message::Translate(TranslateMsg::ToggleLookupDrawer))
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
                    CommandId::OpenShortcutsModal => self.update(Message::ToggleShortcutsModal),
                }
            }

            Message::OpenSettings(tab) => {
                self.settings_draft = self.settings.clone();
                self.settings_tab = tab;
                self.settings_open = true;
                self.palette_open = false;
                self.publish_modal_open = false;
                self.queue_modal_open = false;
                self.bot_status = None;
                self.sync_preview_task()
            }
            Message::Settings(smsg) => match smsg {
                SettingsMsg::SwitchTab(t) => {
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
                    self.ui_scale = scale;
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
                        self.toast = Some((false, stt::NO_ZIP_ASSET.into()));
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
                SettingsMsg::SaveAndClose => {
                    self.settings = self.settings_draft.clone();
                    self.ui_scale = self.settings.effective_ui_scale();
                    self.editor_font_size = self.settings.font_size_px();
                    self.discord.set_enabled(self.settings.enable_discord_rpc);
                    match self.settings.save_to_dir(&self.app_dir) {
                        Ok(()) => {
                            self.toast = Some((true, stt::SETTINGS_SAVED.into()));
                        }
                        Err(e) => {
                            let es = e.to_string();
                            self.toast = Some((false, strings::fmt(stt::SETTINGS_SAVE_FAILED, &[("err", &es)])));
                        }
                    }
                    self.settings_open = false;
                    self.sync_preview_task()
                }
                SettingsMsg::Close => {
                    self.ui_scale = self.settings.effective_ui_scale();
                    self.settings_open = false;
                    self.sync_preview_task()
                }
            },
            Message::BotVerifyFinished(ok, msg) => {
                self.bot_verifying = false;
                self.bot_status = Some((ok, msg));
                Task::none()
            }
            Message::AppUpdateChecked(res) => {
                self.checking_app_update = false;
                if let Ok(ref info) = res {
                    if info.has_newer {
                        self.toast = Some((
                            true,
                            strings::fmt(stt::NEW_RELEASE_FOUND, &[("tag", &info.latest_tag)]),
                        ));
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
                        self.toast = Some((
                            true,
                            strings::fmt(stt::UPDATE_EXTRACTED, &[("count", &ns)]),
                        ));
                    }
                    Err(e) => {
                        self.toast = Some((false, e));
                    }
                }
                Task::none()
            }

            // ---------- Home Dashboard ----------
            Message::Home(hmsg) => match hmsg {
                HomeMsg::OpenGameTranslate(gid) => {
                    if let Some(tab) = self.active_tab_mut() {
                        tab.game = gid;
                    }
                    self.update(Message::SwitchScreen(Screen::Translate))
                }
                HomeMsg::StartDownloadGame(gid) => {
                    if self.download_cancels.contains_key(&gid) {
                        return Task::none();
                    }
                    let cancel = Arc::new(AtomicBool::new(false));
                    self.download_cancels.insert(gid.clone(), cancel.clone());
                    if let Some(card) = self.games.iter_mut().find(|g| g.game_id == gid) {
                        card.downloading = true;
                        card.progress_pct = 2;
                        card.progress_msg = sh::DOWNLOADING_CONNECTING.into();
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
                HomeMsg::CancelDownloadGame(gid) => {
                    if let Some(flag) = self.download_cancels.get(&gid) {
                        flag.store(true, Ordering::Relaxed);
                    }
                    if let Some(card) = self.games.iter_mut().find(|g| g.game_id == gid) {
                        card.progress_msg = sh::DOWNLOADING_CANCELLING.into();
                    }
                    Task::none()
                }
                HomeMsg::AskDeleteGame(gid) => {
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
                    self.selected_chart_game = gid;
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
                    Task::none()
                }
                HomeMsg::CalendarNextMonth => {
                    if self.calendar_month == 12 {
                        self.calendar_month = 1;
                        self.calendar_year += 1;
                    } else {
                        self.calendar_month += 1;
                    }
                    Task::none()
                }
                HomeMsg::CalendarToday => {
                    let today = Local::now().date_naive();
                    self.calendar_year = today.year();
                    self.calendar_month = today.month();
                    self.calendar_selected_date = today;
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
                        self.toast = Some((false, res.message));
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
                                self.toast = Some((
                                    false,
                                    strings::fmt(stt::FILE_RENAME_FAILED, &[("err", &es)]),
                                ));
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
                Task::none()
            }
            Message::CalendarLoaded(events) => {
                self.calendar_events = events;
                self.calendar_loading = false;
                Task::none()
            }
            Message::GitUpdatesChecked(found) => {
                self.checking_updates = false;
                self.refresh_local_disk_state();
                if found.is_empty() {
                    self.toast = Some((false, stt::GIT_CHECK_FAILED.into()));
                } else {
                    let summary = found
                        .into_iter()
                        .map(|(g, v)| format!("{}: {v}", g.to_uppercase()))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    self.toast = Some((
                        true,
                        strings::fmt(stt::GIT_VERSIONS_SUMMARY, &[("summary", &summary)]),
                    ));
                }
                Task::none()
            }
            Message::DownloadTick(gid, pct, msg) => {
                if let Some(card) = self.games.iter_mut().find(|g| g.game_id == gid) {
                    card.progress_pct = pct;
                    card.progress_msg = msg;
                }
                Task::none()
            }
            Message::DownloadFinished(gid, res) => {
                self.download_cancels.remove(&gid);
                if let Some(card) = self.games.iter_mut().find(|g| g.game_id == gid) {
                    card.downloading = false;
                    card.progress_pct = 0;
                    card.progress_msg.clear();
                }
                match res {
                    Ok(count) => {
                        let cnt = count.to_string();
                        let gup = gid.to_uppercase();
                        self.toast = Some((
                            true,
                            strings::fmt(stt::GAME_IMPORTED, &[("count", &cnt), ("game", &gup)]),
                        ));
                    }
                    Err(e) => {
                        self.toast = Some((false, e));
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
            } => {
                self.fetching_en = false;
                match wikitext {
                    Some(wt) => {
                        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
                            let prev = tab.content.text();
                            if !prev.is_empty() {
                                tab.push_undo_snapshot(prev);
                            }
                            tab.game = game.clone();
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
                            tab.content = text_editor::Content::with_text(&wt);
                            tab.dirty = true;
                            tab.preview_html = None;
                        }
                        self.save_session();
                        self.toast = Some((
                            true,
                            strings::fmt(stt::EN_FETCHED, &[("title", &title_en)]),
                        ));
                        if self.preview_mode != PreviewMode::EditorOnly {
                            return self.refresh_preview_task();
                        }
                        Task::none()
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
                            self.toast = Some((
                                false,
                                strings::fmt(
                                    stt::EN_MISSING_SKIP,
                                    &[("title", &title_en), ("next", &next_title)],
                                ),
                            ));
                            return self.fetch_en_for_active_tab();
                        }
                        self.toast = Some((
                            false,
                            strings::fmt(
                                stt::EN_NOT_FOUND,
                                &[("title", &title_en), ("game", &game)],
                            ),
                        ));
                        Task::none()
                    }
                }
            }

            Message::RecentChangesLoaded(changes) => {
                self.recent_changes_loading = false;
                self.recent_changes = changes;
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
                        self.toast = Some((false, e));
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

            Message::PublishFinished(res) => {
                self.publishing = false;
                self.publish_feedback = Some((res.success, res.message.clone()));
                if res.success {
                    self.toast = Some((true, res.message));
                    return self.fetch_recent_changes_task();
                }
                Task::none()
            }

            Message::AutoSaveTick => {
                self.save_session();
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
                if mode != AssistantViewMode::Off {
                    self.rescan_active_tab_assistant();
                } else {
                    self.dragging_pill = None;
                }
                self.refresh_discord_presence();
                self.sync_preview_task()
            }

            Message::Assistant(amsg) => self.handle_assistant_msg(amsg),

            Message::Lookup(lmsg) => self.handle_lookup_msg(lmsg),

            Message::ToggleShortcutsModal => {
                self.shortcuts_modal_open = !self.shortcuts_modal_open;
                if self.shortcuts_modal_open {
                    self.palette_open = false;
                }
                self.sync_preview_task()
            }

            Message::ConfirmDialogAccept => {
                if let Some(act) = self.confirm_action.take() {
                    match act {
                        ConfirmAction::DeleteGame(gid) => {
                            let db = DatabaseService::new(&self.project_root);
                            let dl = DownloadService::new(&self.project_root);
                            let _ = db.delete_game_data(&gid);
                            dl.delete_game_files(&gid);
                            self.refresh_local_disk_state();
                            let gup = gid.to_uppercase();
                            self.toast = Some((
                                true,
                                strings::fmt(stt::GAME_DELETED, &[("game", &gup)]),
                            ));
                        }
                        ConfirmAction::DeleteFile { path, name } => {
                            let proj = ProjectService::new(&self.project_root);
                            let hist = HistoryService::new(&self.project_root);
                            let _ = proj.delete_file(std::path::Path::new(&path));
                            let _ = hist.remove_entry(&path);
                            self.refresh_local_disk_state();
                            self.toast = Some((
                                true,
                                strings::fmt(stt::FILE_DELETED, &[("name", &name)]),
                            ));
                        }
                    }
                }
                self.sync_preview_task()
            }
            Message::ConfirmDialogCancel => {
                self.confirm_action = None;
                self.sync_preview_task()
            }

            Message::ClearToast => {
                self.toast = None;
                Task::none()
            }

            Message::KeyPressed(key, mods) => self.handle_key_shortcut(key, mods),
        }
    }

    fn handle_translate_msg(&mut self, msg: TranslateMsg) -> Task<Message> {
        match msg {
            TranslateMsg::SelectTab(id) => {
                self.active_tab_id = id;
                self.dragging_pill = None;
                if self.assistant_mode != AssistantViewMode::Off {
                    self.rescan_active_tab_assistant();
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
                        return self.refresh_preview_task();
                    }
                    return self.sync_preview_task();
                }
                Task::none()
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
                self.save_session();
                self.sync_preview_task()
            }
            TranslateMsg::CloseTab(id) => {
                if self.tabs.len() <= 1 {
                    if let Some(tab) = self.tabs.first_mut() {
                        *tab = EditorTab::new(tab.id, &tab.game);
                    }
                } else {
                    self.tabs.retain(|t| t.id != id);
                    if self.active_tab_id == id {
                        if let Some(first) = self.tabs.first() {
                            self.active_tab_id = first.id;
                        }
                    }
                }
                self.save_session();
                self.sync_preview_task()
            }

            TranslateMsg::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
                self.sync_preview_task()
            }
            TranslateMsg::SelectGame(gid) => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.game = gid;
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
            TranslateMsg::FetchWikiEn => self.fetch_en_for_active_tab(),
            TranslateMsg::RefreshRecentChanges => self.fetch_recent_changes_task(),
            TranslateMsg::ClickRecentChange(title) => {
                if let Some(tab) = self.active_tab_mut() {
                    tab.title_vi = title.clone();
                }
                self.toast = Some((true, strings::fmt(stt::VI_TITLE_FILLED, &[("title", &title)])));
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
                self.fetch_en_for_active_tab()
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
                self.fetch_en_for_active_tab()
            }
            TranslateMsg::QueueJumpTo(idx) => {
                if let Some(title) = self.queue.get(idx).cloned() {
                    self.queue_index = idx as i32;
                    self.queue_modal_open = false;
                    if let Some(tab) = self.active_tab_mut() {
                        tab.title_en = title;
                    }
                    return Task::batch([self.fetch_en_for_active_tab(), self.sync_preview_task()]);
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
                let is_edit = action.is_edit();
                if let Some(tab) = self.active_tab_mut() {
                    if is_edit {
                        let prev = tab.content.text();
                        tab.push_undo_snapshot(prev);
                        tab.dirty = true;
                    }
                    tab.content.perform(action);
                }
                Task::none()
            }
            TranslateMsg::SaveActiveTab => {
                let Some(tab) = self.active_tab() else {
                    return Task::none();
                };
                let target_name = tab.file_path.clone().unwrap_or_else(|| {
                    let raw = if !tab.title_vi.trim().is_empty() {
                        tab.title_vi.trim()
                    } else if !tab.title_en.trim().is_empty() {
                        tab.title_en.trim()
                    } else {
                        tab.title.trim()
                    };
                    format!("{}.json", sanitize_filename(raw))
                });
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
                    self.toast = Some((false, strings::fmt(stt::FILE_SAVE_FAILED, &[("err", &res.message)])));
                }
                Task::none()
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
                Task::none()
            }
            TranslateMsg::ReplaceQueryChanged(r) => {
                self.replace_query = r;
                Task::none()
            }
            TranslateMsg::ToggleFindCaseSensitive => {
                self.find_case_sensitive = !self.find_case_sensitive;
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
                            self.toast = Some((false, strings::fmt(stt::PREVIEW_BROWSER_FAILED, &[("err", &es)])));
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
                    return self.sync_preview_task();
                };
                let title_vi = tab.title_vi.trim().to_string();
                let game = tab.game.clone();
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
        }
    }

    fn handle_assistant_msg(&mut self, msg: AssistantMsg) -> Task<Message> {
        match msg {
            AssistantMsg::SwitchTab(tab) => {
                self.assistant_tab = tab;
                self.dragging_pill = None;
                Task::none()
            }
            AssistantMsg::Rescan => {
                self.sync_scan_to_tab_state();
                self.rescan_active_tab_assistant();
                self.toast = Some((true, stt::ASSISTANT_RESCANNED.into()));
                Task::none()
            }
            AssistantMsg::ToggleDrawer => {
                self.update(Message::Translate(TranslateMsg::ToggleLookupDrawer))
            }
            AssistantMsg::ToggleBlock(blk) => {
                match blk {
                    AutoBlock::Wikilinks => self.open_wikilinks = !self.open_wikilinks,
                    AutoBlock::Infobox => self.open_infobox = !self.open_infobox,
                    AutoBlock::Templates => self.open_templates = !self.open_templates,
                    AutoBlock::AutoRules => self.open_auto_rules = !self.open_auto_rules,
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
                Task::none()
            }
            AssistantMsg::RevertWikilinks => {
                self.revert_assistant_block("wikilink", sas::LABEL_WIKILINKS);
                Task::none()
            }
            AssistantMsg::ApplyInfobox => {
                self.apply_assistant_block("infobox", sas::LABEL_INFOBOX, |wt, s| {
                    apply_infobox(wt, &s.infobox)
                });
                Task::none()
            }
            AssistantMsg::RevertInfobox => {
                self.revert_assistant_block("infobox", sas::LABEL_INFOBOX);
                Task::none()
            }
            AssistantMsg::ApplyTemplates => {
                self.apply_assistant_block("template", sas::LABEL_TEMPLATES, |wt, s| {
                    apply_templates(wt, &s.templates)
                });
                Task::none()
            }
            AssistantMsg::RevertTemplates => {
                self.revert_assistant_block("template", sas::LABEL_TEMPLATES);
                Task::none()
            }
            AssistantMsg::ApplyAutoRules => {
                self.apply_assistant_block("auto", sas::LABEL_AUTO_RULES, |wt, s| {
                    apply_auto_rules(wt, &s.auto_rules)
                });
                Task::none()
            }
            AssistantMsg::RevertAutoRules => {
                self.revert_assistant_block("auto", sas::LABEL_AUTO_RULES);
                Task::none()
            }
            AssistantMsg::ApplyInterwiki => {
                self.apply_assistant_block("interwiki", sas::LABEL_INTERWIKI, |wt, s| {
                    apply_interwiki(wt, &s.interwiki)
                });
                Task::none()
            }
            AssistantMsg::RevertInterwiki => {
                self.revert_assistant_block("interwiki", sas::LABEL_INTERWIKI);
                Task::none()
            }
            AssistantMsg::ApplyRefs => {
                self.apply_assistant_block("ref", sas::LABEL_REFS, |wt, s| {
                    apply_refs(wt, &s.refs)
                });
                Task::none()
            }
            AssistantMsg::RevertRefs => {
                self.revert_assistant_block("ref", sas::LABEL_REFS);
                Task::none()
            }
            AssistantMsg::ApplyProse => {
                self.apply_assistant_block("prose", sas::LABEL_PROSE, |wt, s| {
                    apply_prose(wt, &s.prose)
                });
                Task::none()
            }
            AssistantMsg::RevertProse => {
                self.revert_assistant_block("prose", sas::LABEL_PROSE);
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
                Task::none()
            }
            AssistantMsg::RevertAll => {
                self.revert_assistant_block("global", sas::LABEL_ALL);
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
            LookupMsg::CloseDrawer => {
                self.lookup_drawer_open = false;
                self.sync_preview_task()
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
                        self.toast = Some((
                            false,
                            strings::fmt(stt::GLOSSARY_SAVE_FAILED, &[("err", &es)]),
                        ));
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
                        self.toast = Some((
                            true,
                            strings::fmt(stt::GLOSSARY_SAVED, &[("en", &en), ("vi", &vi)]),
                        ));
                    }
                    Err(e) => {
                        let es = e.to_string();
                        self.toast = Some((
                            false,
                            strings::fmt(stt::GLOSSARY_SAVE_FAILED, &[("err", &es)]),
                        ));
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
                        self.toast = Some((
                            false,
                            strings::fmt(stt::GLOSSARY_REMOVE_FAILED, &[("err", &es)]),
                        ));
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
            LookupMsg::BulkPasteAction(act) => {
                self.bulk_paste_output.perform(act);
                Task::none()
            }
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
        let ctrl = mods.control();

        if ctrl {
            if let Key::Character(ref ch) = key {
                match ch.to_ascii_lowercase().as_str() {
                    "k" => return self.update(Message::TogglePalette),
                    "1" => return self.update(Message::SwitchScreen(Screen::Home)),
                    "2" => return self.update(Message::SwitchScreen(Screen::Translate)),
                    "," => return self.update(Message::OpenSettings(SettingsTab::System)),
                    "t" if mods.shift() => return self.update(Message::ToggleTheme),
                    "s" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::SaveActiveTab));
                    }
                    "n" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::NewTab));
                    }
                    "f" | "h" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::ToggleFindBar));
                    }
                    "b" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::ToggleSidebar));
                    }
                    "a" if mods.shift() && !self.has_overlay_open() => {
                        self.screen = Screen::Translate;
                        return self.update(Message::Translate(TranslateMsg::ToggleAssistantMode));
                    }
                    "l" if !self.has_overlay_open() => {
                        self.screen = Screen::Translate;
                        return self.update(Message::Translate(TranslateMsg::ToggleLookupDrawer));
                    }
                    "p" if mods.shift() && self.screen == Screen::Translate => {
                        return self.update(Message::Translate(TranslateMsg::RefreshPreview));
                    }
                    "u" if mods.shift() && self.screen == Screen::Translate => {
                        return self.update(Message::Translate(TranslateMsg::OpenPublishModal));
                    }
                    "z" if self.screen == Screen::Translate && !self.has_overlay_open() => {
                        return self.update(Message::Translate(TranslateMsg::Undo));
                    }
                    "y" if self.screen == Screen::Translate && !self.has_overlay_open() => {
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
                    if self.shortcuts_modal_open {
                        return self.update(Message::ToggleShortcutsModal);
                    }
                    if self.confirm_action.is_some() {
                        return self.update(Message::ConfirmDialogCancel);
                    }
                    if self.settings_open {
                        return self.update(Message::Settings(SettingsMsg::Close));
                    }
                    if self.queue_modal_open {
                        return self.update(Message::Translate(TranslateMsg::CloseQueueModal));
                    }
                    if self.publish_modal_open {
                        return self.update(Message::Translate(TranslateMsg::ClosePublishModal));
                    }
                    if self.find_open {
                        return self.update(Message::Translate(TranslateMsg::ToggleFindBar));
                    }
                    if self.renaming_path.is_some() {
                        return self.update(Message::Home(HomeMsg::CancelRenameFile));
                    }
                }
                keyboard::key::Named::ArrowUp if self.palette_open => {
                    return self.update(Message::PaletteMove(-1));
                }
                keyboard::key::Named::ArrowDown if self.palette_open => {
                    return self.update(Message::PaletteMove(1));
                }
                keyboard::key::Named::F1 => {
                    return self.update(Message::ToggleShortcutsModal);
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
        let p = Palette::for_theme(self.app_theme);

        let titlebar = self.view_titlebar(p);
        let bot_configured = self.settings.validate_bot_credentials().is_ok();

        let content: Element<'_, Message> = match self.screen {
            Screen::Home => view_home(HomeViewProps {
                palette: p,
                games: &self.games,
                checking_updates: self.checking_updates,
                stats: &self.stats,
                stats_loading: self.stats_loading,
                selected_chart_game: &self.selected_chart_game,
                calendar_events: &self.calendar_events,
                calendar_loading: self.calendar_loading,
                calendar_year: self.calendar_year,
                calendar_month: self.calendar_month,
                calendar_selected_date: self.calendar_selected_date,
                calendar_filter: &self.calendar_filter,
                recent_files: &self.recent_files,
                recent_search: &self.recent_search,
                renaming_path: self.renaming_path.as_deref(),
                rename_draft: &self.rename_draft,
                storage: &self.storage,
            })
            .map(Message::Home),
            Screen::Translate => {
                let effective_preview = if self.assistant_mode == AssistantViewMode::Off {
                    self.preview_mode
                } else {
                    PreviewMode::EditorOnly
                };

                let build_translate = || {
                    view_translate(TranslateViewProps {
                        palette: p,
                        app_theme: self.app_theme,
                        sidebar_open: self.sidebar_open,
                        tabs: &self.tabs,
                        active_tab_id: self.active_tab_id,
                        syntax_mode: self.syntax_mode,
                        word_wrap: self.word_wrap,
                        editor_font_size: self.editor_font_size,
                        editor_line_height: self.settings.line_height_scale(),
                        editor_font_family: self.settings.clean_font_family(),
                        preview_mode: effective_preview,
                        assistant_active: self.assistant_mode != AssistantViewMode::Off,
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
                    })
                    .map(Message::Translate)
                };

                let st_opt = self.active_tab().and_then(|t| t.assistant_state.as_ref());
                let build_assistant_pane = || {
                    let tab_title = self
                        .active_tab()
                        .map(|t| t.title.as_str())
                        .unwrap_or(sa::UNTITLED_SHORT);
                    let mode_strip = container(
                        row![
                            button(
                                row![
                                    Icon::Translate.view(14.0, p.text_secondary),
                                    text(sas::MODE_STRIP_EDITOR).font(theme::FONT_MEDIUM).size(theme::TEXT_META),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .padding([6, 11])
                            .on_press(Message::SetAssistantViewMode(AssistantViewMode::Off))
                            .style(theme::segmented_tab_btn(
                                p,
                                self.assistant_mode == AssistantViewMode::Off
                            )),
                            button(
                                row![
                                    Icon::Sparkles.view(14.0, p.accent),
                                    text(sas::MODE_STRIP_FULL).font(theme::FONT_MEDIUM).size(theme::TEXT_META),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .padding([6, 11])
                            .on_press(Message::SetAssistantViewMode(AssistantViewMode::Full))
                            .style(theme::segmented_tab_btn(
                                p,
                                self.assistant_mode == AssistantViewMode::Full
                            )),
                            button(
                                row![
                                    Icon::Columns.view(14.0, p.accent),
                                    text(sas::MODE_STRIP_SPLIT).font(theme::FONT_MEDIUM).size(theme::TEXT_META),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .padding([6, 11])
                            .on_press(Message::SetAssistantViewMode(AssistantViewMode::Split))
                            .style(theme::segmented_tab_btn(
                                p,
                                self.assistant_mode == AssistantViewMode::Split
                            )),
                            space::horizontal(),
                            text(tab_title).size(theme::TEXT_META).color(p.text_secondary),
                            button(
                                row![Icon::Save.view(14.0, p.text_primary), text(sc::SAVE).font(theme::FONT_MEDIUM).size(theme::TEXT_META)]
                                    .spacing(5)
                                    .align_y(Alignment::Center),
                            )
                            .padding([6, 11])
                            .on_press(Message::Translate(TranslateMsg::SaveActiveTab))
                            .style(theme::subtle_btn(p)),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .width(Fill)
                    .padding([6, 12])
                    .style(theme::chrome_bar_style(p));

                    let body = view_assistant(AssistantViewProps {
                        palette: p,
                        active_tab: self.assistant_tab,
                        scan: &self.assistant_scan,
                        drawer_open: self.lookup_drawer_open,
                        open_wikilinks: self.open_wikilinks,
                        open_infobox: self.open_infobox,
                        open_templates: self.open_templates,
                        open_auto_rules: self.open_auto_rules,
                        open_refs: self.open_refs,
                        has_backup_wikilink: st_opt.is_some_and(|s| s.backup_wikilink.is_some()),
                        has_backup_infobox: st_opt.is_some_and(|s| s.backup_infobox.is_some()),
                        has_backup_template: st_opt.is_some_and(|s| s.backup_template.is_some()),
                        has_backup_auto: st_opt.is_some_and(|s| s.backup_auto.is_some()),
                        has_backup_interwiki: st_opt.is_some_and(|s| s.backup_interwiki.is_some()),
                        has_backup_ref: st_opt.is_some_and(|s| s.backup_ref.is_some()),
                        has_backup_prose: st_opt.is_some_and(|s| s.backup_prose.is_some()),
                        has_backup_global: st_opt.is_some_and(|s| s.backup_global.is_some()),
                        new_iw_lang: &self.new_iw_lang,
                        new_iw_title: &self.new_iw_title,
                        dragging_pill: self.dragging_pill.as_ref(),
                    })
                    .map(Message::Assistant);

                    column![mode_strip, body].width(Fill).height(Fill)
                };

                let center: Element<'_, Message> = match self.assistant_mode {
                    AssistantViewMode::Off => build_translate(),
                    AssistantViewMode::Full => build_assistant_pane().into(),
                    AssistantViewMode::Split => row![
                        container(build_translate()).width(FillPortion(1)).height(Fill),
                        container(space::vertical().height(Fill))
                            .width(Length::Fixed(1.0))
                            .style(theme::divider_style(p)),
                        container(build_assistant_pane())
                            .width(FillPortion(1))
                            .height(Fill),
                    ]
                    .height(Fill)
                    .into(),
                };

                if self.lookup_drawer_open {
                    let empty_flags: &[LookupFlag] = &[];
                    let flags = st_opt
                        .map(|s| s.lookup_flags.as_slice())
                        .unwrap_or(empty_flags);
                    let active_flag_index = st_opt
                        .map(|s| s.active_lookup_flag_index)
                        .unwrap_or(-1);
                    let drawer = view_lookup_drawer(LookupDrawerProps {
                        palette: p,
                        active_tab: self.lookup_tab,
                        db_query: &self.db_query,
                        db_game: &self.db_game,
                        db_column: &self.db_column,
                        db_case_sensitive: self.db_case_sensitive,
                        db_page: self.db_page,
                        db_result: &self.db_result,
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
                    })
                    .map(Message::Lookup);

                    row![
                        container(center).width(Fill).height(Fill),
                        container(space::vertical().height(Fill))
                            .width(Length::Fixed(1.0))
                            .style(theme::divider_style(p)),
                        drawer,
                    ]
                    .height(Fill)
                    .into()
                } else {
                    center
                }
            }
        };

        let mut main_col = column![titlebar, container(content).width(Fill).height(Fill)].height(Fill);

        if let Some((ok, ref toast_msg)) = self.toast {
            let (bg, fg, icon) = if ok {
                (p.success_soft, p.success, Icon::Check)
            } else {
                (p.danger_soft, p.danger, Icon::Alert)
            };
            main_col = main_col.push(
                container(
                    row![
                        icon.view(14.0, fg),
                        text(toast_msg.as_str()).size(12).color(fg).width(Fill),
                        button(Icon::Close.view(13.0, fg))
                            .padding(4)
                            .on_press(Message::ClearToast)
                            .style(theme::ghost_btn(p, false)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([7, 16])
                .width(Fill)
                .style(theme::pill_badge_style(bg, fg, fg)),
            );
        }

        let base: Element<'_, Message> = container(main_col)
            .width(Fill)
            .height(Fill)
            .style(theme::app_shell_style(p))
            .into();

        let mut layers: Vec<Element<'_, Message>> = vec![base];

        if self.queue_modal_open {
            layers.push(
                view_queue_modal(p, &self.queue_input, &self.queue, self.queue_index)
                    .map(Message::Translate),
            );
        }

        if self.publish_modal_open {
            let (game, title_vi) = self
                .active_tab()
                .map(|t| (t.game.as_str(), t.title_vi.as_str()))
                .unwrap_or(("hsr", ""));
            layers.push(
                view_publish_modal(
                    p,
                    game,
                    title_vi,
                    &self.publish_summary,
                    &self.settings.bot_user,
                    bot_configured,
                    self.publish_checking,
                    self.publish_page_check.as_ref(),
                    self.publishing,
                    self.publish_feedback.as_ref(),
                )
                .map(Message::Translate),
            );
        }

        if self.settings_open {
            layers.push(
                view_settings_modal(
                    p,
                    self.app_theme,
                    self.settings_tab,
                    &self.settings_draft,
                    self.bot_verifying,
                    self.bot_status.as_ref(),
                    self.checking_app_update,
                    self.applying_app_update,
                    self.update_check_result.as_ref(),
                )
                .map(Message::Settings),
            );
        }

        if self.shortcuts_modal_open {
            layers.push(self.view_shortcuts_modal(p));
        }

        if let Some(ref action) = self.confirm_action {
            layers.push(self.view_confirm_modal(p, action));
        }

        if self.palette_open {
            layers.push(view_palette(
                p,
                &self.palette_query,
                self.palette_selected,
                Message::PaletteQueryChanged,
                Message::PaletteSubmit,
                Message::RunCommand,
                Message::ClosePalette,
            ));
        }

        stack(layers).width(Fill).height(Fill).into()
    }

    fn view_titlebar(&self, p: Palette) -> Element<'_, Message> {
        let logo = image(self.app_logo.clone())
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0));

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

        let nav_pills = row![
            button(
                row![
                    Icon::Home.view(
                        15.0,
                        if self.screen == Screen::Home {
                            p.accent
                        } else {
                            p.text_secondary
                        }
                    ),
                    text(sa::NAV_HOME)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .padding([6, 15])
            .on_press(Message::SwitchScreen(Screen::Home))
            .style(theme::segmented_tab_btn(p, self.screen == Screen::Home)),
            button(
                row![
                    Icon::Translate.view(
                        15.0,
                        if self.screen == Screen::Translate {
                            p.accent
                        } else {
                            p.text_secondary
                        }
                    ),
                    text(sa::NAV_TRANSLATE)
                        .font(theme::FONT_SEMIBOLD)
                        .size(theme::TEXT_CONTROL),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .padding([6, 15])
            .on_press(Message::SwitchScreen(Screen::Translate))
            .style(theme::segmented_tab_btn(p, self.screen == Screen::Translate)),
        ]
        .spacing(6);

        let cmd_trigger = button(
            row![
                Icon::Search.view(15.0, p.text_secondary),
                text(sa::CMD_QUICK_TRIGGER).font(theme::FONT_MEDIUM).size(theme::TEXT_META).color(p.text_secondary),
                container(text(sa::CMD_SHORTCUT_HINT).font(theme::FONT_MEDIUM).size(12).color(p.text_secondary))
                    .padding([2, 6])
                    .style(theme::pill_badge_style(p.bg_surface, p.border_strong, p.text_secondary)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([5, 11])
        .on_press(Message::TogglePalette)
        .style(theme::subtle_btn(p));

        let scale_pct = ((self.ui_scale * 100.0).round() as i32).to_string();
        let zoom_controls = row![
            button(text(sa::ZOOM_OUT).font(theme::FONT_SEMIBOLD).size(12.5))
                .padding([5, 7])
                .on_press(Message::UiScaleStep(-0.1))
                .style(theme::win_ctrl_btn(p, false)),
            button(
                text(strings::fmt(sa::ZOOM_PCT, &[("pct", &scale_pct)]))
                    .font(theme::FONT_MEDIUM)
                    .size(12.5),
            )
            .padding([5, 6])
            .on_press(Message::UiScaleReset)
            .style(theme::win_ctrl_btn(p, false)),
            button(text(sa::ZOOM_IN).font(theme::FONT_SEMIBOLD).size(12.5))
                .padding([5, 7])
                .on_press(Message::UiScaleStep(0.1))
                .style(theme::win_ctrl_btn(p, false)),
        ]
        .spacing(1)
        .align_y(Alignment::Center);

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

        let win_controls = row![
            cmd_trigger,
            zoom_controls,
            button(Icon::Keyboard.view(16.0, if self.shortcuts_modal_open { p.accent } else { p.text_secondary }))
                .padding([7, 8])
                .on_press(Message::ToggleShortcutsModal)
                .style(theme::win_ctrl_btn(p, false)),
            button(match self.app_theme {
                AppTheme::Dark => Icon::Sun.view(16.0, p.text_secondary),
                AppTheme::Light => Icon::Moon.view(16.0, p.text_secondary),
            })
            .padding([7, 8])
            .on_press(Message::ToggleTheme)
            .style(theme::win_ctrl_btn(p, false)),
            button(Icon::Settings.view(16.0, if self.settings_open { p.accent } else { p.text_secondary }))
                .padding([7, 8])
                .on_press(Message::OpenSettings(SettingsTab::System))
                .style(theme::win_ctrl_btn(p, false)),
            container(space::vertical().height(18))
                .width(Length::Fixed(1.0))
                .style(theme::divider_style(p)),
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

        container(
            row![
                drag_left,
                drag_spacer_l,
                nav_pills,
                drag_spacer_r,
                container(win_controls).padding([0, 10]),
            ]
            .height(Fill)
            .align_y(Alignment::Center),
        )
        .width(Fill)
        .height(Length::Fixed(46.0))
        .style(theme::chrome_bar_style(p))
        .into()
    }

    fn view_confirm_modal<'a>(&self, p: Palette, action: &ConfirmAction) -> Element<'a, Message> {
        let (title, body, confirm_label) = match action {
            ConfirmAction::DeleteGame(gid) => {
                let gup = gid.to_uppercase();
                (
                    strings::fmt(scf::DELETE_GAME_TITLE, &[("game", &gup)]),
                    scf::DELETE_GAME_BODY.to_string(),
                    scf::DELETE_GAME_BTN,
                )
            }
            ConfirmAction::DeleteFile { name, .. } => (
                strings::fmt(scf::DELETE_FILE_TITLE, &[("name", name)]),
                scf::DELETE_FILE_BODY.to_string(),
                scf::DELETE_FILE_BTN,
            ),
        };

        let dialog = container(
            column![
                row![
                    Icon::Alert.view(19.0, p.danger),
                    text(title)
                        .font(theme::FONT_BOLD)
                        .size(theme::TEXT_MODAL_TITLE)
                        .color(p.text_primary),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
                text(body).size(theme::TEXT_BODY).color(p.text_secondary),
                row![
                    space::horizontal(),
                    button(text(sc::CANCEL).font(theme::FONT_MEDIUM).size(theme::TEXT_CONTROL))
                        .padding([8, 15])
                        .on_press(Message::ConfirmDialogCancel)
                        .style(theme::subtle_btn(p)),
                    button(text(confirm_label).font(theme::FONT_SEMIBOLD).size(theme::TEXT_CONTROL))
                        .padding([8, 16])
                        .on_press(Message::ConfirmDialogAccept)
                        .style(theme::danger_btn(p)),
                ]
                .spacing(8),
            ]
            .spacing(16),
        )
        .width(Length::Fixed(480.0))
        .padding([20, 22])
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

    fn view_shortcuts_modal<'a>(&self, p: Palette) -> Element<'a, Message> {
        let items: &[(&str, &str)] = &[
            ("Ctrl + K", ssk::DESC_PALETTE),
            ("Ctrl + 1 / Ctrl + 2", ssk::DESC_SCREENS),
            ("Ctrl + Shift + A", ssk::DESC_ASSISTANT),
            ("Ctrl + L", ssk::DESC_LOOKUP),
            ("Ctrl + S / Ctrl + N", ssk::DESC_SAVE_NEW),
            ("Ctrl + F / Ctrl + H", ssk::DESC_FIND),
            ("Ctrl + Z / Ctrl + Y", ssk::DESC_UNDO_REDO),
            ("Ctrl + B", ssk::DESC_SIDEBAR),
            ("Ctrl + Shift + P", ssk::DESC_PREVIEW),
            ("Ctrl + Shift + U", ssk::DESC_PUBLISH),
            ("Ctrl + + / - / 0", ssk::DESC_EDITOR_ZOOM),
            ("Ctrl + Alt + + / - / 0", ssk::DESC_UI_SCALE),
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
            svc.fetch_events(&filter_game, force).await
        },
        Message::CalendarLoaded,
    )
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
