use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use chrono::{Duration as ChronoDuration, Local};
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::paths::{exe_dir, read_text_strip_bom, write_text_atomic};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiItemStats {
    #[serde(default)]
    pub articles: i32,
    #[serde(default)]
    pub users: i32,
    #[serde(default)]
    pub active_users: i32,
    #[serde(default)]
    pub edits: i32,
    #[serde(default)]
    pub images: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameWikiStats {
    pub game_id: String,
    pub name: String,
    pub en: WikiItemStats,
    pub vi: WikiItemStats,
    pub coverage: f64,
    pub growth_articles: i32,
    pub growth_badge: String,
    pub chart_points: Vec<f64>,
    pub chart_max_value: i32,
    pub chart_dates: Vec<String>,
}

pub const VERCEL_STATS_URL: &str = "https://fandom-api-smoky.vercel.app/stats";
pub const ETHER_AUTH_TOKEN: &str = "434f4684a91c025d273ccf7a0e76810e4f1cb532224587f8724450e94c680cb61fc419f1b51ff998155d865c6f6a7a43d6e45b5e5c7a5ad6663055a7f2de5d4c";
pub const ETHER_CLIENT_HEADER: &str = "EtherEditorNative/2.0";

pub fn get_nickname(lang: &str, game_id: &str) -> &'static str {
    let clean = game_id
        .split('_')
        .next()
        .unwrap_or(game_id)
        .to_ascii_lowercase();
    if clean == "genshin" || clean == "gi" {
        return "{{Traveler}}";
    }
    match lang {
        "en" => match clean.as_str() {
            "hsr" => "(Trailblazer)",
            _ => "(Proxy)",
        },
        "vi" => match clean.as_str() {
            "hsr" => "(Nhà Khai Phá)",
            _ => "(Proxy)",
        },
        _ => "(Player)",
    }
}

fn rx_unbreak() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)</?unbreak>").unwrap())
}
fn rx_color_keyword() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)<color=#dbc291ff>(.*?)</color>").unwrap())
}
fn rx_color_highlight() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)<color=#f29e38ff>(.*?)</color>").unwrap())
}
fn rx_color_generic() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)<color=(.*?)>(.*?)</color>").unwrap())
}
fn rx_size() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)<size=(.*?)>(.*?)</size>").unwrap())
}
fn rx_italic_tag() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)</?i>").unwrap())
}
fn rx_bold_tag() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)</?b>").unwrap())
}
fn rx_mc_mf() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{M#(.*?)\}\{F#(.*?)\}").unwrap())
}
fn rx_mc_fm() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{F#(.*?)\}\{M#(.*?)\}").unwrap())
}
fn rx_ruby() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)\{RUBY_B#(.*?)\}(.*?)\{RUBY_E#\}").unwrap())
}
fn rx_u_tag() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(?i)<u>([^<>]+?)</u>").unwrap())
}

/// Exact port of `FandomConverterService.NormalizeText(text, lang, gameId)`.
pub fn normalize_text(text: &str, lang: &str, game_id: &str) -> String {
    if text.is_empty() {
        return String::new();
    }

    let mut s = text.to_string();

    if s.contains('\\') {
        s = s.replace("\\\"", "\"");
    }

    if s.contains('<') {
        s = rx_unbreak().replace_all(&s, "").into_owned();
        s = rx_color_keyword()
            .replace_all(&s, "{{Color|keyword|nobold=1|$1}}")
            .into_owned();
        s = rx_color_highlight()
            .replace_all(&s, "{{Color|highlight|nobold=1|$1}}")
            .into_owned();
        s = rx_color_generic()
            .replace_all(&s, "{{Color|$1|$2}}")
            .into_owned();
        s = rx_size().replace_all(&s, "{{Size|$1|$2}}").into_owned();
        s = rx_italic_tag().replace_all(&s, "").into_owned();
        s = rx_bold_tag().replace_all(&s, "").into_owned();
    }

    if s.contains('—') {
        s = s.replace('—', "&mdash;");
    }

    if s.contains('\\') || s.contains('\n') || s.contains('\r') {
        s = s
            .replace("\r\n", "<br />")
            .replace('\n', "<br />")
            .replace('\r', "<br />")
            .replace("\\\\n", "<br />")
            .replace("\\n", "<br />");
    }

    if s.contains('{') {
        let nick = get_nickname(lang, game_id);
        s = s.replace("{NICKNAME}", nick);
        s = rx_mc_mf().replace_all(&s, "{{MC|f=$2|m=$1}}").into_owned();
        s = rx_mc_fm().replace_all(&s, "{{MC|f=$1|m=$2}}").into_owned();
        s = rx_ruby().replace_all(&s, "{{Rubi|$2|$1}}").into_owned();
    }

    let clean_g = game_id
        .split('_')
        .next()
        .unwrap_or(game_id)
        .to_ascii_lowercase();

    if clean_g == "hsr" && s.to_ascii_lowercase().contains("<u>") {
        // Equivalent to `<u>(?!_[^<>]+_</u>)([^<>]+?)</u>`: keep `<u>_..._</u>` untouched
        s = rx_u_tag()
            .replace_all(&s, |caps: &regex::Captures<'_>| {
                let inner = &caps[1];
                if inner.len() >= 3 && inner.starts_with('_') && inner.ends_with('_') {
                    caps[0].to_string()
                } else {
                    format!("{{{{Extra Effect|{inner}}}}}")
                }
            })
            .into_owned();
    }

    if clean_g == "genshin" || clean_g == "gi" {
        let low = s.to_lowercase();
        if low.contains("(traveler)") || low.contains("(nhà lữ hành)") {
            s = s
                .replace("(Traveler)", "{{Traveler}}")
                .replace("(Nhà Lữ Hành)", "{{Traveler}}");
        }
    }

    s.trim().to_string()
}

/// Exact port of `FandomConverterService.ProcessAndMerge`.
pub fn process_and_merge(
    game_id: &str,
    en_path: &Path,
    vi_path: &Path,
    output_path: &Path,
) -> bool {
    if !en_path.is_file() || !vi_path.is_file() {
        return false;
    }
    let Ok(en_raw) = read_text_strip_bom(en_path) else {
        return false;
    };
    let Ok(vi_raw) = read_text_strip_bom(vi_path) else {
        return false;
    };
    let Ok(Value::Object(data_en)) = serde_json::from_str::<Value>(&en_raw) else {
        return false;
    };
    let Ok(Value::Object(data_vi)) = serde_json::from_str::<Value>(&vi_raw) else {
        return false;
    };

    let mut all_keys: HashSet<&str> = HashSet::with_capacity(data_en.len() + data_vi.len());
    for k in data_en.keys() {
        all_keys.insert(k.as_str());
    }
    for k in data_vi.keys() {
        all_keys.insert(k.as_str());
    }

    let mut merged = Map::with_capacity(all_keys.len());
    for key in all_keys {
        let mut en_item = data_en.get(key);
        let mut vi_item = data_vi.get(key);
        if en_item.is_none() || matches!(en_item, Some(Value::Null)) {
            en_item = vi_item;
        }
        if vi_item.is_none() || matches!(vi_item, Some(Value::Null)) {
            vi_item = en_item;
        }

        let mut entry = Map::new();
        match en_item {
            Some(Value::String(en_str)) => {
                let norm_en = normalize_text(en_str, "en", game_id);
                let vi_raw_str = match vi_item {
                    Some(Value::String(vs)) => vs.as_str(),
                    _ => norm_en.as_str(),
                };
                let norm_vi = normalize_text(vi_raw_str, "vi", game_id);
                entry.insert("name_en".into(), Value::String(norm_en));
                entry.insert("name_vi".into(), Value::String(norm_vi));
                entry.insert("description_en".into(), Value::String(String::new()));
                entry.insert("description_vi".into(), Value::String(String::new()));
            }
            Some(Value::Object(en_dict)) => {
                let vi_dict = match vi_item {
                    Some(Value::Object(vd)) => vd,
                    _ => en_dict,
                };
                let en_name = en_dict.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let en_desc = en_dict.get("description").and_then(|v| v.as_str()).unwrap_or("");
                let vi_name = vi_dict
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(en_name);
                let vi_desc = vi_dict
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or(en_desc);

                entry.insert(
                    "name_en".into(),
                    Value::String(normalize_text(en_name, "en", game_id)),
                );
                entry.insert(
                    "name_vi".into(),
                    Value::String(normalize_text(vi_name, "vi", game_id)),
                );
                entry.insert(
                    "description_en".into(),
                    Value::String(normalize_text(en_desc, "en", game_id)),
                );
                entry.insert(
                    "description_vi".into(),
                    Value::String(normalize_text(vi_desc, "vi", game_id)),
                );
            }
            _ => {}
        }
        merged.insert(key.to_string(), Value::Object(entry));
    }

    if let Some(parent) = output_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    serde_json::to_string(&Value::Object(merged))
        .ok()
        .and_then(|json| write_text_atomic(output_path, &json).ok())
        .is_some()
}

/// Walks up to 4 parent directories from `start` (or `exe_dir()`) for `.env` `PROXY_SERVER_DOMAIN`.
pub fn get_proxy_domain(start: Option<&Path>) -> String {
    let mut current = start.map(Path::to_path_buf).unwrap_or_else(exe_dir);
    for _ in 0..4 {
        let env_path = current.join(".env");
        if env_path.is_file() {
            if let Ok(content) = read_text_strip_bom(&env_path) {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with('#') {
                        continue;
                    }
                    if let Some((k, v)) = trimmed.split_once('=') {
                        if k.trim() == "PROXY_SERVER_DOMAIN" {
                            let dom = v.trim().trim_matches(|c| c == '"' || c == '\'');
                            if !dom.is_empty() {
                                return dom.to_string();
                            }
                        }
                    }
                }
            }
            break;
        }
        let Some(parent) = current.parent() else {
            break;
        };
        current = parent.to_path_buf();
    }
    "fandom-proxy.vercel.app".to_string()
}

pub async fn get_fandom_edits_count(domain: &str, wiki_path: &str) -> i32 {
    let Ok(client) = Client::builder().timeout(Duration::from_secs(8)).build() else {
        return 0;
    };
    let proxy = get_proxy_domain(None);
    let url = format!(
        "https://{proxy}{wiki_path}api.php?action=query&meta=siteinfo&siprop=statistics&format=json"
    );
    let Ok(resp) = client.get(&url).header("x-target-host", domain).send().await else {
        return 0;
    };
    let Ok(val) = resp.json::<Value>().await else {
        return 0;
    };
    val.pointer("/query/statistics/edits")
        .and_then(|v| v.as_i64())
        .unwrap_or(0) as i32
}

/// Fetches Wiki growth stats from Vercel `/stats` with daily disk cache `gamedata/fandom_full_stats_cache.json`.
pub async fn get_all_fandom_stats(base_dir: &Path, force_refresh: bool) -> Option<Value> {
    let cache_path = base_dir
        .join("gamedata")
        .join("fandom_full_stats_cache.json");
    let today = Local::now().format("%Y-%m-%d").to_string();

    if !force_refresh {
        if let Ok(raw) = read_text_strip_bom(&cache_path) {
            if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&raw) {
                let updated = obj
                    .get("last_updated")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if updated == today {
                    if let Some(stats) = obj.get("stats").cloned() {
                        return Some(stats);
                    }
                }
            }
        }
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .ok()?;
    let url = if force_refresh {
        format!("{VERCEL_STATS_URL}?force=1")
    } else {
        VERCEL_STATS_URL.to_string()
    };

    let resp = client
        .get(&url)
        .header("x-ether-auth-token", ETHER_AUTH_TOKEN)
        .header("x-ether-client", ETHER_CLIENT_HEADER)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        )
        .send()
        .await
        .ok()?;

    if !resp.status().is_success() {
        return None;
    }

    let json: Value = resp.json().await.ok()?;
    let stats = json.get("stats").cloned().unwrap_or(json);

    let mut wrapper = Map::new();
    wrapper.insert("last_updated".into(), Value::String(today));
    wrapper.insert("stats".into(), stats.clone());
    if let Ok(text) = serde_json::to_string(&Value::Object(wrapper)) {
        let _ = write_text_atomic(&cache_path, &text);
    }

    Some(stats)
}

/// Fetches parsed `GameWikiStats` per game (genshin, hsr, zzz), falling back to realistic offline stats.
pub async fn fetch_parsed_fandom_stats(
    base_dir: &Path,
    force_refresh: bool,
) -> BTreeMap<String, GameWikiStats> {
    if let Some(raw) = get_all_fandom_stats(base_dir, force_refresh).await {
        let parsed = parse_fandom_stats(&raw);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    mock_fandom_stats()
}

pub fn mock_fandom_stats() -> BTreeMap<String, GameWikiStats> {
    let base = Local::now().date_naive() - ChronoDuration::days(1);
    let dates: Vec<String> = (0..5)
        .rev()
        .map(|d| (base - ChronoDuration::days(d)).format("%d/%m").to_string())
        .collect();
    let yday = base.format("%d/%m").to_string();

    let mut out = BTreeMap::new();
    out.insert(
        "genshin".into(),
        GameWikiStats {
            game_id: "genshin".into(),
            name: "Genshin Impact".into(),
            en: WikiItemStats {
                articles: 40600,
                users: 310000,
                active_users: 120,
                edits: 850000,
                images: 0,
            },
            vi: WikiItemStats {
                articles: 18128,
                users: 44032144,
                active_users: 14,
                edits: 139084,
                images: 0,
            },
            coverage: 44.6,
            growth_articles: 33,
            growth_badge: format!("+33 bài ({yday})"),
            chart_points: vec![33.0, 23.0, 46.0, 20.0, 33.0],
            chart_max_value: 50,
            chart_dates: dates.clone(),
        },
    );
    out.insert(
        "hsr".into(),
        GameWikiStats {
            game_id: "hsr".into(),
            name: "Honkai: Star Rail".into(),
            en: WikiItemStats {
                articles: 16700,
                users: 180000,
                active_users: 95,
                edits: 420000,
                images: 0,
            },
            vi: WikiItemStats {
                articles: 7650,
                users: 43806908,
                active_users: 5,
                edits: 64226,
                images: 0,
            },
            coverage: 45.8,
            growth_articles: 0,
            growth_badge: format!("+0 bài ({yday})"),
            chart_points: vec![0.0, 0.0, 0.0, 0.0, 0.0],
            chart_max_value: 10,
            chart_dates: dates.clone(),
        },
    );
    out.insert(
        "zzz".into(),
        GameWikiStats {
            game_id: "zzz".into(),
            name: "Zenless Zone Zero".into(),
            en: WikiItemStats {
                articles: 12700,
                users: 95000,
                active_users: 70,
                edits: 210000,
                images: 0,
            },
            vi: WikiItemStats {
                articles: 5020,
                users: 43968190,
                active_users: 4,
                edits: 23608,
                images: 0,
            },
            coverage: 39.5,
            growth_articles: 0,
            growth_badge: format!("+0 bài ({yday})"),
            chart_points: vec![4.0, 0.0, 0.0, 0.0, 0.0],
            chart_max_value: 10,
            chart_dates: dates,
        },
    );
    out
}

pub fn parse_fandom_stats(stats_val: &Value) -> BTreeMap<String, GameWikiStats> {
    let mut result = BTreeMap::new();
    let Some(obj) = stats_val.as_object() else {
        return result;
    };

    for (key, val) in obj {
        let Some(g) = val.as_object() else {
            continue;
        };
        let mut gs = GameWikiStats {
            game_id: key.to_lowercase(),
            name: g
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(key)
                .to_string(),
            en: parse_wiki_item_stats(g.get("en")),
            vi: parse_wiki_item_stats(g.get("vi")),
            coverage: g
                .get("coverage")
                .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                .unwrap_or(0.0),
            ..Default::default()
        };

        if let Some(growth) = g.get("growth").and_then(|v| v.as_object()) {
            gs.growth_articles = growth
                .get("articles")
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            if let Some(b) = growth.get("badge").and_then(|v| v.as_str()) {
                let mut badge = b.trim().to_string();
                badge = Regex::new(r"(?i)0\s+bài(?:\s+viết)?\s+mới")
                    .unwrap()
                    .replace_all(&badge, "+0 bài")
                    .into_owned();
                badge = badge.trim_start_matches(['▲', '▼', ' ']).to_string();
                gs.growth_badge = badge;
            }
        }

        if let Some(chart) = g.get("chart").and_then(|v| v.as_object()) {
            gs.chart_max_value = chart
                .get("max_value")
                .and_then(|v| v.as_i64())
                .unwrap_or(10) as i32;
            if let Some(dates) = chart.get("dates").and_then(|v| v.as_array()) {
                gs.chart_dates = dates
                    .iter()
                    .filter_map(|d| d.as_str().map(String::from))
                    .collect();
            }
            if let Some(pts) = chart.get("points").and_then(|v| v.as_array()) {
                gs.chart_points = pts
                    .iter()
                    .filter_map(|p| p.as_f64().or_else(|| p.as_i64().map(|i| i as f64)))
                    .collect();

                if gs.chart_points.len() >= 2 {
                    let is_cum = gs.chart_points.windows(2).all(|w| w[1] >= w[0]);
                    let last = *gs.chart_points.last().unwrap_or(&0.0);
                    if is_cum
                        && last > 60.0
                        && gs.growth_articles > 0
                        && (gs.growth_articles as f64) < last
                    {
                        let mut daily = vec![gs.chart_points[0]];
                        for w in gs.chart_points.windows(2) {
                            daily.push((w[1] - w[0]).max(0.0));
                        }
                        let max_d = daily.iter().copied().fold(0.0_f64, f64::max);
                        let ceil_v = max_d.ceil() as i32;
                        let rem = ceil_v % 10;
                        gs.chart_max_value = if rem == 0 {
                            ceil_v + 10
                        } else {
                            ceil_v + (10 - rem)
                        };
                        gs.chart_points = daily;
                    }
                }
            }
        }

        result.insert(key.to_lowercase(), gs);
    }

    result
}

fn parse_wiki_item_stats(val: Option<&Value>) -> WikiItemStats {
    let Some(m) = val.and_then(|v| v.as_object()) else {
        return WikiItemStats::default();
    };
    let get_i = |k: &str| m.get(k).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    WikiItemStats {
        articles: get_i("articles"),
        users: get_i("users"),
        active_users: get_i("activeusers"),
        edits: get_i("edits"),
        images: get_i("images"),
    }
}
