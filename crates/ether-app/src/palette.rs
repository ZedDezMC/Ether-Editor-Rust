use iced::widget::{button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Fill, Length};

use crate::icons::Icon;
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
        label: "Chuyển tới Trang chủ",
        category: "Điều hướng",
        keywords: "home dashboard trang chu tong quan",
        shortcut: "Ctrl+1",
        icon: Icon::Home,
    },
    CommandItem {
        id: CommandId::GoTranslate,
        label: "Chuyển tới Không gian Dịch thuật",
        category: "Điều hướng",
        keywords: "translate editor wikitext dich thuat soan thao",
        shortcut: "Ctrl+2",
        icon: Icon::Translate,
    },
    CommandItem {
        id: CommandId::OpenSettingsSystem,
        label: "Mở Cài đặt hệ thống",
        category: "Cài đặt",
        keywords: "settings preferences font autosave discord rpc cai dat",
        shortcut: "Ctrl+,",
        icon: Icon::Settings,
    },
    CommandItem {
        id: CommandId::OpenSettingsBot,
        label: "Cấu hình Fandom BotPassword",
        category: "Fandom Wiki",
        keywords: "bot password publish login fandom wiki dang bai xac thuc",
        shortcut: "",
        icon: Icon::Key,
    },
    CommandItem {
        id: CommandId::ToggleTheme,
        label: "Chuyển giao diện Sáng / Tối",
        category: "Giao diện",
        keywords: "theme dark light appearance giao dien sang toi",
        shortcut: "Ctrl+Shift+T",
        icon: Icon::Sun,
    },
    CommandItem {
        id: CommandId::RefreshDashboard,
        label: "Làm mới Thống kê Wiki & Lịch sự kiện",
        category: "Dữ liệu",
        keywords: "refresh reload stats calendar chart lam moi thong ke lich",
        shortcut: "F5",
        icon: Icon::Refresh,
    },
    CommandItem {
        id: CommandId::CheckGameUpdates,
        label: "Kiểm tra bản cập nhật TextMap (Dimbreath Git)",
        category: "Dữ liệu game",
        keywords: "update version git dimbreath check kiem tra cap nhat",
        shortcut: "",
        icon: Icon::Database,
    },
    CommandItem {
        id: CommandId::DownloadGenshin,
        label: "Tải & Nhập dữ liệu Genshin Impact",
        category: "Dữ liệu game",
        keywords: "download import genshin impact gi tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::DownloadHsr,
        label: "Tải & Nhập dữ liệu Honkai: Star Rail",
        category: "Dữ liệu game",
        keywords: "download import honkai star rail hsr tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::DownloadZzz,
        label: "Tải & Nhập dữ liệu Zenless Zone Zero",
        category: "Dữ liệu game",
        keywords: "download import zenless zone zero zzz tai du lieu",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::JumpCalendarToday,
        label: "Lịch sự kiện: Quay về Hôm nay",
        category: "Lịch",
        keywords: "calendar today hom nay lich su kien",
        shortcut: "",
        icon: Icon::Calendar,
    },
    CommandItem {
        id: CommandId::NewTab,
        label: "Tạo tab soạn thảo mới",
        category: "Dịch thuật",
        keywords: "new tab tao tab moi editor",
        shortcut: "Ctrl+N",
        icon: Icon::Plus,
    },
    CommandItem {
        id: CommandId::SaveActiveTab,
        label: "Lưu bài viết đang mở",
        category: "Dịch thuật",
        keywords: "save file luu bai viet json",
        shortcut: "Ctrl+S",
        icon: Icon::Save,
    },
    CommandItem {
        id: CommandId::FetchWikiEn,
        label: "Tải mã nguồn bài viết từ Wiki EN",
        category: "Fandom Wiki",
        keywords: "fetch download wiki en tai bai viet ma nguon",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::OpenPublishModal,
        label: "Xuất bản bài viết lên Wiki VI (BotPassword)",
        category: "Fandom Wiki",
        keywords: "publish upload dang bai xuat ban wiki vi bot",
        shortcut: "Ctrl+Shift+U",
        icon: Icon::Upload,
    },
    CommandItem {
        id: CommandId::OpenQueueModal,
        label: "Mở Hàng đợi dịch nhiều bài (Navbox / URL)",
        category: "Dịch thuật",
        keywords: "queue batch navbox hang doi dich nhieu bai",
        shortcut: "",
        icon: Icon::List,
    },
    CommandItem {
        id: CommandId::ToggleFindBar,
        label: "Tìm kiếm & Thay thế trong trình soạn thảo",
        category: "Soạn thảo",
        keywords: "find replace search tim kiem thay the",
        shortcut: "Ctrl+F",
        icon: Icon::Search,
    },
    CommandItem {
        id: CommandId::PreviewModeSplit,
        label: "Xem trước Fandom: Chế độ Chia đôi (Editor | Preview)",
        category: "Xem trước",
        keywords: "preview split side by side chia doi xem truoc fandom",
        shortcut: "",
        icon: Icon::Columns,
    },
    CommandItem {
        id: CommandId::PreviewModeFull,
        label: "Xem trước Fandom: Chế độ Toàn khung",
        category: "Xem trước",
        keywords: "preview full toggle xem truoc toan khung fandom",
        shortcut: "",
        icon: Icon::Eye,
    },
    CommandItem {
        id: CommandId::PreviewModeEditor,
        label: "Đóng Xem trước, quay về Soạn thảo toàn khung",
        category: "Xem trước",
        keywords: "editor only dong xem truoc soan thao",
        shortcut: "",
        icon: Icon::Translate,
    },
    CommandItem {
        id: CommandId::RefreshPreview,
        label: "Làm mới bản Xem trước Fandom (action=parse)",
        category: "Xem trước",
        keywords: "refresh preview parse lam moi xem truoc",
        shortcut: "Ctrl+Shift+P",
        icon: Icon::Refresh,
    },
    CommandItem {
        id: CommandId::ToggleSidebar,
        label: "Ẩn / Hiện thanh bên Dịch thuật",
        category: "Giao diện",
        keywords: "sidebar toggle an hien thanh ben",
        shortcut: "Ctrl+B",
        icon: Icon::Sidebar,
    },
    CommandItem {
        id: CommandId::ToggleAssistant,
        label: "Mở / Đóng Trợ lý dịch (Auto, Interwiki, Prose)",
        category: "Trợ lý dịch",
        keywords: "assistant tro ly dich wikilink infobox template prose pill",
        shortcut: "Ctrl+Shift+A",
        icon: Icon::Sparkles,
    },
    CommandItem {
        id: CommandId::ToggleLookupDrawer,
        label: "Mở / Đóng Ngăn Tra cứu (CSDL, Từ điển ưu tiên, Gom cụm)",
        category: "Tra cứu",
        keywords: "lookup db sqlite glossary dictionary bulk prompt tra cuu tu dien gom cum",
        shortcut: "Ctrl+L",
        icon: Icon::Book,
    },
    CommandItem {
        id: CommandId::CheckAppUpdate,
        label: "Kiểm tra cập nhật ứng dụng (GitHub Releases)",
        category: "Hệ thống",
        keywords: "update release github version cap nhat ung dung",
        shortcut: "",
        icon: Icon::Download,
    },
    CommandItem {
        id: CommandId::OpenShortcutsModal,
        label: "Xem danh sách phím tắt bàn phím",
        category: "Trợ giúp",
        keywords: "shortcuts help keymap phim tat tro giup f1",
        shortcut: "F1",
        icon: Icon::Keyboard,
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

pub fn view_palette<'a, M: Clone + 'static>(
    p: Palette,
    query: &'a str,
    selected_idx: usize,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: M,
    on_select: impl Fn(CommandId) -> M + 'a,
    on_close: M,
) -> Element<'a, M> {
    let matches = filter_commands(query);

    let search_bar = row![
        Icon::Search.view(18.0, p.text_secondary),
        text_input("Gõ lệnh (vd: cai dat, publish, theme, hsr)...", query)
            .id(palette_input_id())
            .on_input(on_input)
            .on_submit(on_submit)
            .padding([11, 10])
            .size(15.5)
            .style(theme::input_style(p)),
        button(Icon::Close.view(17.0, p.text_secondary))
            .on_press(on_close.clone())
            .padding(7)
            .style(theme::ghost_btn(p, false)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut list_col = column![].spacing(4);
    if matches.is_empty() {
        list_col = list_col.push(
            container(
                text("Không tìm thấy lệnh khớp. Thử từ khóa khác như \"theme\", \"settings\", \"hsr\".")
                    .size(theme::TEXT_BODY)
                    .color(p.text_secondary),
            )
            .padding([20, 12]),
        );
    } else {
        for (idx, cmd) in matches.iter().enumerate() {
            let is_sel = idx == selected_idx;
            let icon_color = if is_sel { p.accent } else { p.text_secondary };
            let mut row_content = row![
                cmd.icon.view(17.0, icon_color),
                column![
                    text(cmd.label)
                        .font(theme::FONT_MEDIUM)
                        .size(theme::TEXT_BODY)
                        .color(p.text_primary),
                    text(cmd.category)
                        .size(theme::TEXT_META)
                        .color(p.text_secondary),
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
                            .color(p.text_secondary),
                    )
                    .padding([3, 9])
                    .style(theme::pill_badge_style(p.bg_elevated, p.border_strong, p.text_secondary)),
                );
            }

            list_col = list_col.push(
                button(row_content)
                    .width(Fill)
                    .padding([9, 12])
                    .on_press(on_select(cmd.id))
                    .style(theme::ghost_btn(p, is_sel)),
            );
        }
    }

    let footer = row![
        text("↑↓ Di chuyển   Enter Thực thi   Esc Đóng")
            .size(theme::TEXT_META)
            .color(p.text_secondary),
        space::horizontal(),
        text(format!("{} lệnh", matches.len()))
            .font(theme::FONT_MEDIUM)
            .size(theme::TEXT_META)
            .color(p.text_secondary),
    ]
    .padding([8, 14]);

    let dialog = container(
        column![
            container(search_bar).padding([12, 14]),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
            scrollable(container(list_col).padding([8, 10]))
                .height(Length::Fixed(370.0))
                .style(theme::thin_scrollable(p)),
            container(space::vertical().height(1)).width(Fill).style(theme::divider_style(p)),
            footer,
        ],
    )
    .width(Length::Fixed(640.0))
    .style(theme::modal_style(p));

    // Clicking backdrop closes palette; clicking inside dialog does not close.
    container(
        column![
            space::vertical().height(72),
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
