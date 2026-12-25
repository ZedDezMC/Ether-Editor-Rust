//! Toàn bộ chuỗi hiển thị tiếng Việt được sinh tự động lúc biên dịch từ `data/strings.toml`.
//!
//! Dùng trực tiếp hằng số `&'static str` (ví dụ `strings::home::PAGE_TITLE`) hoặc định dạng
//! chuỗi động với placeholder có tên qua [`fmt`].

include!(concat!(env!("OUT_DIR"), "/generated_strings.rs"));

/// Thay thế các placeholder có tên `{key}` trong `template` một lượt (không lặp đệ quy).
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    if args.is_empty() || !template.contains('{') {
        return template.to_string();
    }
    let mut out = String::with_capacity(template.len() + 24);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('}') {
            let name = &after_open[..close];
            if let Some((_, val)) = args.iter().find(|(k, _)| *k == name) {
                out.push_str(val);
                rest = &after_open[close + 1..];
                continue;
            }
        }
        out.push('{');
        rest = after_open;
    }
    out.push_str(rest);
    out
}
