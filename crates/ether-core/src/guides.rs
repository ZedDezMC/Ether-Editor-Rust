//! Toàn bộ bài Giáo Trình (`.md`) và ảnh minh họa (`data/guides/images/`) được nhúng tự động lúc biên dịch.

include!(concat!(env!("OUT_DIR"), "/generated_guides.rs"));

/// Tìm bài giáo trình theo `id`.
pub fn find_guide(id: &str) -> Option<&'static GuideEntry> {
    ALL_GUIDES.iter().find(|g| g.id == id)
}

/// Tìm dữ liệu ảnh minh họa đã nhúng theo đường dẫn tương đối trong Markdown (vd: `images/bot-step1.png`).
pub fn find_image(raw_url: &str) -> Option<&'static [u8]> {
    let normalized = raw_url
        .trim()
        .trim_start_matches("./")
        .trim_start_matches('/')
        .replace('\\', "/");
    ALL_IMAGES
        .iter()
        .find(|(path, _)| path.eq_ignore_ascii_case(&normalized))
        .map(|(_, bytes)| *bytes)
}
