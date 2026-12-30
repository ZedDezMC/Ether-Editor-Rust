use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

use iced::window::Window;
use iced::window::raw_window_handle::{HandleError, HasWindowHandle, WindowHandle};
use iced::Rectangle;
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{Rect, WebView, WebViewBuilder};

use ether_core::fandom_api::get_subdomain;
use ether_core::strings::{self, translate as st};
use ether_core::theme::AppTheme;

struct UiThreadWebView {
    webview: WebView,
    last_html_sig: u64,
    last_visible: bool,
    last_rect: Option<(i32, i32, i32, i32)>,
}

thread_local! {
    static PREVIEW_WEBVIEW: RefCell<Option<UiThreadWebView>> = const { RefCell::new(None) };
    static PREVIEW_INIT_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Thin sized wrapper around `&dyn iced::window::Window` for `wry::WebViewBuilder::build_as_child`.
struct WindowHandleRef<'a>(&'a dyn Window);

impl HasWindowHandle for WindowHandleRef<'_> {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

#[derive(Debug, Clone)]
pub struct WebViewSyncRequest {
    pub visible: bool,
    pub bounds: Option<Rectangle>,
    pub html: Option<String>,
    pub html_sig: u64,
    pub theme: AppTheme,
}

#[derive(Debug, Clone)]
pub enum WebViewSyncResult {
    Ready,
    Hidden,
    Unavailable(String),
}

/// Runs strictly on the Iced UI thread (via `iced::window::run`) to create/position/show/hide
/// the child WebView2 HWND and load rendered Fandom HTML.
pub fn sync_child_webview(window: &dyn Window, req: WebViewSyncRequest) -> WebViewSyncResult {
    PREVIEW_WEBVIEW.with(|cell| {
        let mut slot = cell.borrow_mut();

        if !req.visible {
            if let Some(ref mut state) = *slot {
                if state.last_visible {
                    let _ = state.webview.set_visible(false);
                    state.last_visible = false;
                }
            }
            return WebViewSyncResult::Hidden;
        }

        let Some(bounds) = req.bounds.filter(|b| b.width >= 32.0 && b.height >= 32.0) else {
            if let Some(ref mut state) = *slot {
                if state.last_visible {
                    let _ = state.webview.set_visible(false);
                    state.last_visible = false;
                }
            }
            return WebViewSyncResult::Hidden;
        };

        let wry_rect = Rect {
            position: LogicalPosition::new(bounds.x as f64, bounds.y as f64).into(),
            size: LogicalSize::new(bounds.width as f64, bounds.height as f64).into(),
        };
        let rect_key = (
            bounds.x.round() as i32,
            bounds.y.round() as i32,
            bounds.width.round() as i32,
            bounds.height.round() as i32,
        );

        // Lazily initialize WebView2 child HWND on first visible Preview
        if slot.is_none() {
            if let Some(prev_err) = PREVIEW_INIT_ERROR.with(|e| e.borrow().clone()) {
                return WebViewSyncResult::Unavailable(prev_err);
            }

            let initial_html = req.html.clone().unwrap_or_else(|| {
                build_fandom_preview_html(
                    st::PREVIEW_INITIAL_HTML,
                    st::PREVIEW_INITIAL_TITLE,
                    "hsr",
                    req.theme,
                )
            });

            let bg_rgba = match req.theme {
                AppTheme::Dark => (0x14, 0x14, 0x16, 0xff),
                AppTheme::Light => (0xff, 0xff, 0xff, 0xff),
            };

            let wrapper = WindowHandleRef(window);
            let builder = WebViewBuilder::new()
                .with_bounds(wry_rect)
                .with_visible(true)
                .with_background_color(bg_rgba)
                .with_html(&initial_html)
                .with_navigation_handler(|url| {
                    // Keep embedded preview sandboxed to loaded HTML; open external links in OS browser.
                    if url == "about:blank" || url.starts_with("data:") {
                        true
                    } else {
                        if url.starts_with("http://") || url.starts_with("https://") {
                            open_url_in_browser(&url);
                        }
                        false
                    }
                });

            match builder.build_as_child(&wrapper) {
                Ok(webview) => {
                    *slot = Some(UiThreadWebView {
                        webview,
                        last_html_sig: req.html_sig,
                        last_visible: true,
                        last_rect: Some(rect_key),
                    });
                    return WebViewSyncResult::Ready;
                }
                Err(e) => {
                    let es = e.to_string();
                    let msg = strings::fmt(st::PREVIEW_WEBVIEW_INIT_ERROR, &[("err", &es)]);
                    PREVIEW_INIT_ERROR.with(|err| *err.borrow_mut() = Some(msg.clone()));
                    return WebViewSyncResult::Unavailable(msg);
                }
            }
        }

        if let Some(ref mut state) = *slot {
            if state.last_rect != Some(rect_key) {
                let _ = state.webview.set_bounds(wry_rect);
                state.last_rect = Some(rect_key);
            }
            if !state.last_visible {
                let _ = state.webview.set_visible(true);
                state.last_visible = true;
            }
            if let Some(ref html) = req.html {
                if state.last_html_sig != req.html_sig {
                    let _ = state.webview.load_html(html);
                    state.last_html_sig = req.html_sig;
                }
            }
        }

        WebViewSyncResult::Ready
    })
}

/// Destroys the child WebView2 before window shutdown.
pub fn destroy_child_webview() {
    PREVIEW_WEBVIEW.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

/// Wraps MediaWiki `action=parse` HTML in Fandom Dark/Light CSS + interactive Tabber script.
pub fn build_fandom_preview_html(
    parsed_body_html: &str,
    article_title: &str,
    game: &str,
    theme: AppTheme,
) -> String {
    let target_host = format!("{}.fandom.com", get_subdomain(game));
    let safe_title = escape_html(if article_title.trim().is_empty() {
        st::PREVIEW_ARTICLE_FALLBACK
    } else {
        article_title.trim()
    });
    let game_label = match game.to_ascii_lowercase().as_str() {
        "genshin" | "gi" => "Genshin Impact Wiki VI",
        "zzz" => "Zenless Zone Zero Wiki VI",
        _ => "Honkai: Star Rail Wiki VI",
    };

    let preview_meta = strings::fmt(st::PREVIEW_META_WEBVIEW, &[("game", game_label)]);

    let light_css = if theme == AppTheme::Light {
        r#"
        body { background-color: #ffffff !important; color: #0f172a !important; }
        .preview-header { border-bottom: 1px solid #e2e8f0 !important; }
        .preview-title { color: #0f172a !important; }
        .preview-meta { color: #64748b !important; }
        h1, h2, h3, h4, h5, h6 { color: #0f172a !important; border-bottom: 1px solid #e2e8f0 !important; }
        a { color: #0284c7 !important; }
        a.new { color: #dc2626 !important; }
        .mbox { background-color: #f8fafc !important; border: 1px solid #e2e8f0 !important; border-left: 4px solid #0284c7 !important; }
        .mbox__content__header { color: #0f172a !important; }
        .mbox__content__text { color: #475569 !important; }
        .portable-infobox, .infobox, aside.portable-infobox { background-color: #f8fafc !important; border: 1px solid #e2e8f0 !important; box-shadow: 0 4px 16px rgba(0,0,0,0.08) !important; }
        .pi-data { border-top: 1px solid #e2e8f0 !important; }
        .pi-data-label { color: #64748b !important; }
        .pi-data-value { color: #0f172a !important; }
        .wds-tabs__wrapper { border-bottom: 1px solid #e2e8f0 !important; }
        .wds-tabs__tab { color: #64748b !important; }
        .wds-tabs__tab:hover, .wds-tabs__tab.wds-is-current { color: #0f172a !important; }
        #toc, .toc { background-color: #f8fafc !important; border: 1px solid #e2e8f0 !important; }
        .toctitle h2, #mw-toc-heading { color: #0f172a !important; }
        table, .wikitable { background-color: #ffffff !important; color: #0f172a !important; border: 1px solid #cbd5e1 !important; }
        table th, .wikitable th { background-color: #f1f5f9 !important; color: #0f172a !important; border: 1px solid #cbd5e1 !important; }
        table td, .wikitable td { border: 1px solid #e2e8f0 !important; }
        table.navbox, .navbox { background-color: #f8fafc !important; border: 1px solid #e2e8f0 !important; }
        .navbox-title { background-color: #f1f5f9 !important; color: #0f172a !important; }
        .navbox-group { background-color: #f8fafc !important; color: #334155 !important; }
        blockquote { background-color: #f8fafc !important; color: #334155 !important; border-left-color: #cbd5e1 !important; }
        pre, code { background-color: #f1f5f9 !important; color: #be185d !important; }
        "#
    } else {
        ""
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="vi">
<head>
<meta charset="utf-8">
<meta name="referrer" content="no-referrer">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<base href="https://{target_host}/vi/wiki/">
<style>
* {{ box-sizing: border-box; }}
html {{ scroll-behavior: smooth; }}
body {{
  background-color: #131720;
  color: #e4e4e7;
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif;
  font-size: 14.5px;
  line-height: 1.65;
  padding: 20px 26px 48px 26px;
  margin: 0;
  overflow-x: hidden;
  word-wrap: break-word;
}}
.preview-header {{ margin-bottom: 18px; padding-bottom: 12px; border-bottom: 1px solid #222938; }}
.preview-title {{ font-size: 24px; font-weight: 700; color: #f8fafc; margin: 0 0 4px 0; border: none; padding: 0; }}
.preview-meta {{ font-size: 12px; color: #71717a; }}
h1, h2, h3, h4, h5, h6 {{ color: #f8fafc; font-weight: 600; margin-top: 24px; margin-bottom: 10px; border-bottom: 1px solid #222938; padding-bottom: 5px; }}
h2 {{ font-size: 18px; }} h3 {{ font-size: 15.5px; }}
a {{ color: #38bdf8; text-decoration: none; }}
a:hover {{ text-decoration: underline; }}
a.new {{ color: #f87171; }}
img {{ max-width: 100%; height: auto; }}
.portable-infobox, .infobox, aside.portable-infobox {{
  background-color: #191f2b;
  border: 1px solid #2a3347;
  border-radius: 10px;
  float: right;
  margin: 0 0 16px 20px;
  width: 300px;
  max-width: 100%;
  overflow: hidden;
  box-shadow: 0 6px 20px rgba(0,0,0,0.32);
}}
.pi-title, .portable-infobox .pi-header {{
  background: #312e81;
  color: #f8fafc;
  font-weight: 700;
  padding: 10px 14px;
  text-align: center;
  margin: 0;
  font-size: 15px;
}}
.pi-group {{ padding: 6px 10px; }}
.pi-image {{ text-align: center; margin: 8px 0; }}
.pi-image img {{ border-radius: 6px; display: block; margin: 0 auto; }}
.pi-data {{ display: flex; justify-content: space-between; gap: 10px; padding: 6px 12px; border-top: 1px solid #222938; font-size: 13px; }}
.pi-data-label {{ color: #94a3b8; font-weight: 600; }}
.pi-data-value {{ color: #f1f5f9; text-align: right; }}
.wds-tabs__wrapper {{ overflow-x: auto; border-bottom: 1px solid #2a3347; margin-bottom: 8px; }}
.wds-tabs {{ display: flex; list-style: none; padding: 0; margin: 0; justify-content: center; gap: 4px; }}
.wds-tabs__tab {{ padding: 6px 10px; cursor: pointer; font-size: 12.5px; color: #94a3b8; border-bottom: 2px solid transparent; }}
.wds-tabs__tab.wds-is-current {{ color: #38bdf8; border-bottom-color: #38bdf8; font-weight: 600; }}
.wds-tab__content {{ display: none; }}
.wds-tab__content.wds-is-current {{ display: block; }}
.mbox {{ background-color: #191f2b; border: 1px solid #2a3347; border-left: 4px solid #38bdf8; border-radius: 6px; padding: 10px 14px; margin: 14px 0; }}
#toc, .toc {{ display: inline-block; background: #191f2b; border: 1px solid #2a3347; border-radius: 8px; padding: 10px 16px; margin: 12px 0; }}
table, .wikitable {{ border-collapse: collapse; background: #191f2b; border: 1px solid #2a3347; margin: 14px 0; max-width: 100%; }}
table th, .wikitable th {{ background: #1f2736; color: #f8fafc; border: 1px solid #2a3347; padding: 7px 10px; text-align: left; }}
table td, .wikitable td {{ border: 1px solid #222938; padding: 7px 10px; }}
blockquote {{ background: #191f2b; border-left: 3px solid #38bdf8; margin: 12px 0; padding: 10px 14px; border-radius: 4px; color: #cbd5e1; }}
pre, code {{ background: #0f1219; color: #f472b6; padding: 2px 5px; border-radius: 4px; font-family: 'JetBrains Mono', Consolas, monospace; font-size: 13px; }}
.mw-editsection {{ display: none !important; }}
{light_css}
</style>
</head>
<body>
<div class="preview-header">
  <div class="preview-title">{safe_title}</div>
  <div class="preview-meta">{preview_meta}</div>
</div>
<div class="mw-parser-output">
{parsed_body_html}
</div>
<script>
document.addEventListener('click', function(ev) {{
  var tab = ev.target.closest('.wds-tabs__tab');
  if (!tab) return;
  var container = tab.closest('.wds-tabber') || tab.closest('.pi-panel') || tab.closest('.portable-infobox');
  if (!container) return;
  var tabs = Array.prototype.slice.call(container.querySelectorAll('.wds-tabs__tab'));
  var contents = Array.prototype.slice.call(container.querySelectorAll('.wds-tab__content'));
  var idx = tabs.indexOf(tab);
  if (idx < 0) return;
  tabs.forEach(function(t, i) {{ t.classList.toggle('wds-is-current', i === idx); }});
  contents.forEach(function(c, i) {{ c.classList.toggle('wds-is-current', i === idx); }});
}});
</script>
</body>
</html>"#
    )
}

/// Writes the rendered preview HTML to a temp file and opens it in the user's default browser.
pub fn open_html_in_browser_fallback(html: &str) -> std::io::Result<PathBuf> {
    let path = std::env::temp_dir().join("ether_editor_preview.html");
    fs::write(&path, html.as_bytes())?;
    open_url_in_browser(&path.to_string_lossy());
    Ok(path)
}

/// Checks whether Microsoft Edge WebView2 Runtime is installed and returns its version string.
pub fn detect_webview2_version() -> Option<String> {
    wry::webview_version()
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Launches a downloaded installer via Windows shell (`cmd /C start`) so UAC elevation works cleanly.
pub fn launch_installer(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Ok(())
    }
}

pub fn open_url_in_browser(target: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn hash_preview_sig(html: &str, theme: AppTheme) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    html.hash(&mut h);
    (theme == AppTheme::Light).hash(&mut h);
    h.finish()
}
