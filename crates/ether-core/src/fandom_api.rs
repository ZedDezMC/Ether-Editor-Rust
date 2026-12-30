use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Local};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::converter::{ETHER_AUTH_TOKEN, ETHER_CLIENT_HEADER};
use crate::paths::{read_text_strip_bom, write_text_atomic};
use crate::strings;

pub const VERCEL_RECENTCHANGES_URL: &str = "https://fandom-api-smoky.vercel.app";
pub const VERCEL_PROXY_URL: &str = "https://fandom-api-smoky.vercel.app/proxy";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 EtherEditor/1.0";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiRecentChangeItem {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub pageid: i64,
    #[serde(default)]
    pub revid: i64,
    #[serde(default)]
    pub old_revid: i64,
}

impl WikiRecentChangeItem {
    pub fn formatted_time(&self) -> String {
        if self.timestamp.is_empty() {
            return String::new();
        }
        DateTime::parse_from_rfc3339(&self.timestamp)
            .map(|dt| dt.with_timezone(&Local).format("%d/%m %H:%M").to_string())
            .unwrap_or_else(|_| self.timestamp.clone())
    }

    pub fn safe_comment(&self) -> &str {
        if self.comment.trim().is_empty() {
            strings::core_fandom::RC_NO_SUMMARY
        } else {
            &self.comment
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiRecentChangesResult {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub changes: Vec<WikiRecentChangeItem>,
}

#[derive(Debug, Clone, Default)]
pub struct WikiPublishResult {
    pub success: bool,
    pub message: String,
    pub page_id: i64,
    pub new_rev_id: i64,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WikiPageCheckResult {
    pub exists: bool,
    pub base_timestamp: Option<String>,
    pub start_timestamp: Option<String>,
    pub normalized_title: Option<String>,
    pub check_failed: bool,
}

pub fn get_subdomain(game: &str) -> String {
    let trimmed = game.trim();
    if trimmed.is_empty() {
        return "honkai-star-rail".to_string();
    }
    let key = trimmed.to_lowercase();
    if key == "hsr" || key == "hsr_en" || key.contains("star rail") {
        "honkai-star-rail".to_string()
    } else if key == "genshin" || key == "genshin_en" || key.contains("genshin") {
        "genshin-impact".to_string()
    } else if key == "zzz" || key == "zzz_en" || key.contains("zenless") {
        "zenless-zone-zero".to_string()
    } else {
        key
    }
}

pub struct FandomApiService {
    client: Client,
    base_dir: PathBuf,
}

impl FandomApiService {
    pub fn new(base_dir: &Path) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .gzip(true)
            .deflate(true)
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            base_dir: base_dir.to_path_buf(),
        }
    }

    fn apply_common_headers(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        req.header("User-Agent", USER_AGENT)
            .header("x-ether-auth-token", ETHER_AUTH_TOKEN)
            .header("x-ether-client", ETHER_CLIENT_HEADER)
    }

    pub async fn fetch_recent_changes(
        &self,
        game: &str,
        since: Option<&str>,
    ) -> WikiRecentChangesResult {
        let mut clean_game = game.trim().to_lowercase();
        if clean_game.is_empty() {
            clean_game = "hsr".to_string();
        }
        if clean_game.ends_with("_en") {
            clean_game = clean_game.replace("_en", "");
        }
        let since_clean = since.map(str::trim).filter(|s| !s.is_empty());

        // Attempt 1: Vercel aggregator
        let mut url1 = format!(
            "{VERCEL_RECENTCHANGES_URL}/?game={}&limit=10",
            urlencoding::encode(&clean_game)
        );
        if let Some(s) = since_clean {
            url1.push_str(&format!("&since={}", urlencoding::encode(s)));
        }
        if let Ok(resp) = self.apply_common_headers(self.client.get(&url1)).send().await {
            if resp.status().is_success() {
                if let Ok(parsed) = resp.json::<WikiRecentChangesResult>().await {
                    if parsed.status.eq_ignore_ascii_case("success") && !parsed.changes.is_empty() {
                        return parsed;
                    }
                }
            }
        }

        // Build MediaWiki VI recentchanges query
        let subdomain = get_subdomain(&clean_game);
        let host = format!("{subdomain}.fandom.com");
        let query = if let Some(s) = since_clean {
            format!(
                "action=query&list=recentchanges&rcstart={}&rcdir=newer&rclimit=10&rcprop=user|timestamp|title|comment&rcshow=!bot&format=json",
                urlencoding::encode(s)
            )
        } else {
            "action=query&list=recentchanges&rclimit=10&rcprop=user|timestamp|title|comment&rcshow=!bot&format=json".to_string()
        };

        // Attempt 2: Vercel proxy -> MediaWiki VI API
        let url2 = format!("{VERCEL_PROXY_URL}/vi/api.php?{query}");
        if let Ok(resp) = self
            .apply_common_headers(self.client.get(&url2).header("x-target-host", &host))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    let parsed = parse_mediawiki_recent_changes_json(&body, since_clean);
                    if !parsed.changes.is_empty() {
                        return parsed;
                    }
                }
            }
        }

        // Attempt 3: Direct Fandom MediaWiki VI API
        let url3 = format!("https://{host}/vi/api.php?{query}");
        match self.apply_common_headers(self.client.get(&url3)).send().await {
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(body) => parse_mediawiki_recent_changes_json(&body, since_clean),
                Err(e) => WikiRecentChangesResult {
                    status: "error".to_string(),
                    message: Some(strings::fmt(
                        strings::core_fandom::API_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    )),
                    changes: Vec::new(),
                },
            },
            Ok(_) => WikiRecentChangesResult {
                status: "error".to_string(),
                message: Some(strings::core_fandom::RC_FETCH_FAILED.to_string()),
                changes: Vec::new(),
            },
            Err(e) => WikiRecentChangesResult {
                status: "error".to_string(),
                message: Some(strings::fmt(
                    strings::core_fandom::API_CONNECT_ERROR,
                    &[("err", &e.to_string())],
                )),
                changes: Vec::new(),
            },
        }
    }

    pub async fn fetch_wiki_en_content(&self, game: &str, title: &str) -> Option<String> {
        let title_trimmed = title.trim();
        if title_trimmed.is_empty() {
            return None;
        }
        let subdomain = get_subdomain(game);
        let host = format!("{subdomain}.fandom.com");
        let enc_title = urlencoding::encode(title_trimmed);

        // Tier 1: Direct raw
        let u1 = format!("https://{host}/index.php?title={enc_title}&action=raw");
        if let Ok(resp) = self.apply_common_headers(self.client.get(&u1)).send().await {
            if resp.status().is_success() {
                if let Ok(text) = resp.text().await {
                    if !text.trim().is_empty() && !text.contains("<!DOCTYPE html>") {
                        return Some(text);
                    }
                }
            }
        }

        // Tier 2: Proxy raw
        let u2 = format!("{VERCEL_PROXY_URL}/index.php?title={enc_title}&action=raw");
        if let Ok(resp) = self
            .apply_common_headers(self.client.get(&u2).header("x-target-host", &host))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(text) = resp.text().await {
                    if !text.trim().is_empty() && !text.contains("<!DOCTYPE html>") {
                        return Some(text);
                    }
                }
            }
        }

        // Tier 3: Direct API
        let api_qs = format!(
            "action=query&prop=revisions&titles={enc_title}&rvslots=*&rvprop=content&format=json"
        );
        let u3 = format!("https://{host}/api.php?{api_qs}");
        if let Ok(resp) = self.apply_common_headers(self.client.get(&u3)).send().await {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    if let Some(wt) = extract_wikitext_from_mediawiki_json(&body) {
                        return Some(wt);
                    }
                }
            }
        }

        // Tier 4: Proxy API
        let u4 = format!("{VERCEL_PROXY_URL}/api.php?{api_qs}");
        if let Ok(resp) = self
            .apply_common_headers(self.client.get(&u4).header("x-target-host", &host))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    if let Some(wt) = extract_wikitext_from_mediawiki_json(&body) {
                        return Some(wt);
                    }
                }
            }
        }

        None
    }

    pub async fn fetch_wiki_en_vi_langlink(&self, game: &str, title: &str) -> Option<String> {
        let title_trimmed = title.trim();
        if title_trimmed.is_empty() {
            return None;
        }
        let subdomain = get_subdomain(game);
        let host = format!("{subdomain}.fandom.com");
        let enc_title = urlencoding::encode(title_trimmed);
        let api_qs = format!(
            "action=query&prop=langlinks&lllang=vi&titles={enc_title}&format=json"
        );

        let u1 = format!("https://{host}/api.php?{api_qs}");
        if let Ok(resp) = self.apply_common_headers(self.client.get(&u1)).send().await {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    if let Some(vi) = extract_vi_langlink_from_mediawiki_json(&body) {
                        return Some(vi);
                    }
                }
            }
        }

        let u2 = format!("{VERCEL_PROXY_URL}/api.php?{api_qs}");
        if let Ok(resp) = self
            .apply_common_headers(self.client.get(&u2).header("x-target-host", &host))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    return extract_vi_langlink_from_mediawiki_json(&body);
                }
            }
        }

        None
    }

    pub async fn fetch_wiki_vi_content(&self, game: &str, title: &str) -> Option<String> {
        let title_trimmed = title.trim();
        if title_trimmed.is_empty() {
            return None;
        }
        let subdomain = get_subdomain(game);
        let host = format!("{subdomain}.fandom.com");
        let enc_title = urlencoding::encode(title_trimmed);

        // Tier 1: Proxy raw
        let u1 = format!("{VERCEL_PROXY_URL}/vi/index.php?title={enc_title}&action=raw");
        if let Ok(resp) = self
            .apply_common_headers(self.client.get(&u1).header("x-target-host", &host))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(text) = resp.text().await {
                    if !text.trim().is_empty() && !text.contains("<!DOCTYPE html>") {
                        return Some(text);
                    }
                }
            }
        }

        // Tier 2: Proxy API
        let api_qs = format!(
            "action=query&prop=revisions&titles={enc_title}&rvslots=*&rvprop=content&format=json"
        );
        let u2 = format!("{VERCEL_PROXY_URL}/vi/api.php?{api_qs}");
        if let Ok(resp) = self
            .apply_common_headers(self.client.get(&u2).header("x-target-host", &host))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    if let Some(wt) = extract_wikitext_from_mediawiki_json(&body) {
                        return Some(wt);
                    }
                }
            }
        }

        None
    }

    pub async fn check_wiki_vi_page_exists(&self, game: &str, title: &str) -> WikiPageCheckResult {
        let mut res = WikiPageCheckResult::default();
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return res;
        }
        let host = format!("{}.fandom.com", get_subdomain(game));
        let url = format!(
            "{VERCEL_PROXY_URL}/vi/api.php?action=query&prop=revisions&rvprop=timestamp&curtimestamp=1&titles={}&format=json",
            urlencoding::encode(trimmed)
        );
        let Ok(resp) = self
            .apply_common_headers(self.client.get(&url).header("x-target-host", &host))
            .send()
            .await
        else {
            res.check_failed = true;
            return res;
        };
        let Ok(root_val) = resp.json::<Value>().await else {
            res.check_failed = true;
            return res;
        };

        res.start_timestamp = root_val
            .get("curtimestamp")
            .and_then(|v| v.as_str())
            .map(String::from);

        if let Some(Value::Object(pages)) = root_val.pointer("/query/pages") {
            if let Some((_, page_val)) = pages.iter().next() {
                res.normalized_title = page_val
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(String::from);
                if page_val.get("missing").is_none() {
                    res.exists = true;
                    res.base_timestamp = page_val
                        .pointer("/revisions/0/timestamp")
                        .and_then(|v| v.as_str())
                        .map(String::from);
                }
            }
        }
        res
    }

    pub async fn verify_bot_password(
        &self,
        game: &str,
        bot_user: &str,
        bot_password: &str,
    ) -> WikiPublishResult {
        self.publish_wiki_vi_internal(game, bot_user, bot_password, "", "", "", None, None, true)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn publish_wiki_vi(
        &self,
        game: &str,
        bot_user: &str,
        bot_password: &str,
        title: &str,
        content: &str,
        summary: &str,
        base_timestamp: Option<&str>,
        start_timestamp: Option<&str>,
    ) -> WikiPublishResult {
        self.publish_wiki_vi_internal(
            game,
            bot_user,
            bot_password,
            title,
            content,
            summary,
            base_timestamp,
            start_timestamp,
            false,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn publish_wiki_vi_internal(
        &self,
        game: &str,
        bot_user: &str,
        bot_password: &str,
        title: &str,
        content: &str,
        summary: &str,
        base_timestamp: Option<&str>,
        start_timestamp: Option<&str>,
        is_verify_only: bool,
    ) -> WikiPublishResult {
        if bot_user.trim().is_empty() || bot_password.trim().is_empty() {
            return WikiPublishResult {
                success: false,
                message: strings::core_fandom::BOT_MISSING_CREDS.to_string(),
                ..Default::default()
            };
        }
        if !is_verify_only && title.trim().is_empty() {
            return WikiPublishResult {
                success: false,
                message: strings::core_fandom::PUBLISH_MISSING_TITLE.to_string(),
                ..Default::default()
            };
        }

        let host = format!("{}.fandom.com", get_subdomain(game));
        let base_api = format!("{VERCEL_PROXY_URL}/vi/api.php");
        let mut cookie_header = String::new();

        // Step 1: Login token
        let step1_url = format!("{base_api}?action=query&meta=tokens&type=login&format=json");
        let resp1 = match self
            .apply_common_headers(self.client.get(&step1_url).header("x-target-host", &host))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                return WikiPublishResult {
                    success: false,
                    message: strings::fmt(
                        strings::core_fandom::PUBLISH_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    ),
                    ..Default::default()
                };
            }
        };
        cookie_header = extract_and_merge_cookies(&cookie_header, resp1.headers());
        let json1: Value = match resp1.json().await {
            Ok(v) => v,
            Err(e) => {
                return WikiPublishResult {
                    success: false,
                    message: strings::fmt(
                        strings::core_fandom::PUBLISH_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    ),
                    ..Default::default()
                };
            }
        };
        let login_token = json1
            .pointer("/query/tokens/logintoken")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if login_token.is_empty() {
            return WikiPublishResult {
                success: false,
                message: strings::core_fandom::LOGIN_TOKEN_FAILED.to_string(),
                ..Default::default()
            };
        }

        // Step 2: Login with BotPassword
        let mut req2 = self
            .apply_common_headers(self.client.post(&base_api).header("x-target-host", &host))
            .form(&[
                ("action", "login"),
                ("lgname", bot_user.trim()),
                ("lgpassword", bot_password.trim()),
                ("lgtoken", login_token.as_str()),
                ("format", "json"),
            ]);
        if !cookie_header.is_empty() {
            req2 = req2.header("Cookie", &cookie_header);
        }
        let resp2 = match req2.send().await {
            Ok(r) => r,
            Err(e) => {
                return WikiPublishResult {
                    success: false,
                    message: strings::fmt(
                        strings::core_fandom::PUBLISH_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    ),
                    ..Default::default()
                };
            }
        };
        cookie_header = extract_and_merge_cookies(&cookie_header, resp2.headers());
        let json2: Value = match resp2.json().await {
            Ok(v) => v,
            Err(e) => {
                return WikiPublishResult {
                    success: false,
                    message: strings::fmt(
                        strings::core_fandom::PUBLISH_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    ),
                    ..Default::default()
                };
            }
        };
        let login_result = json2
            .pointer("/login/result")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if !login_result.eq_ignore_ascii_case("Success") {
            let reason = json2
                .pointer("/login/reason")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(if login_result.is_empty() {
                    strings::core_fandom::BOT_WRONG_PASSWORD
                } else {
                    login_result
                });
            return WikiPublishResult {
                success: false,
                message: strings::fmt(strings::core_fandom::BOT_LOGIN_FAILED, &[("reason", reason)]),
                ..Default::default()
            };
        }

        if is_verify_only {
            return WikiPublishResult {
                success: true,
                message: strings::core_fandom::BOT_VERIFY_SUCCESS.to_string(),
                ..Default::default()
            };
        }

        // Step 3: CSRF token
        let step3_url = format!("{base_api}?action=query&meta=tokens&type=csrf&format=json");
        let mut req3 = self
            .apply_common_headers(self.client.get(&step3_url).header("x-target-host", &host));
        if !cookie_header.is_empty() {
            req3 = req3.header("Cookie", &cookie_header);
        }
        let resp3 = match req3.send().await {
            Ok(r) => r,
            Err(e) => {
                return WikiPublishResult {
                    success: false,
                    message: strings::fmt(
                        strings::core_fandom::PUBLISH_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    ),
                    ..Default::default()
                };
            }
        };
        cookie_header = extract_and_merge_cookies(&cookie_header, resp3.headers());
        let json3: Value = match resp3.json().await {
            Ok(v) => v,
            Err(e) => {
                return WikiPublishResult {
                    success: false,
                    message: strings::fmt(
                        strings::core_fandom::PUBLISH_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    ),
                    ..Default::default()
                };
            }
        };
        let csrf_token = json3
            .pointer("/query/tokens/csrftoken")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if csrf_token.is_empty() {
            return WikiPublishResult {
                success: false,
                message: strings::core_fandom::CSRF_TOKEN_FAILED.to_string(),
                ..Default::default()
            };
        }

        // Step 4: Edit / Publish
        let effective_summary = if summary.trim().is_empty() {
            strings::translate::PUBLISH_SUMMARY_DEFAULT
        } else {
            summary.trim()
        };
        let mut form_fields: Vec<(&str, &str)> = vec![
            ("action", "edit"),
            ("title", title.trim()),
            ("text", content),
            ("summary", effective_summary),
            ("token", &csrf_token),
            ("bot", "1"),
            ("format", "json"),
        ];
        if let Some(bt) = base_timestamp.filter(|s| !s.is_empty()) {
            form_fields.push(("basetimestamp", bt));
        }
        if let Some(st) = start_timestamp.filter(|s| !s.is_empty()) {
            form_fields.push(("starttimestamp", st));
        }

        let mut req4 = self
            .apply_common_headers(self.client.post(&base_api).header("x-target-host", &host))
            .form(&form_fields);
        if !cookie_header.is_empty() {
            req4 = req4.header("Cookie", &cookie_header);
        }
        let resp4 = match req4.send().await {
            Ok(r) => r,
            Err(e) => {
                return WikiPublishResult {
                    success: false,
                    message: strings::fmt(
                        strings::core_fandom::PUBLISH_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    ),
                    ..Default::default()
                };
            }
        };
        let json4: Value = match resp4.json().await {
            Ok(v) => v,
            Err(e) => {
                return WikiPublishResult {
                    success: false,
                    message: strings::fmt(
                        strings::core_fandom::PUBLISH_CONNECT_ERROR,
                        &[("err", &e.to_string())],
                    ),
                    ..Default::default()
                };
            }
        };

        if let Some(err_obj) = json4.get("error") {
            let code = err_obj.get("code").and_then(|v| v.as_str()).unwrap_or("");
            let info = err_obj
                .get("info")
                .and_then(|v| v.as_str())
                .unwrap_or(strings::core_fandom::MEDIAWIKI_ERROR_FALLBACK);
            let msg = if code.eq_ignore_ascii_case("editconflict") {
                strings::core_fandom::EDIT_CONFLICT.to_string()
            } else {
                strings::fmt(strings::core_fandom::PUBLISH_ERROR, &[("info", info)])
            };
            return WikiPublishResult {
                success: false,
                message: msg,
                ..Default::default()
            };
        }

        if let Some(edit_obj) = json4.get("edit") {
            if edit_obj
                .get("result")
                .and_then(|v| v.as_str())
                .is_some_and(|r| r.eq_ignore_ascii_case("Success"))
            {
                let page_id = edit_obj.get("pageid").and_then(|v| v.as_i64()).unwrap_or(0);
                let new_rev_id = edit_obj
                    .get("newrevid")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let res_title = edit_obj
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or(title.trim())
                    .to_string();
                self.record_user_upload_success(game, &res_title, page_id, new_rev_id);
                return WikiPublishResult {
                    success: true,
                    message: strings::core_fandom::PUBLISH_SUCCESS.to_string(),
                    page_id,
                    new_rev_id,
                    title: Some(res_title),
                };
            }
        }

        WikiPublishResult {
            success: false,
            message: strings::core_fandom::PUBLISH_NO_CONFIRM.to_string(),
            ..Default::default()
        }
    }

    /// Calls Fandom MediaWiki `action=parse` via Vercel proxy to render live HTML for WebView2 preview.
    pub async fn parse_wikitext_to_html(
        &self,
        game: &str,
        title: &str,
        wikitext: &str,
    ) -> Result<String, String> {
        let host = format!("{}.fandom.com", get_subdomain(game));
        let url = format!("{VERCEL_PROXY_URL}/vi/api.php");
        let effective_title = if title.trim().is_empty() {
            "Preview"
        } else {
            title.trim()
        };

        let resp = self
            .apply_common_headers(self.client.post(&url).header("x-target-host", &host))
            .form(&[
                ("action", "parse"),
                ("title", effective_title),
                ("text", wikitext),
                ("contentmodel", "wikitext"),
                ("prop", "text"),
                ("disablelimitreport", "1"),
                ("disableeditsection", "1"),
                ("format", "json"),
            ])
            .send()
            .await
            .map_err(|e| strings::fmt(strings::core_fandom::PARSE_API_ERROR, &[("err", &e.to_string())]))?;

        let val: Value = resp
            .json()
            .await
            .map_err(|e| strings::fmt(strings::core_fandom::PARSE_JSON_ERROR, &[("err", &e.to_string())]))?;

        val.pointer("/parse/text/*")
            .and_then(|v| v.as_str())
            .map(String::from)
            .ok_or_else(|| strings::core_fandom::PARSE_NO_HTML.to_string())
    }

    pub fn record_user_upload_success(&self, game: &str, title: &str, page_id: i64, rev_id: i64) {
        let user_data_dir = self.base_dir.join("user_data");
        let _ = fs::create_dir_all(&user_data_dir);
        let path = user_data_dir.join("user_upload_history.json");

        let mut list: Vec<Value> = read_text_strip_bom(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<Value>>(&raw).ok())
            .unwrap_or_default();

        let mut entry = Map::new();
        entry.insert(
            "timestamp".into(),
            Value::String(Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()),
        );
        entry.insert(
            "game".into(),
            Value::String(if game.is_empty() { "all" } else { game }.to_string()),
        );
        entry.insert("title".into(), Value::String(title.to_string()));
        entry.insert("pageid".into(), Value::from(page_id));
        entry.insert("revid".into(), Value::from(rev_id));
        list.push(Value::Object(entry));

        if let Ok(json) = serde_json::to_string(&list) {
            let _ = write_text_atomic(&path, &json);
        }
    }
}

pub fn parse_mediawiki_recent_changes_json(
    json: &str,
    since: Option<&str>,
) -> WikiRecentChangesResult {
    let mut result = WikiRecentChangesResult {
        status: "success".to_string(),
        message: None,
        changes: Vec::new(),
    };
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return result;
    };
    let Some(arr) = val
        .pointer("/query/recentchanges")
        .and_then(|v| v.as_array())
    else {
        return result;
    };

    for item in arr {
        let ts = item
            .get("timestamp")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if since.is_some_and(|s| !s.is_empty() && s == ts) {
            continue;
        }
        result.changes.push(WikiRecentChangeItem {
            title: item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            user: item
                .get("user")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            timestamp: ts,
            comment: item
                .get("comment")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            pageid: 0,
            revid: 0,
            old_revid: 0,
        });
    }

    if since.is_some_and(|s| !s.is_empty()) {
        result.changes.reverse();
    }
    result
}

pub fn extract_wikitext_from_mediawiki_json(json: &str) -> Option<String> {
    let val: Value = serde_json::from_str(json).ok()?;
    let pages = val.pointer("/query/pages")?.as_object()?;
    for page in pages.values() {
        if !page.is_object() || page.get("missing").is_some() {
            continue;
        }
        if let Some(rev0) = page.pointer("/revisions/0") {
            if let Some(s) = rev0.pointer("/slots/main/*").and_then(|v| v.as_str()) {
                return Some(s.to_string());
            }
            if let Some(s) = rev0.get("*").and_then(|v| v.as_str()) {
                return Some(s.to_string());
            }
        }
    }
    None
}

/// Extracts the Vietnamese `langlinks` target (`lllang=vi`) from a MediaWiki query JSON payload.
pub fn extract_vi_langlink_from_mediawiki_json(json: &str) -> Option<String> {
    let val: Value = serde_json::from_str(json).ok()?;
    let pages = val.pointer("/query/pages")?.as_object()?;
    for (id, page) in pages {
        if id == "-1" || page.get("missing").is_some() {
            continue;
        }
        if let Some(links) = page.get("langlinks").and_then(|v| v.as_array()) {
            for link in links {
                let lang = link.get("lang").and_then(|v| v.as_str()).unwrap_or("");
                if lang.eq_ignore_ascii_case("vi") {
                    if let Some(title) = link.get("*").and_then(|v| v.as_str()) {
                        let trimmed = title.trim();
                        if !trimmed.is_empty() {
                            return Some(trimmed.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

/// Collects candidate Vietnamese article titles in priority order, deduplicating case-insensitively.
pub fn collect_vi_title_candidates(
    user_title_vi: Option<&str>,
    langlink_vi: Option<&str>,
    other_langs_vi: Option<&str>,
    db_or_glossary_vi: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in [user_title_vi, langlink_vi, other_langs_vi, db_or_glossary_vi]
        .into_iter()
        .flatten()
    {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.iter().any(|existing| existing.eq_ignore_ascii_case(trimmed)) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub fn extract_and_merge_cookies(
    existing: &str,
    headers: &reqwest::header::HeaderMap,
) -> String {
    let mut pairs: Vec<String> = existing
        .split("; ")
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .collect();

    for val in headers.get_all(reqwest::header::SET_COOKIE) {
        let Ok(sc) = val.to_str() else {
            continue;
        };
        let pair = sc.split(';').next().unwrap_or("").trim();
        let Some((name, _)) = pair.split_once('=') else {
            continue;
        };
        let prefix = format!("{}=", name.trim());
        pairs.retain(|p| !p.starts_with(&prefix));
        pairs.push(pair.to_string());
    }

    pairs.join("; ")
}
