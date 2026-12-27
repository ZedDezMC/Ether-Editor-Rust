use iced::widget::{button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Fill, Length};

use ether_core::strings::{self, palette as sp};

use crate::anim::ModalAnim;
use crate::icons::Icon;
use crate::motion_box::{MotionBox, vertical_highlight_track};
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandId {
    GoHome,
    GoTranslate,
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
    FetchWikiEn,
    OpenPublishModal,
    OpenQueueModal,
    ToggleFindBar,
    PreviewModeEditor,
    PreviewModeSplit,
    PreviewModeFull,
    RefreshPreview,
    ToggleSidebar,
    ToggleAssistant,
    ToggleLookupDrawer,
    CheckAppUpdate,
    OpenShortcutsModal,
    OpenOnboarding,
    OpenGuides,
    OpenCredits,
}

#[derive(Debug, Clone)]
pub struct CommandItem {
    pub id: CommandId,
    pub label: &'static str,
    pub category: &'static str,
    pub keywords: &'static str,
    pub shortcut: &'static str,
    pub icon: Icon,
}

pub const ALL_COMMANDS: &[CommandItem] = &[
    CommandItem {
        id: CommandId::GoHome,
        label: sp::CMD_GO_HOME,
        category: sp::CAT_NAVIGATION,
        keywords: "home dashboard trang chu tong quan",
        shortcut: "Ctrl+1",
        icon: Icon::Home,
    },
    CommandItem {
        id: CommandId::GoTranslate,
        label: sp::CMD_GO_TRANSLATE,
        category: sp::CAT_NAVIGATION,
        keywords: "translate editor wikitext dich thuat soan thao",
        shortcut: "Ctrl+2",
        icon: Icon::Translate,
    },
    CommandItem {
        id: CommandId::OpenSettingsSystem,
        label: sp::CMD_OPEN_SETTINGS_SYSTEM,
        category: sp::CAT_SETTINGS,
        keywords: "settings preferences font autosave discord rpc cai dat",
        shortcut: "Ctrl+,",
        icon: Icon::Settings,
    },
    CommandItem {
        id: CommandId::OpenSettingsBot,
        label: sp::CMD_OPEN_SETTINGS_BOT,
        category: sp::CAT_FANDOM,
        keywords: "bot password publish login fandom wiki dang bai xac thuc",
        shortcut: "",
        icon: Icon::Key,
    },
    CommandItem {
        id: CommandId::ToggleTheme,
        label: sp::CMD_TOGGLE_THEME,
        category: sp::CAT_APPEARANCE,
        keywords: "theme dark light appearance giao dien sang toi",
        shortcut: "Ctrl+Shift+T",
        icon: Icon::Sun,
    },
    CommandItem {
        id: CommandId::RefreshDashboard,
        label: sp::CMD_REFRESH_DASHBOARD,
        category: sp::CAT_DATA,
        keywords: "refresh reload stats calendar chart lam moi thong ke lich",
        shortcut: "F5",
        icon: Icon::Refresh,
    },
    CommandItem {
        id: CommandId::CheckGameUpdates,
        label: sp::CMD_CHECK_GAME_UPDATES,
        category: sp::CAT_GAME_DATA,
        keywords: "update version git dimbreath check kiem tra cap nhat",
        shortcut: "",
        icon: Icon::Database,
    },
    CommandItem {
        id: CommandId::DownloadGenshin,
        label: sp::CMD_DOWNLOAD_GENSHIN,
        category: sp::CAT_GAME_DATA,
        keywords: "download import genshin impact gi tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::DownloadHsr,
        label: sp::CMD_DOWNLOAD_HSR,
        category: sp::CAT_GAME_DATA,
        keywords: "download import honkai star rail hsr tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::DownloadZzz,
        label: sp::CMD_DOWNLOAD_ZZZ,
        category: sp::CAT_GAME_DATA,
        keywords: "download import zenless zone zero zzz tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::JumpCalendarToday,
        label: sp::CMD_JUMP_CALENDAR_TODAY,
        category: sp::CAT_CALENDAR,
        keywords: "calendar today hom nay lich su kien",
        shortcut: "",
        icon: Icon::Calendar,
    },
    CommandItem {
        id: CommandId::NewTab,
        label: sp::CMD_NEW_TAB,
        category: sp::CAT_TRANSLATE,
        keywords: "new tab tao tab moi editor",
        shortcut: "Ctrl+N",
        icon: Icon::Plus,
    },
    CommandItem {
        id: CommandId::SaveActiveTab,
        label: sp::CMD_SAVE_ACTIVE_TAB,
        category: sp::CAT_TRANSLATE,
        keywords: "save file luu bai viet json",
        shortcut: "Ctrl+S",
        icon: Icon::Save,
    },
    CommandItem {
        id: CommandId::FetchWikiEn,
        label: sp::CMD_FETCH_WIKI_EN,
        category: sp::CAT_FANDOM,
        keywords: "fetch download wiki en tai bai viet ma nguon",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::OpenPublishModal,
        label: sp::CMD_OPEN_PUBLISH_MODAL,
        category: sp::CAT_FANDOM,
        keywords: "publish upload dang bai xuat ban wiki vi bot",
        shortcut: "Ctrl+Shift+U",
        icon: Icon::Upload,
    },
    CommandItem {
        id: CommandId::OpenQueueModal,
        label: sp::CMD_OPEN_QUEUE_MODAL,
        category: sp::CAT_TRANSLATE,
        keywords: "queue batch navbox hang doi dich nhieu bai",
        shortcut: "",
        icon: Icon::List,
    },
    CommandItem {
        id: CommandId::ToggleFindBar,
        label: sp::CMD_TOGGLE_FIND_BAR,
        category: sp::CAT_EDITOR,
        keywords: "find replace search tim kiem thay the",
        shortcut: "Ctrl+F",
        icon: Icon::Search,
    },
    CommandItem {
        id: CommandId::PreviewModeSplit,
        label: sp::CMD_PREVIEW_SPLIT,
        category: sp::CAT_PREVIEW,
        keywords: "preview split side by side chia doi xem truoc fandom",
        shortcut: "",
        icon: Icon::Columns,
    },
    CommandItem {
        id: CommandId::PreviewModeFull,
        label: sp::CMD_PREVIEW_FULL,
        category: sp::CAT_PREVIEW,
        keywords: "preview full toggle xem truoc toan khung fandom",
        shortcut: "",
        icon: Icon::Eye,
    },
    CommandItem {
        id: CommandId::PreviewModeEditor,
        label: sp::CMD_PREVIEW_EDITOR,
        category: sp::CAT_PREVIEW,
        keywords: "editor only dong xem truoc soan thao",
        shortcut: "",
        icon: Icon::Translate,
    },
    CommandItem {
        id: CommandId::RefreshPreview,
        label: sp::CMD_REFRESH_PREVIEW,
        category: sp::CAT_PREVIEW,
        keywords: "refresh preview parse lam moi xem truoc",
        shortcut: "Ctrl+Shift+P",
        icon: Icon::Refresh,
    },
    CommandItem {
        id: CommandId::ToggleSidebar,
        label: sp::CMD_TOGGLE_SIDEBAR,
        category: sp::CAT_APPEARANCE,
        keywords: "sidebar toggle an hien thanh ben",
        shortcut: "Ctrl+B",
        icon: Icon::Sidebar,
    },
    CommandItem {
        id: CommandId::ToggleAssistant,
        label: sp::CMD_TOGGLE_ASSISTANT,
        category: sp::CAT_ASSISTANT,
        keywords: "assistant tro ly dich wikilink infobox template prose pill",
        shortcut: "Ctrl+Shift+A",
        icon: Icon::Sparkles,
    },
    CommandItem {
        id: CommandId::ToggleLookupDrawer,
        label: sp::CMD_TOGGLE_LOOKUP_DRAWER,
        category: sp::CAT_LOOKUP,
        keywords: "lookup db sqlite glossary dictionary bulk prompt tra cuu tu dien gom cum",
        shortcut: "Ctrl+L",
        icon: Icon::Book,
    },
    CommandItem {
        id: CommandId::CheckAppUpdate,
        label: sp::CMD_CHECK_APP_UPDATE,
        category: sp::CAT_SYSTEM,
        keywords: "update release github version cap nhat ung dung",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::OpenShortcutsModal,
        label: sp::CMD_OPEN_SHORTCUTS_MODAL,
        category: sp::CAT_HELP,
        keywords: "shortcuts help keymap phim tat tro giup f1",
        shortcut: "F1",
        icon: Icon::Keyboard,
    },
    CommandItem {
        id: CommandId::OpenOnboarding,
        label: sp::CMD_OPEN_ONBOARDING,
        category: sp::CAT_HELP,
        keywords: "onboarding welcome setup wizard webview2 huong dan thiet lap ban dau",
        shortcut: "",
        icon: Icon::Sparkles,
    },
    CommandItem {
        id: CommandId::OpenGuides,
        label: sp::CMD_OPEN_GUIDES,
        category: sp::CAT_HELP,
        keywords: "guides curriculum docs tutorial botpassword webview2 giao trinh huong dan tai lieu",
        shortcut: "",
        icon: Icon::Book,
    },
    CommandItem {
        id: CommandId::OpenCredits,
        label: sp::CMD_OPEN_CREDITS,
        category: sp::CAT_HELP,
        keywords: "credits about authors license mit ghi cong gioi thieu tac gia dong gop",
        shortcut: "",
        icon: Icon::Sparkles,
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

pub fn filter_commands(query: &str) -> Vec<&'static CommandItem> {
    let q = normalize_vn(query.trim());
    if q.is_empty() {
        return ALL_COMMANDS.iter().collect();
    }
    let tokens: Vec<&str> = q.split_whitespace().collect();
    ALL_COMMANDS
        .iter()
        .filter(|cmd| {
            let haystack = format!(
                "{} {} {}",
                normalize_vn(cmd.label),
                normalize_vn(cmd.category),
                cmd.keywords
            );
            tokens.iter().all(|tok| haystack.contains(tok))
        })
        .collect()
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
    query: &'a str,
    selected_idx: usize,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: M,
    on_select: impl Fn(CommandId) -> M + 'a,
    on_close: M,
) -> Element<'a, M> {
    let p_fade = p.with_alpha(anim.alpha());
    let matches = filter_commands(query);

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
        for (idx, cmd) in matches.iter().enumerate() {
            let is_sel = idx == selected_idx;
            let icon_color = if is_sel { p_fade.accent } else { p_fade.text_secondary };
            let mut row_content = row![
                cmd.icon.view(17.0, icon_color),
                column![
                    text(cmd.label)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_BODY)
                        .color(p_fade.text_primary),
                    text(cmd.category)
                        .size(theme::TEXT_META)
                        .color(p_fade.text_secondary),
                ]
                .spacing(2),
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
                    .height(Length::Fixed(52.0))
                    .padding([6, 12])
                    .on_press(on_select(cmd.id))
                    .style(theme::palette_row_btn(p_fade, is_sel)),
            );
        }
        vertical_highlight_track(p_fade, highlight_pos, 52.0, 4.0, list_col)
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
    container(
        column![
            space::vertical().height(72),
            animated_dialog,
            space::vertical().height(Fill),
        ]
        .width(Fill)
        .align_x(Alignment::Center),
    )
    .width(Fill)
    .height(Fill)
    .style(theme::backdrop_style(p_fade))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matches_vietnamese_no_accents_and_english() {
        assert_eq!(normalize_vn("Đổi Giao Diện Sáng/Tối"), "doi giao dien sang/toi");
        assert!(filter_commands("dang bai").iter().any(|c| c.id == CommandId::OpenSettingsBot));
        assert!(filter_commands("publish").iter().any(|c| c.id == CommandId::OpenSettingsBot));
        assert!(filter_commands("cai dat").iter().any(|c| c.id == CommandId::OpenSettingsSystem));
        assert!(filter_commands("theme").iter().any(|c| c.id == CommandId::ToggleTheme));
        assert!(filter_commands("tai hsr").iter().any(|c| c.id == CommandId::DownloadHsr));
        assert!(filter_commands("tro ly").iter().any(|c| c.id == CommandId::ToggleAssistant));
        assert!(filter_commands("tu dien").iter().any(|c| c.id == CommandId::ToggleLookupDrawer));
        assert!(filter_commands("phim tat").iter().any(|c| c.id == CommandId::OpenShortcutsModal));
    }
}
