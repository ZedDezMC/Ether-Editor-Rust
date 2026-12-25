use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Datelike, Local, NaiveDate, Weekday};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::converter::{ETHER_AUTH_TOKEN, ETHER_CLIENT_HEADER};
use crate::paths::{read_text_strip_bom, write_text_atomic};

pub const VERCEL_CALENDAR_URL: &str = "https://fandom-api-smoky.vercel.app/calendar";

/// Exact `PascalCase` JSON schema matching `user_data/calendar_events_cache.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CalendarEventItem {
    #[serde(default)]
    pub game_id: String,
    #[serde(default)]
    pub game_name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub event_type: String,
    #[serde(default)]
    pub date_string: String,
    #[serde(default)]
    pub event_date: String,
    #[serde(default)]
    pub date_formatted: String,
    #[serde(default)]
    pub time_formatted: String,
    #[serde(default)]
    pub badge_color: String,
    #[serde(default)]
    pub icon_kind: String,
    #[serde(default)]
    pub details: String,
    #[serde(default)]
    pub is_projected: bool,
}

impl CalendarEventItem {
    pub fn parsed_date(&self) -> Option<NaiveDate> {
        parse_date_loose(&self.date_string).or_else(|| parse_date_loose(&self.event_date))
    }

    pub fn matches_date(&self, target: NaiveDate) -> bool {
        if !self.date_string.is_empty() {
            self.date_string == target.format("%Y-%m-%d").to_string()
        } else {
            self.parsed_date() == Some(target)
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameLifecycle {
    #[serde(default)]
    pub active_version: String,
    #[serde(default)]
    pub start_date: String,
    #[serde(default)]
    pub bp_end_date: String,
    #[serde(default)]
    pub next_release_date: String,
}

pub struct FandomCalendarService {
    project_root: PathBuf,
    user_data_dir: PathBuf,
    client: Client,
    lifecycle: HashMap<String, GameLifecycle>,
    cached_events: Option<Vec<CalendarEventItem>>,
    last_fetch_time: Option<SystemTime>,
    pub last_fetch_failed: bool,
}

impl FandomCalendarService {
    pub fn new(project_root: &Path) -> Self {
        let user_data_dir = project_root.join("user_data");
        let _ = fs::create_dir_all(&user_data_dir);
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| Client::new());
        let mut svc = Self {
            project_root: project_root.to_path_buf(),
            user_data_dir,
            client,
            lifecycle: HashMap::new(),
            cached_events: None,
            last_fetch_time: None,
            last_fetch_failed: false,
        };
        svc.load_lifecycle_from_disk();
        svc
    }

    fn events_cache_path(&self) -> PathBuf {
        self.user_data_dir.join("calendar_events_cache.json")
    }

    fn lifecycle_cache_path(&self) -> PathBuf {
        self.user_data_dir.join("calendar_lifecycle_cache.json")
    }

    fn load_lifecycle_from_disk(&mut self) {
        let Ok(raw) = read_text_strip_bom(&self.lifecycle_cache_path()) else {
            return;
        };
        let Ok(map) = serde_json::from_str::<HashMap<String, GameLifecycle>>(&raw) else {
            return;
        };
        self.lifecycle.clear();
        for (k, v) in map {
            self.lifecycle.insert(k.to_lowercase(), v);
        }
    }

    fn save_lifecycle_to_disk(&self) {
        if let Ok(json) = serde_json::to_string(&self.lifecycle) {
            let _ = write_text_atomic(&self.lifecycle_cache_path(), &json);
        }
    }

    pub fn get_active_version(&self, game_id: &str) -> Option<String> {
        let lc = self.lifecycle.get(&game_id.trim().to_lowercase())?;
        let v = lc.active_version.trim();
        if v.is_empty() {
            return None;
        }
        if v.starts_with(['v', 'V']) {
            Some(v.to_string())
        } else {
            Some(format!("v{v}"))
        }
    }

    pub fn get_active_version_start_date(&self, game_id: &str) -> Option<NaiveDate> {
        let lc = self.lifecycle.get(&game_id.trim().to_lowercase())?;
        parse_date_loose(&lc.start_date)
    }

    pub async fn fetch_events(
        &mut self,
        filter_game: &str,
        force_refresh: bool,
    ) -> Vec<CalendarEventItem> {
        let now = SystemTime::now();
        let ttl = Duration::from_secs(24 * 3600);

        // 1. Memory cache check
        if !force_refresh {
            if let (Some(events), Some(last)) = (&self.cached_events, self.last_fetch_time) {
                if !self.lifecycle.is_empty() && now.duration_since(last).unwrap_or(ttl) < ttl {
                    return filter_events(events, filter_game);
                }
            }

            // 2. Disk cache check
            let ev_path = self.events_cache_path();
            let lc_path = self.lifecycle_cache_path();
            if ev_path.is_file() && lc_path.is_file() {
                if let Ok(meta) = fs::metadata(&ev_path) {
                    if let Ok(mtime) = meta.modified() {
                        if now.duration_since(mtime).unwrap_or(ttl) < ttl {
                            self.load_lifecycle_from_disk();
                            let has_bp = self
                                .lifecycle
                                .values()
                                .any(|l| !l.bp_end_date.trim().is_empty());
                            if !self.lifecycle.is_empty() && has_bp {
                                if let Ok(raw) = read_text_strip_bom(&ev_path) {
                                    if let Ok(mut disk_list) =
                                        serde_json::from_str::<Vec<CalendarEventItem>>(&raw)
                                    {
                                        if !disk_list.is_empty() {
                                            self.ensure_version_update_from_bp_end(&mut disk_list);
                                            let filtered = filter_events(&disk_list, "all");
                                            self.cached_events = Some(filtered.clone());
                                            self.last_fetch_time = Some(mtime);
                                            return filter_events(&filtered, filter_game);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Vercel /calendar?limit_days=45
        let mut events = self.fetch_from_vercel(force_refresh).await.unwrap_or_default();

        // 4. Direct Fandom Cargo API fallback
        if events.is_empty() {
            events = self.fetch_from_fandom_cargo_fallback().await;
        }

        self.last_fetch_failed = events.is_empty();
        self.ensure_version_update_from_bp_end(&mut events);
        self.add_local_user_activities(&mut events);

        let all_filtered = filter_events(&events, "all");
        if !self.last_fetch_failed {
            if let Ok(json) = serde_json::to_string(&all_filtered) {
                let _ = write_text_atomic(&self.events_cache_path(), &json);
            }
        }
        self.cached_events = Some(all_filtered.clone());
        self.last_fetch_time = Some(now);
        filter_events(&all_filtered, filter_game)
    }

    async fn fetch_from_vercel(&mut self, force_refresh: bool) -> Option<Vec<CalendarEventItem>> {
        let mut url = format!("{VERCEL_CALENDAR_URL}?limit_days=45");
        if force_refresh {
            url.push_str("&force=1");
        }
        let resp = self
            .client
            .get(&url)
            .header("x-ether-auth-token", ETHER_AUTH_TOKEN)
            .header("x-ether-client", ETHER_CLIENT_HEADER)
            .header("User-Agent", ETHER_CLIENT_HEADER)
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }
        let root: Value = resp.json().await.ok()?;

        if let Some(Value::Object(lc_map)) = root.get("lifecycle") {
            for (k, v) in lc_map {
                if let Ok(lc) = serde_json::from_value::<GameLifecycle>(v.clone()) {
                    self.lifecycle.insert(k.to_lowercase(), lc);
                }
            }
            self.save_lifecycle_to_disk();
        }

        let arr = root.get("events")?.as_array()?;
        let mut out = Vec::with_capacity(arr.len());
        for ev in arr {
            let get_s = |k: &str, def: &str| {
                ev.get(k)
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(def)
                    .to_string()
            };
            let date_raw = get_s("eventDate", "");
            let date_str = parse_date_loose(&date_raw)
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| date_raw.clone());
            let date_fmt = parse_date_loose(&date_str)
                .map(|d| d.format("%d/%m/%Y").to_string())
                .unwrap_or_default();
            let is_proj = match ev.get("isProjected") {
                Some(Value::Bool(b)) => *b,
                Some(Value::String(s)) => s.eq_ignore_ascii_case("true") || s == "1",
                Some(Value::Number(n)) => n.as_i64() == Some(1),
                _ => false,
            };

            out.push(CalendarEventItem {
                game_id: get_s("gameId", "all"),
                game_name: get_s("gameName", ""),
                title: clean_version_title(&get_s("title", "")),
                event_type: get_s("eventType", "update"),
                date_string: date_str.clone(),
                event_date: date_str,
                date_formatted: date_fmt,
                time_formatted: get_s("timeFormatted", ""),
                badge_color: get_s("badgeColor", "#38bdf8"),
                icon_kind: get_s("iconKind", "Update"),
                details: get_s("details", ""),
                is_projected: is_proj,
            });
        }
        Some(out)
    }

    async fn fetch_from_fandom_cargo_fallback(&self) -> Vec<CalendarEventItem> {
        let mut events = Vec::new();
        let games = [
            ("hsr", "Honkai: Star Rail", "honkai-star-rail.fandom.com"),
            ("genshin", "Genshin Impact", "genshin-impact.fandom.com"),
            ("zzz", "Zenless Zone Zero", "zenless-zone-zero.fandom.com"),
        ];

        for (game_id, game_name, host) in games {
            let url = format!(
                "https://{host}/api.php?action=cargoquery&tables=Versions&fields=name,release_date&order_by=release_date%20DESC&limit=10&format=json"
            );
            let Ok(resp) = self
                .client
                .get(&url)
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 EtherEditor/2.0",
                )
                .send()
                .await
            else {
                continue;
            };
            let Ok(json) = resp.json::<Value>().await else {
                continue;
            };
            let Some(rows) = json.get("cargoquery").and_then(|v| v.as_array()) else {
                continue;
            };
            for row in rows {
                let Some(t) = row.get("title") else {
                    continue;
                };
                let ver_name = t
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let rel_str = t
                    .get("release date")
                    .or_else(|| t.get("release_date"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let Some(rel_date) = parse_date_loose(rel_str) else {
                    continue;
                };
                if ver_name.is_empty() {
                    continue;
                }

                events.push(make_event(
                    game_id,
                    game_name,
                    crate::strings::fmt(
                        crate::strings::core_calendar::UPDATE_TITLE,
                        &[("game", game_name), ("version", ver_name)],
                    ),
                    "update",
                    rel_date,
                    "06:00",
                    "#38bdf8",
                    "Update",
                    crate::strings::fmt(
                        crate::strings::core_calendar::UPDATE_DETAILS,
                        &[("game", game_name), ("version", ver_name)],
                    ),
                ));

                let live_date = if game_id == "genshin" && ver_name == "7.1" {
                    NaiveDate::from_ymd_opt(2026, 9, 12).unwrap()
                } else {
                    let mut d = rel_date - chrono::Duration::days(12);
                    let floor = rel_date - chrono::Duration::days(15);
                    while d.weekday() != Weekday::Fri && d > floor {
                        d -= chrono::Duration::days(1);
                    }
                    d
                };

                events.push(make_event(
                    game_id,
                    game_name,
                    crate::strings::fmt(
                        crate::strings::core_calendar::LIVESTREAM_TITLE,
                        &[("game", game_name), ("version", ver_name)],
                    ),
                    "livestream",
                    live_date,
                    "19:30",
                    "#f43f5e",
                    "Livestream",
                    crate::strings::fmt(
                        crate::strings::core_calendar::LIVESTREAM_DETAILS,
                        &[("game", game_name), ("version", ver_name)],
                    ),
                ));
            }
        }

        // Hardcoded fallback anchors matching C#
        let fallbacks = [
            (
                "zzz",
                "Zenless Zone Zero",
                "Chương trình Đặc Biệt ZZZ 3.3",
                "livestream",
                NaiveDate::from_ymd_opt(2026, 10, 9).unwrap(),
                "19:30",
                "#f43f5e",
                "Livestream",
            ),
            (
                "zzz",
                "Zenless Zone Zero",
                "Cập nhật Zenless Zone Zero 3.3",
                "update",
                NaiveDate::from_ymd_opt(2026, 10, 21).unwrap(),
                "06:00",
                "#38bdf8",
                "Update",
            ),
            (
                "genshin",
                "Genshin Impact",
                "Chương trình Đặc Biệt Genshin 7.1",
                "livestream",
                NaiveDate::from_ymd_opt(2026, 9, 12).unwrap(),
                "20:00",
                "#f43f5e",
                "Livestream",
            ),
            (
                "genshin",
                "Genshin Impact",
                "Cập nhật Genshin Impact 7.1",
                "update",
                NaiveDate::from_ymd_opt(2026, 9, 23).unwrap(),
                "06:00",
                "#38bdf8",
                "Update",
            ),
            (
                "hsr",
                "Honkai: Star Rail",
                "Chương trình Đặc Biệt Honkai: Star Rail 4.6",
                "livestream",
                NaiveDate::from_ymd_opt(2026, 9, 18).unwrap(),
                "19:30",
                "#f43f5e",
                "Livestream",
            ),
            (
                "hsr",
                "Honkai: Star Rail",
                "Cập nhật Honkai: Star Rail 4.6",
                "update",
                NaiveDate::from_ymd_opt(2026, 9, 28).unwrap(),
                "06:00",
                "#38bdf8",
                "Update",
            ),
        ];

        for (gid, gname, title, etype, date, time, color, icon) in fallbacks {
            let exists = events.iter().any(|e| {
                e.game_id.eq_ignore_ascii_case(gid)
                    && e.event_type.eq_ignore_ascii_case(etype)
                    && e.matches_date(date)
            });
            if !exists {
                events.push(make_event(
                    gid,
                    gname,
                    title.to_string(),
                    etype,
                    date,
                    time,
                    color,
                    icon,
                    title.to_string(),
                ));
            }
        }

        events
    }

    pub fn ensure_version_update_from_bp_end(&self, events: &mut Vec<CalendarEventItem>) {
        let games = [
            ("zzz", "Zenless Zone Zero"),
            ("genshin", "Genshin Impact"),
            ("hsr", "Honkai: Star Rail"),
        ];

        for (gid, gname) in games {
            let Some(lc) = self.lifecycle.get(gid) else {
                continue;
            };
            let active_ver = lc.active_version.trim();

            if let Some(cur_start) = parse_date_loose(&lc.start_date) {
                let prev_end = cur_start - chrono::Duration::days(1);
                let has_update = events.iter().any(|e| {
                    e.game_id.eq_ignore_ascii_case(gid)
                        && e.event_type.eq_ignore_ascii_case("update")
                        && e.matches_date(prev_end)
                });
                if !has_update {
                    let prev_ver = decrement_minor_version(active_ver);
                    let title = match prev_ver {
                        Some(pv) => crate::strings::fmt(
                            crate::strings::core_calendar::VERSION_END_TITLE,
                            &[("game", gname), ("version", &pv)],
                        ),
                        None => crate::strings::fmt(
                            crate::strings::core_calendar::VERSION_END_PREV_TITLE,
                            &[("game", gname)],
                        ),
                    };
                    let ver_label = if active_ver.is_empty() {
                        crate::strings::core_calendar::VERSION_NEW_FALLBACK
                    } else {
                        active_ver
                    };
                    events.push(make_event(
                        gid,
                        gname,
                        title,
                        "update",
                        prev_end,
                        "23:59",
                        "#f59e0b",
                        "Update",
                        crate::strings::fmt(
                            crate::strings::core_calendar::VERSION_END_DETAILS,
                            &[("version", ver_label)],
                        ),
                    ));
                }
            }

            let bp_end = parse_date_loose(&lc.bp_end_date);
            let next_rel = parse_date_loose(&lc.next_release_date);
            if bp_end.is_none() && next_rel.is_none() {
                continue;
            }

            let update_date = if let Some(bpe) = bp_end {
                let mut bp_wed = bpe + chrono::Duration::days(1);
                while bp_wed.weekday() != Weekday::Wed {
                    bp_wed += chrono::Duration::days(1);
                }
                let upper = bpe + chrono::Duration::days(7);
                events
                    .iter()
                    .find(|e| {
                        e.game_id.eq_ignore_ascii_case(gid)
                            && e.event_type.eq_ignore_ascii_case("update")
                            && !e.title.to_lowercase().starts_with("kết thúc")
                            && e.badge_color != "#f59e0b"
                            && e.parsed_date()
                                .is_some_and(|d| d > bpe && d <= upper)
                    })
                    .and_then(CalendarEventItem::parsed_date)
                    .unwrap_or(bp_wed)
            } else {
                next_rel.unwrap()
            };

            let end_ver_date = update_date - chrono::Duration::days(1);
            let next_ver = increment_minor_version(active_ver);

            if !events.iter().any(|e| {
                e.game_id.eq_ignore_ascii_case(gid)
                    && e.event_type.eq_ignore_ascii_case("update")
                    && e.matches_date(end_ver_date)
            }) {
                let next_lbl = next_ver
                    .as_deref()
                    .unwrap_or(crate::strings::core_calendar::VERSION_NEW_FALLBACK);
                events.push(make_event(
                    gid,
                    gname,
                    crate::strings::fmt(
                        crate::strings::core_calendar::VERSION_END_TITLE,
                        &[("game", gname), ("version", active_ver)],
                    )
                    .trim()
                    .to_string(),
                    "update",
                    end_ver_date,
                    "23:59",
                    "#f59e0b",
                    "Update",
                    crate::strings::fmt(
                        crate::strings::core_calendar::VERSION_END_ACTIVE_DETAILS,
                        &[("active", active_ver), ("next", next_lbl)],
                    ),
                ));
            }

            if !events.iter().any(|e| {
                e.game_id.eq_ignore_ascii_case(gid)
                    && e.event_type.eq_ignore_ascii_case("update")
                    && e.matches_date(update_date)
            }) {
                let title = match &next_ver {
                    Some(nv) => crate::strings::fmt(
                        crate::strings::core_calendar::UPDATE_TITLE,
                        &[("game", gname), ("version", nv)],
                    ),
                    None => crate::strings::fmt(
                        crate::strings::core_calendar::UPDATE_TITLE_NO_VER,
                        &[("game", gname)],
                    ),
                };
                let details = if let Some(bpe) = bp_end {
                    let dt = bpe.format("%d/%m/%Y").to_string();
                    crate::strings::fmt(
                        crate::strings::core_calendar::UPDATE_AFTER_BP_DETAILS,
                        &[("ver", &dt)],
                    )
                } else {
                    crate::strings::core_calendar::UPDATE_NEXT_SCHEDULE_DETAILS.to_string()
                };
                events.push(make_event(
                    gid,
                    gname,
                    title,
                    "update",
                    update_date,
                    "05:00",
                    "#38bdf8",
                    "Update",
                    details,
                ));
            }
        }
    }

    pub fn add_local_user_activities(&self, events: &mut Vec<CalendarEventItem>) {
        let mut by_date: BTreeMap<NaiveDate, Vec<String>> = BTreeMap::new();

        // 1. user_data/user_upload_history.json
        let hist_path = self.user_data_dir.join("user_upload_history.json");
        if let Ok(raw) = read_text_strip_bom(&hist_path) {
            if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&raw) {
                for item in arr {
                    let ts = item.get("timestamp").and_then(|v| v.as_str()).unwrap_or("");
                    if let Some(d) = parse_date_loose(ts) {
                        let title = item
                            .get("title")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or(crate::strings::core_calendar::ARTICLE_FALLBACK)
                            .to_string();
                        by_date.entry(d).or_default().push(title);
                    }
                }
            }
        }

        // 2. saves/*.json
        let saves_dir = self.project_root.join("saves");
        if let Ok(entries) = fs::read_dir(&saves_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                if p.extension()
                    .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("json"))
                {
                    if let Ok(meta) = entry.metadata() {
                        if let Ok(mtime) = meta.modified() {
                            let dt: DateTime<Local> = mtime.into();
                            let stem = p
                                .file_stem()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| {
                                    crate::strings::core_calendar::ARTICLE_FALLBACK.to_string()
                                });
                            by_date.entry(dt.date_naive()).or_default().push(stem);
                        }
                    }
                }
            }
        }

        for (date, titles) in by_date {
            let count = titles.len();
            if count == 0 {
                continue;
            }
            let count_s = count.to_string();
            let list_s = titles.join(", ");
            events.push(make_event(
                "all",
                crate::strings::core_calendar::UPLOAD_GAME_NAME,
                crate::strings::fmt(
                    crate::strings::core_calendar::UPLOAD_TITLE,
                    &[("count", &count_s)],
                ),
                "activity",
                date,
                "",
                "#10b981",
                "Activity",
                crate::strings::fmt(
                    crate::strings::core_calendar::UPLOAD_DETAILS,
                    &[("count", &count_s), ("list", &list_s)],
                ),
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn make_event(
    game_id: &str,
    game_name: &str,
    title: String,
    event_type: &str,
    date: NaiveDate,
    time_formatted: &str,
    badge_color: &str,
    icon_kind: &str,
    details: String,
) -> CalendarEventItem {
    let ds = date.format("%Y-%m-%d").to_string();
    CalendarEventItem {
        game_id: game_id.to_string(),
        game_name: game_name.to_string(),
        title,
        event_type: event_type.to_string(),
        date_string: ds.clone(),
        event_date: ds,
        date_formatted: date.format("%d/%m/%Y").to_string(),
        time_formatted: time_formatted.to_string(),
        badge_color: badge_color.to_string(),
        icon_kind: icon_kind.to_string(),
        details,
        is_projected: false,
    }
}

pub fn clean_version_title(title: &str) -> String {
    let cut = title
        .find(['"', '“', '”', '«', '»'])
        .map(|i| &title[..i])
        .unwrap_or(title);
    cut.trim()
        .trim_end_matches(['-', ':', '–', '—', ' '])
        .trim()
        .to_string()
}

pub fn filter_events(list: &[CalendarEventItem], filter_game: &str) -> Vec<CalendarEventItem> {
    let fg = filter_game.trim();
    let show_all = fg.is_empty() || fg.eq_ignore_ascii_case("all");
    list.iter()
        .filter(|item| !item.title.to_lowercase().starts_with("kết thúc battle pass"))
        .filter(|item| {
            show_all
                || item.game_id.eq_ignore_ascii_case(fg)
                || item.event_type.eq_ignore_ascii_case("activity")
        })
        .map(|item| {
            let mut cloned = item.clone();
            cloned.title = clean_version_title(&cloned.title);
            cloned
        })
        .collect()
}

fn parse_date_loose(s: &str) -> Option<NaiveDate> {
    let trimmed = s.trim();
    if trimmed.len() >= 10 {
        if let Ok(d) = NaiveDate::parse_from_str(&trimmed[..10], "%Y-%m-%d") {
            return Some(d);
        }
    }
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(trimmed, "%d/%m/%Y"))
        .or_else(|_| NaiveDate::parse_from_str(trimmed, "%Y/%m/%d"))
        .ok()
}

fn increment_minor_version(ver: &str) -> Option<String> {
    let clean = ver.trim().trim_start_matches(['v', 'V']);
    let (maj, min) = clean.split_once('.')?;
    let m: u32 = maj.parse().ok()?;
    let n: u32 = min.parse().ok()?;
    Some(format!("{m}.{}", n + 1))
}

fn decrement_minor_version(ver: &str) -> Option<String> {
    let clean = ver.trim().trim_start_matches(['v', 'V']);
    let (maj, min) = clean.split_once('.')?;
    let m: u32 = maj.parse().ok()?;
    let n: u32 = min.parse().ok()?;
    if n > 0 {
        Some(format!("{m}.{}", n - 1))
    } else {
        None
    }
}
