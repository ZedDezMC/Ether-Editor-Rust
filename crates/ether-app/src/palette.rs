use iced::widget::{
    button, column, container, mouse_area, opaque, row, scrollable, space, stack, text, text_input,
};
use iced::{Alignment, Element, Fill, Length};

use ether_core::strings::{self, common as sc, palette as sp};

use crate::anim::ModalAnim;
use crate::icons::Icon;
use crate::motion_box::MotionBox;
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaletteCategory {
    #[default]
    All,
    FileTab,
    EditFandom,
    ViewNav,
    DataSys,
}

impl PaletteCategory {
    pub fn matches(self, category: &str) -> bool {
        match self {
            Self::All => true,
            Self::FileTab => category == CAT_FILE_TAB,
            Self::EditFandom => category == CAT_EDIT_FANDOM,
            Self::ViewNav => category == CAT_VIEW_NAV,
            Self::DataSys => category == CAT_DATA_SYS,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => sc::ALL,
            Self::FileTab => CAT_FILE_TAB,
            Self::EditFandom => CAT_EDIT_FANDOM,
            Self::ViewNav => CAT_VIEW_NAV,
            Self::DataSys => CAT_DATA_SYS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandScope {
    Global,
    Home,
    Translate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandId {
    GoHome,
    GoTranslate,
    OpenProjectFile,
    OpenSettingsSystem,
    OpenSettingsBot,
    ToggleTheme,
    RefreshDashboard,
    CheckGameUpdates,
    DownloadGenshin,
    DownloadHsr,
    DownloadZzz,
    JumpCalendarToday,
    NewTab,
    SaveActiveTab,
    SaveActiveTabAs,
    FetchWikiEn,
    OpenPublishModal,
    RunQaLint,
    OpenQueueModal,
    ToggleFindBar,
    PreviewModeEditor,
    PreviewModeSplit,
    PreviewModeFull,
    RefreshPreview,
    ToggleSidebar,
    ToggleAssistant,
    ToggleLookupDrawer,
    ToggleFocusMode,
    CheckAppUpdate,
    OpenLogFile,
    OpenAppFolder,
    OpenShortcutsModal,
    OpenOnboarding,
    OpenGuides,
    OpenCredits,
    ExitApp,
}

#[derive(Debug, Clone)]
pub struct CommandItem {
    pub id: CommandId,
    pub scope: CommandScope,
    pub label: &'static str,
    pub category: &'static str,
    pub keywords: &'static str,
    pub shortcut: &'static str,
    pub icon: Icon,
}

const CAT_FILE_TAB: &str = sp::CAT_FILE_TAB;
const CAT_EDIT_FANDOM: &str = sp::CAT_EDIT_FANDOM;
const CAT_VIEW_NAV: &str = sp::CAT_VIEW_NAV;
const CAT_DATA_SYS: &str = sp::CAT_DATA_SYS;

pub const ALL_COMMANDS: &[CommandItem] = &[
    CommandItem {
        id: CommandId::GoHome,
        scope: CommandScope::Global,
        label: sp::CMD_GO_HOME,
        category: CAT_VIEW_NAV,
        keywords: "home dashboard trang chu tong quan",
        shortcut: "Ctrl+1",
        icon: Icon::Home,
    },
    CommandItem {
        id: CommandId::GoTranslate,
        scope: CommandScope::Global,
        label: sp::CMD_GO_TRANSLATE,
        category: CAT_VIEW_NAV,
        keywords: "translate editor wikitext dich thuat soan thao",
        shortcut: "Ctrl+2",
        icon: Icon::Translate,
    },
    CommandItem {
        id: CommandId::OpenProjectFile,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_PROJECT_FILE,
        category: CAT_FILE_TAB,
        keywords: "open file json wikitext mo tep du an",
        shortcut: "Ctrl+O",
        icon: Icon::File,
    },
    CommandItem {
        id: CommandId::OpenSettingsSystem,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_SETTINGS_SYSTEM,
        category: CAT_DATA_SYS,
        keywords: "settings preferences font autosave discord rpc cai dat",
        shortcut: "Ctrl+,",
        icon: Icon::Settings,
    },
    CommandItem {
        id: CommandId::OpenSettingsBot,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_SETTINGS_BOT,
        category: CAT_EDIT_FANDOM,
        keywords: "bot password publish login fandom wiki dang bai xac thuc",
        shortcut: "",
        icon: Icon::Key,
    },
    CommandItem {
        id: CommandId::ToggleTheme,
        scope: CommandScope::Global,
        label: sp::CMD_TOGGLE_THEME,
        category: CAT_VIEW_NAV,
        keywords: "theme dark light appearance giao dien sang toi",
        shortcut: "Ctrl+Shift+T",
        icon: Icon::Sun,
    },
    CommandItem {
        id: CommandId::RefreshDashboard,
        scope: CommandScope::Home,
        label: sp::CMD_REFRESH_DASHBOARD,
        category: CAT_DATA_SYS,
        keywords: "refresh reload stats calendar chart lam moi thong ke lich",
        shortcut: "F5",
        icon: Icon::Refresh,
    },
    CommandItem {
        id: CommandId::CheckGameUpdates,
        scope: CommandScope::Home,
        label: sp::CMD_CHECK_GAME_UPDATES,
        category: CAT_DATA_SYS,
        keywords: "update version git dimbreath check kiem tra cap nhat",
        shortcut: "",
        icon: Icon::Database,
    },
    CommandItem {
        id: CommandId::DownloadGenshin,
        scope: CommandScope::Home,
        label: sp::CMD_DOWNLOAD_GENSHIN,
        category: CAT_DATA_SYS,
        keywords: "download import genshin impact gi tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::DownloadHsr,
        scope: CommandScope::Home,
        label: sp::CMD_DOWNLOAD_HSR,
        category: CAT_DATA_SYS,
        keywords: "download import honkai star rail hsr tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::DownloadZzz,
        scope: CommandScope::Home,
        label: sp::CMD_DOWNLOAD_ZZZ,
        category: CAT_DATA_SYS,
        keywords: "download import zenless zone zero zzz tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::JumpCalendarToday,
        scope: CommandScope::Home,
        label: sp::CMD_JUMP_CALENDAR_TODAY,
        category: CAT_DATA_SYS,
        keywords: "calendar today hom nay lich su kien",
        shortcut: "",
        icon: Icon::Calendar,
    },
    CommandItem {
        id: CommandId::NewTab,
        scope: CommandScope::Translate,
        label: sp::CMD_NEW_TAB,
        category: CAT_FILE_TAB,
        keywords: "new tab tao tab moi editor",
        shortcut: "Ctrl+N",
        icon: Icon::Plus,
    },
    CommandItem {
        id: CommandId::SaveActiveTab,
        scope: CommandScope::Translate,
        label: sp::CMD_SAVE_ACTIVE_TAB,
        category: CAT_FILE_TAB,
        keywords: "save file luu bai viet json",
        shortcut: "Ctrl+S",
        icon: Icon::Save,
    },
    CommandItem {
        id: CommandId::SaveActiveTabAs,
        scope: CommandScope::Translate,
        label: sp::CMD_SAVE_ACTIVE_TAB_AS,
        category: CAT_FILE_TAB,
        keywords: "save as luu nhu tep moi json",
        shortcut: "Ctrl+Shift+S",
        icon: Icon::Save,
    },
    CommandItem {
        id: CommandId::FetchWikiEn,
        scope: CommandScope::Translate,
        label: sp::CMD_FETCH_WIKI_EN,
        category: CAT_EDIT_FANDOM,
        keywords: "fetch download wiki en tai bai viet ma nguon",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::OpenPublishModal,
        scope: CommandScope::Translate,
        label: sp::CMD_OPEN_PUBLISH_MODAL,
        category: CAT_EDIT_FANDOM,
        keywords: "publish upload dang bai xuat ban wiki vi bot",
        shortcut: "Ctrl+Shift+U",
        icon: Icon::Upload,
    },
    CommandItem {
        id: CommandId::RunQaLint,
        scope: CommandScope::Translate,
        label: sp::CMD_RUN_QA_LINT,
        category: CAT_EDIT_FANDOM,
        keywords: "qa lint check kiem tra loi wikitext",
        shortcut: "",
        icon: Icon::Alert,
    },
    CommandItem {
        id: CommandId::OpenQueueModal,
        scope: CommandScope::Translate,
        label: sp::CMD_OPEN_QUEUE_MODAL,
        category: CAT_FILE_TAB,
        keywords: "queue batch navbox hang doi dich nhieu bai",
        shortcut: "",
        icon: Icon::List,
    },
    CommandItem {
        id: CommandId::ToggleFindBar,
        scope: CommandScope::Translate,
        label: sp::CMD_TOGGLE_FIND_BAR,
        category: CAT_EDIT_FANDOM,
        keywords: "find replace search tim kiem thay the",
        shortcut: "Ctrl+F",
        icon: Icon::Search,
    },
    CommandItem {
        id: CommandId::PreviewModeSplit,
        scope: CommandScope::Translate,
        label: sp::CMD_PREVIEW_SPLIT,
        category: CAT_VIEW_NAV,
        keywords: "preview split side by side chia doi xem truoc fandom",
        shortcut: "",
        icon: Icon::Columns,
    },
    CommandItem {
        id: CommandId::PreviewModeFull,
        scope: CommandScope::Translate,
        label: sp::CMD_PREVIEW_FULL,
        category: CAT_VIEW_NAV,
        keywords: "preview full toggle xem truoc toan khung fandom",
        shortcut: "",
        icon: Icon::Eye,
    },
    CommandItem {
        id: CommandId::PreviewModeEditor,
        scope: CommandScope::Translate,
        label: sp::CMD_PREVIEW_EDITOR,
        category: CAT_VIEW_NAV,
        keywords: "editor only dong xem truoc soan thao",
        shortcut: "",
        icon: Icon::Translate,
    },
    CommandItem {
        id: CommandId::RefreshPreview,
        scope: CommandScope::Translate,
        label: sp::CMD_REFRESH_PREVIEW,
        category: CAT_VIEW_NAV,
        keywords: "refresh preview parse lam moi xem truoc",
        shortcut: "Ctrl+Shift+P",
        icon: Icon::Refresh,
    },
    CommandItem {
        id: CommandId::ToggleSidebar,
        scope: CommandScope::Translate,
        label: sp::CMD_TOGGLE_SIDEBAR,
        category: CAT_VIEW_NAV,
        keywords: "sidebar toggle an hien thanh ben",
        shortcut: "Ctrl+\\",
        icon: Icon::Sidebar,
    },
    CommandItem {
        id: CommandId::ToggleFocusMode,
        scope: CommandScope::Translate,
        label: sp::CMD_TOGGLE_FOCUS_MODE,
        category: CAT_VIEW_NAV,
        keywords: "focus mode fullscreen zen tap trung an thanh cong cu f11",
        shortcut: "F11",
        icon: Icon::Maximize,
    },
    CommandItem {
        id: CommandId::ToggleAssistant,
        scope: CommandScope::Translate,
        label: sp::CMD_TOGGLE_ASSISTANT,
        category: CAT_EDIT_FANDOM,
        keywords: "assistant tro ly dich wikilink infobox template prose pill",
        shortcut: "Ctrl+Shift+A",
        icon: Icon::Sparkles,
    },
    CommandItem {
        id: CommandId::ToggleLookupDrawer,
        scope: CommandScope::Translate,
        label: sp::CMD_TOGGLE_LOOKUP_DRAWER,
        category: CAT_EDIT_FANDOM,
        keywords: "lookup db sqlite glossary dictionary bulk prompt tra cuu tu dien gom cum",
        shortcut: "Ctrl+L",
        icon: Icon::Book,
    },
    CommandItem {
        id: CommandId::CheckAppUpdate,
        scope: CommandScope::Global,
        label: sp::CMD_CHECK_APP_UPDATE,
        category: CAT_DATA_SYS,
        keywords: "update release github version cap nhat ung dung",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::OpenLogFile,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_LOG_FILE,
        category: CAT_DATA_SYS,
        keywords: "log nhat ky debug loi file",
        shortcut: "",
        icon: Icon::File,
    },
    CommandItem {
        id: CommandId::OpenAppFolder,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_APP_FOLDER,
        category: CAT_DATA_SYS,
        keywords: "folder directory explorer thu muc du an",
        shortcut: "",
        icon: Icon::ExternalLink,
    },
    CommandItem {
        id: CommandId::OpenShortcutsModal,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_SHORTCUTS_MODAL,
        category: CAT_DATA_SYS,
        keywords: "shortcuts help keymap phim tat tro giup f1",
        shortcut: "F1",
        icon: Icon::Keyboard,
    },
    CommandItem {
        id: CommandId::OpenOnboarding,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_ONBOARDING,
        category: CAT_DATA_SYS,
        keywords: "onboarding welcome setup wizard webview2 huong dan thiet lap ban dau",
        shortcut: "",
        icon: Icon::Sparkles,
    },
    CommandItem {
        id: CommandId::OpenGuides,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_GUIDES,
        category: CAT_DATA_SYS,
        keywords: "guides curriculum docs tutorial botpassword webview2 giao trinh huong dan tai lieu",
        shortcut: "",
        icon: Icon::Book,
    },
    CommandItem {
        id: CommandId::OpenCredits,
        scope: CommandScope::Global,
        label: sp::CMD_OPEN_CREDITS,
        category: CAT_DATA_SYS,
        keywords: "credits about authors license mit ghi cong gioi thieu tac gia dong gop",
        shortcut: "",
        icon: Icon::Sparkles,
    },
    CommandItem {
        id: CommandId::ExitApp,
        scope: CommandScope::Global,
        label: sp::CMD_EXIT_APP,
        category: CAT_DATA_SYS,
        keywords: "exit quit close thoat dong ung dung",
        shortcut: "Alt+F4",
        icon: Icon::Close,
    },
];

/// Strips Vietnamese diacritics and folds to ASCII lowercase so queries like
/// `"dang bai"`, `"cai dat"`, `"giao dien"` match both Vietnamese labels and English keywords.
pub fn normalize_vn(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ấ' | 'ầ'
            | 'ẩ' | 'ẫ' | 'ậ' | 'Á' | 'À' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ắ' | 'Ằ' | 'Ẳ' | 'Ẵ' | 'Ặ'
            | 'Â' | 'Ấ' | 'Ầ' | 'Ẩ' | 'Ẫ' | 'Ậ' => 'a',
            'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' | 'É' | 'È' | 'Ẻ'
            | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ế' | 'Ề' | 'Ể' | 'Ễ' | 'Ệ' => 'e',
            'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' | 'Í' | 'Ì' | 'Ỉ' | 'Ĩ' | 'Ị' => 'i',
            'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ'
            | 'ở' | 'ỡ' | 'ợ' | 'Ó' | 'Ò' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ố' | 'Ồ' | 'Ổ' | 'Ỗ' | 'Ộ'
            | 'Ơ' | 'Ớ' | 'Ờ' | 'Ở' | 'Ỡ' | 'Ợ' => 'o',
            'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' | 'Ú' | 'Ù' | 'Ủ'
            | 'Ũ' | 'Ụ' | 'Ư' | 'Ứ' | 'Ừ' | 'Ử' | 'Ữ' | 'Ự' => 'u',
            'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ý' | 'Ỳ' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'y',
            'đ' | 'Đ' => 'd',
            other => other.to_ascii_lowercase(),
        };
        out.push(mapped);
    }
    out
}

pub fn filter_commands(
    query: &str,
    is_translate: bool,
    cat_filter: PaletteCategory,
) -> Vec<&'static CommandItem> {
    let q = normalize_vn(query.trim());
    let tokens: Vec<&str> = q.split_whitespace().collect();
    let mut items: Vec<&'static CommandItem> = ALL_COMMANDS
        .iter()
        .filter(|cmd| cat_filter.matches(cmd.category))
        .filter(|cmd| {
            if tokens.is_empty() {
                return true;
            }
            let haystack = format!(
                "{} {} {}",
                normalize_vn(cmd.label),
                normalize_vn(cmd.category),
                cmd.keywords
            );
            tokens.iter().all(|tok| haystack.contains(tok))
        })
        .collect();

    items.sort_by_key(|cmd| {
        let cat_rank = if is_translate {
            match cmd.category {
                CAT_EDIT_FANDOM => 0,
                CAT_FILE_TAB => 1,
                CAT_VIEW_NAV => 2,
                _ => 3,
            }
        } else {
            match cmd.category {
                CAT_DATA_SYS => 0,
                CAT_VIEW_NAV => 1,
                CAT_FILE_TAB => 2,
                _ => 3,
            }
        };
        let scope_rank = match (is_translate, cmd.scope) {
            (true, CommandScope::Translate) | (false, CommandScope::Home) => 0,
            (_, CommandScope::Global) => 1,
            _ => 2,
        };
        (cat_rank, scope_rank)
    });
    items
}

pub fn palette_input_id() -> iced::widget::Id {
    iced::widget::Id::new("command_palette_input")
}

#[allow(clippy::too_many_arguments)]
pub fn view_palette<'a, M: Clone + 'static>(
    p: Palette,
    anim: ModalAnim,
    reduced: bool,
    highlight_pos: f32,
    is_translate: bool,
    cat_filter: PaletteCategory,
    query: &'a str,
    selected_idx: usize,
    on_input: impl Fn(String) -> M + 'a,
    on_cat_select: impl Fn(PaletteCategory) -> M + 'a,
    on_submit: M,
    on_select: impl Fn(CommandId) -> M + 'a,
    on_close: M,
) -> Element<'a, M> {
    let p_fade = p.with_alpha(anim.alpha());
    let matches = filter_commands(query, is_translate, cat_filter);

    let search_bar = row![
        Icon::Search.view(18.0, p_fade.text_secondary),
        text_input(sp::SEARCH_PLACEHOLDER, query)
            .id(palette_input_id())
            .on_input(on_input)
            .on_submit(on_submit)
            .padding([11, 10])
            .size(15.5)
            .style(theme::input_style(p_fade)),
        button(Icon::Close.view(17.0, p_fade.text_secondary))
            .on_press(on_close.clone())
            .padding(7)
            .style(theme::ghost_btn(p_fade, false)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let cat_order: &[PaletteCategory] = if is_translate {
        &[
            PaletteCategory::All,
            PaletteCategory::EditFandom,
            PaletteCategory::FileTab,
            PaletteCategory::ViewNav,
            PaletteCategory::DataSys,
        ]
    } else {
        &[
            PaletteCategory::All,
            PaletteCategory::DataSys,
            PaletteCategory::ViewNav,
            PaletteCategory::FileTab,
            PaletteCategory::EditFandom,
        ]
    };
    let mut cat_row = row![].spacing(6).align_y(Alignment::Center);
    for &cat in cat_order {
        let active = cat == cat_filter;
        cat_row = cat_row.push(
            button(
                text(cat.label())
                    .font(if active { theme::FONT_SEMIBOLD } else { theme::FONT_MEDIUM })
                    .size(12.0)
                    .wrapping(text::Wrapping::None)
                    .color(if active { p_fade.accent } else { p_fade.text_secondary }),
            )
            .padding([4, 10])
            .on_press(on_cat_select(cat))
            .style(theme::ghost_btn(p_fade, active)),
        );
    }

    let list_body: Element<'a, M> = if matches.is_empty() {
        container(
            text(sp::EMPTY_MATCHES)
                .size(theme::TEXT_BODY)
                .color(p_fade.text_secondary),
        )
        .padding([20, 12])
        .into()
    } else {
        let mut list_col = column![].spacing(4);
        let mut last_cat: Option<&'static str> = None;
        for (idx, cmd) in matches.iter().enumerate() {
            if cat_filter == PaletteCategory::All && last_cat != Some(cmd.category) {
                if last_cat.is_some() {
                    list_col = list_col.push(space::vertical().height(4));
                }
                list_col = list_col.push(
                    container(
                        text(cmd.category)
                            .font(theme::FONT_SEMIBOLD)
                            .size(11.5)
                            .color(p_fade.text_muted),
                    )
                    .padding([4, 12]),
                );
                last_cat = Some(cmd.category);
            }
            let is_sel = idx == selected_idx;
            let icon_color = if is_sel { p_fade.accent } else { p_fade.text_secondary };
            let mut row_content = row![
                cmd.icon.view(17.0, icon_color),
                text(cmd.label)
                    .font(theme::FONT_MEDIUM)
                    .size(theme::TEXT_BODY)
                    .color(p_fade.text_primary),
                space::horizontal(),
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            if !cmd.shortcut.is_empty() {
                row_content = row_content.push(
                    container(
                        text(cmd.shortcut)
                            .font(theme::FONT_MEDIUM)
                            .size(theme::TEXT_META)
                            .color(p_fade.text_secondary),
                    )
                    .padding([3, 9])
                    .style(theme::pill_badge_style(
                        p_fade.bg_elevated,
                        p_fade.border_strong,
                        p_fade.text_secondary,
                    )),
                );
            }

            list_col = list_col.push(
                button(row_content)
                    .width(Fill)
                    .height(Length::Fixed(42.0))
                    .padding([6, 12])
                    .on_press(on_select(cmd.id))
                    .style(theme::palette_row_btn(p_fade, is_sel)),
            );
        }
        let _ = highlight_pos;
        list_col.into()
    };

    let cnt_s = matches.len().to_string();
    let footer = row![
        text(sp::FOOTER_HINTS)
            .size(theme::TEXT_META)
            .color(p_fade.text_secondary),
        space::horizontal(),
        text(strings::fmt(sp::FOOTER_COUNT, &[("count", &cnt_s)]))
            .font(theme::FONT_MEDIUM)
            .size(theme::TEXT_META)
            .color(p_fade.text_secondary),
    ]
    .padding([8, 14]);

    let dialog = container(
        column![
            container(search_bar).padding([12, 14]),
            container(cat_row).padding([0, 14]),
            space::vertical().height(8),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p_fade)),
            scrollable(container(list_body).padding([8, 10]))
                .height(Length::Fixed(370.0))
                .style(theme::thin_scrollable(p_fade)),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p_fade)),
            footer,
        ],
    )
    .width(Length::Fixed(640.0))
    .style(theme::modal_style(p_fade));

    let animated_dialog: Element<'a, M> = MotionBox::new(dialog)
        .scale(anim.scale(reduced))
        .offset(0.0, anim.offset_y(-10.0, reduced))
        .into();

    // Clicking backdrop closes palette; clicking inside dialog does not close.
    let backdrop = mouse_area(
        container(space::horizontal())
            .width(Fill)
            .height(Fill)
            .style(theme::backdrop_style(p_fade)),
    )
    .on_press(on_close);

    let foreground = column![
        space::vertical().height(72),
        opaque(animated_dialog),
        space::vertical().height(Fill),
    ]
    .width(Fill)
    .align_x(Alignment::Center);

    stack![backdrop, foreground].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matches_vietnamese_no_accents_and_english() {
        assert_eq!(normalize_vn("Đổi Giao Diện Sáng/Tối"), "doi giao dien sang/toi");
        assert!(filter_commands("dang bai", true, PaletteCategory::All).iter().any(|c| c.id == CommandId::OpenSettingsBot));
        assert!(filter_commands("publish", true, PaletteCategory::All).iter().any(|c| c.id == CommandId::OpenSettingsBot));
        assert!(filter_commands("cai dat", false, PaletteCategory::All).iter().any(|c| c.id == CommandId::OpenSettingsSystem));
        assert!(filter_commands("theme", false, PaletteCategory::All).iter().any(|c| c.id == CommandId::ToggleTheme));
        assert!(filter_commands("tai hsr", false, PaletteCategory::All).iter().any(|c| c.id == CommandId::DownloadHsr));
        assert!(filter_commands("tro ly", true, PaletteCategory::All).iter().any(|c| c.id == CommandId::ToggleAssistant));
        assert!(filter_commands("tu dien", true, PaletteCategory::All).iter().any(|c| c.id == CommandId::ToggleLookupDrawer));
        assert!(filter_commands("phim tat", false, PaletteCategory::All).iter().any(|c| c.id == CommandId::OpenShortcutsModal));
    }
}
