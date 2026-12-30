use std::fs;
use std::io::Write;
use std::path::Path;

use flate2::{Compression, write::GzEncoder};
use tempfile::TempDir;

use ether_core::{
    assistant::{
        apply_auto_rules, apply_infobox, apply_interwiki, apply_pill_to_text, apply_prose,
        apply_refs, apply_wikilinks, build_bulk_prose_prompt, parse_bulk_prose_output,
        scan_wikitext,
    },
    calendar::{CalendarEventItem, clean_version_title, filter_events},
    converter::{get_nickname, normalize_text, process_and_merge},
    database::{
        DatabaseService, adapt_translation_style, clean_string_for_exact_match,
        extract_numeric_color_tokens, get_term_search_variants, restore_color_placeholders,
        split_trailing_ref_tags,
    },
    discord_rpc::{encode_ipc_packet, get_system_idle_seconds},
    download::{
        DownloadService, check_and_decompress_gzip, get_raw_url, is_version_newer,
    },
    fandom_api::{
        extract_and_merge_cookies, extract_wikitext_from_mediawiki_json, get_subdomain,
        parse_mediawiki_recent_changes_json,
    },
    glossary::GlossaryService,
    history::HistoryService,
    logic::{
        LogicService, adapt_dialogue_markup, contains_item_quantity,
        extract_interwiki_from_other_languages, extract_vietnamese_title_from_wikitext,
        localize_stat_annotation, parse_html_clipboard_titles, parse_queue_input_titles,
    },
    paths::{has_whole_word_ci, replace_whole_word_ci, resolve_project_root},
    project::ProjectService,
    rules::{
        AssistantRuleService, TemplateTracker, build_regex_from_pattern, extract_leftover_lines,
        is_dialogue_line,
    },
    session::{AssistantState, LookupFlag, TabSessionContainer, TabSessionItem, preview_cache_key},
    settings::{AppSettingsConfig, DPAPI_PREFIX},
    theme::{AppTheme, ThemeStore},
    updater::{cleanup_previous_update_backup, extract_zip_bytes_with_exe_swap},
    wikitext::{SyntaxMode, TokenKind, tokenize_line},
};

#[test]
fn reads_real_repo_glossary_and_versions() {
    let root = resolve_project_root(Some(Path::new(env!("CARGO_MANIFEST_DIR"))));
    let glossary = GlossaryService::new(&root);
    assert_eq!(glossary.lookup_ci("Dialogue"), Some("Lời Thoại"));
    assert_eq!(glossary.lookup_ci("Wave 1"), Some("Lượt 1"));
    assert_eq!(glossary.lookup_ci("change history"), Some("Lịch Sử Cập Nhật"));

    let dl = DownloadService::new(&root);
    let versions = dl.load_versions();
    for key in ["hsr", "genshin", "zzz_detected"] {
        let v = versions
            .get(key)
            .unwrap_or_else(|| panic!("missing key '{key}' in gamedata/versions.json"));
        assert!(v.starts_with('v'), "unexpected version format for '{key}': {v}");
    }
}

#[test]
fn settings_dpapi_roundtrip_and_legacy_plaintext_read() {
    let tmp = TempDir::new().unwrap();
    // 1. Legacy plaintext C# app_settings.json
    let legacy = r#"{
        "FontFamily": "Segoe UI (Mặc định)",
        "FontSize": "15",
        "LineHeight": "1.8",
        "UpdateInterval": "60 phút (1 giờ)",
        "AutoScanRecent": true,
        "AutoSaveInterval": "10 phút",
        "AutoSaveOnType": true,
        "EnableDiscordRpc": true,
        "PromptSaveOnExitApp": false,
        "BotUser": "EtherBot@WikiBot",
        "BotPassword": "SuperSecretBotPassword123",
        "CustomBatchPrompt": null,
        "ScannedFonts": ["Consolas"]
    }"#;
    fs::write(tmp.path().join("app_settings.json"), legacy).unwrap();

    let loaded = AppSettingsConfig::load_from_dir(tmp.path());
    assert_eq!(loaded.font_family, "JetBrains Mono");
    assert_eq!(loaded.font_size_px(), 15.0);
    assert_eq!(loaded.line_height_scale(), 1.8);
    assert_eq!(loaded.recent_changes_interval_secs(), 3600);
    assert_eq!(loaded.auto_save_interval_secs(), Some(600));
    assert_eq!(loaded.bot_password, "SuperSecretBotPassword123");
    assert!(loaded.validate_bot_credentials().is_ok());

    // 2. Save from Rust -> encrypted with dpapi: prefix on disk, decrypted on reload
    loaded.save_to_dir(tmp.path()).unwrap();
    let on_disk = fs::read_to_string(tmp.path().join("app_settings.json")).unwrap();
    assert!(on_disk.contains(DPAPI_PREFIX));
    assert!(!on_disk.contains("SuperSecretBotPassword123"));

    let reloaded = AppSettingsConfig::load_from_dir(tmp.path());
    assert_eq!(reloaded.bot_password, "SuperSecretBotPassword123");
}

#[test]
fn session_project_history_and_theme_compat() {
    let tmp = TempDir::new().unwrap();

    // Theme
    let ts = ThemeStore::new(tmp.path());
    assert_eq!(ts.load(), AppTheme::Dark);
    ts.save(AppTheme::Light).unwrap();
    assert_eq!(ts.load(), AppTheme::Light);

    // Project save + load + legacy ether_source fallback
    let proj = ProjectService::new(tmp.path());
    let mut astate = AssistantState::default();
    astate.wikilink_map.insert("Kafka".into(), "Kafka".into());
    astate.lookup_flags.push(LookupFlag {
        phrase: "Stellaron".into(),
        is_done: false,
        lines: vec![1, 5],
    });
    let saved = proj.save_workspace(
        "kafka_test",
        "[[Kafka]] source",
        "[[Kafka]] đích",
        "hsr",
        "Kafka",
        "Kafka",
        Some(&astate),
    );
    assert!(saved.ok);
    assert!(saved.path.ends_with("kafka_test.json"));

    let loaded = proj.load_file("kafka_test.json");
    assert!(loaded.ok);
    assert_eq!(loaded.file_type, "project");
    assert_eq!(loaded.source, "[[Kafka]] source");
    assert_eq!(loaded.target, "[[Kafka]] đích");
    assert_eq!(loaded.assistant_state.unwrap().lookup_flags.len(), 1);

    // Legacy ether_source format
    fs::write(
        proj.saves_dir().join("legacy.json"),
        "\u{FEFF}{\"ether_source\":\"old src\",\"ether_target\":\"old tgt\",\"game\":\"genshin\"}",
    )
    .unwrap();
    let leg = proj.load_file("legacy.json");
    assert!(leg.ok);
    assert_eq!(leg.source, "old src");
    assert_eq!(leg.target, "old tgt");
    assert_eq!(leg.game, "genshin");

    // Plain wikitext fallback
    fs::write(proj.saves_dir().join("raw.wiki"), "== Dialogue ==\nHello").unwrap();
    let raw = proj.load_file("raw.wiki");
    assert!(raw.ok);
    assert_eq!(raw.file_type, "text");

    // History
    let hist = HistoryService::new(tmp.path());
    hist.add_entry(
        "hsr",
        &saved.path.to_string_lossy(),
        "kafka_test.json",
        "JSON",
    )
    .unwrap();
    assert_eq!(hist.get_recent_files().len(), 1);
    assert!(hist.merged_recent_files(&proj).len() >= 3);

    // Session roundtrip
    let mut sess = TabSessionContainer::default();
    sess.article_queue = vec!["Acheron".into(), "Aventurine".into()];
    sess.current_queue_index = 0;
    sess.tabs.push(TabSessionItem {
        id: 1,
        title: Some("kafka_test.json".into()),
        file_path: Some(saved.path.to_string_lossy().to_string()),
        content: Some("Target".into()),
        is_active: true,
        is_preview_active: true,
        assistant_state: Some(astate),
        ..Default::default()
    });
    sess.save_to_dir(tmp.path()).unwrap();
    let sess2 = TabSessionContainer::load_from_dir(tmp.path()).unwrap();
    assert_eq!(sess2.tabs.len(), 1);
    assert!(!sess2.tabs[0].is_preview_active); // Always reset to false on restore
    assert_eq!(preview_cache_key("hsr", "abc").len(), 32);
}

#[test]
fn converter_normalize_text_matches_csharp_rules() {
    assert_eq!(get_nickname("en", "hsr"), "(Trailblazer)");
    assert_eq!(get_nickname("vi", "hsr"), "(Nhà Khai Phá)");
    assert_eq!(get_nickname("en", "genshin"), "{{Traveler}}");

    let input = "<unbreak><color=#dbc291ff>Break</color> & <color=#f29e38ff>50%</color> — {NICKNAME} {M#he}{F#she} {RUBY_B#Kana}Kanji{RUBY_E#} <u>Follow-up</u> <u>_keep_</u>\\nLine2</unbreak>";
    let out = normalize_text(input, "vi", "hsr");
    assert_eq!(
        out,
        "{{Color|keyword|nobold=1|Break}} & {{Color|highlight|nobold=1|50%}} &mdash; (Nhà Khai Phá) {{MC|f=she|m=he}} {{Rubi|Kanji|Kana}} {{Extra Effect|Follow-up}} <u>_keep_</u><br />Line2"
    );

    assert_eq!(
        normalize_text("Hello (Traveler) and (Nhà Lữ Hành)", "vi", "genshin"),
        "Hello {{Traveler}} and {{Traveler}}"
    );

    // ProcessAndMerge
    let tmp = TempDir::new().unwrap();
    let en = tmp.path().join("en.json");
    let vi = tmp.path().join("vi.json");
    let merged = tmp.path().join("merged.json");
    fs::write(&en, r#"{"100":"<b>Trailblazer</b>","200":{"name":"ATK","description":"Line1\nLine2"}}"#).unwrap();
    fs::write(&vi, r#"{"100":"<b>Nhà Khai Phá</b>","200":{"name":"Tấn Công","description":"Dòng1\nDòng2"}}"#).unwrap();
    assert!(process_and_merge("hsr", &en, &vi, &merged));
    let m_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&merged).unwrap()).unwrap();
    assert_eq!(m_json["100"]["name_vi"], "Nhà Khai Phá");
    assert_eq!(m_json["200"]["description_vi"], "Dòng1<br />Dòng2");
}

#[test]
fn sqlite_database_udfs_queries_and_placeholder_substitution() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("gamedata")).unwrap();

    // Seed merged hsr.json for DB import
    let hsr_json = r#"{
        "1": { "name_en": "Trailblazer", "name_vi": "Nhà Khai Phá", "description_en": "", "description_vi": "" },
        "2": { "name_en": "Astral Express", "name_vi": "Đội Tàu Astral", "description_en": "A cosmic train.", "description_vi": "Đoàn tàu vũ trụ." },
        "3": {
            "name_en": "Skill A",
            "name_vi": "Kỹ Năng A",
            "description_en": "Deals {{Color|highlight|nobold=1|#1[i]%}} Fire DMG to a single enemy.",
            "description_vi": "Gây Sát Thương Hỏa cho 1 kẻ địch bằng {{Color|highlight|nobold=1|#1[i]%}} Tấn Công."
        },
        "4": { "name_en": "<i>Dirty</i> — Text", "name_vi": "Văn bản — cũ", "description_en": "", "description_vi": "" },
        "5": {
            "name_en": "Light Cone Passive",
            "name_vi": "Nội Tại Nón Ánh Sáng",
            "description_en": "Increases the wearer's ATK by #1[i]%.",
            "description_vi": "Tăng Tấn Công của người trang bị thêm #1[i]%."
        }
    }"#;
    fs::write(tmp.path().join("gamedata").join("hsr.json"), hsr_json).unwrap();

    let db_path = tmp.path().join("db").join("bot_data.db");
    let db = DatabaseService::with_db_path(tmp.path(), db_path.clone());
    let msg = db.import_single_game("hsr", |_, _| {});
    assert!(msg.contains("Imported 5 items"), "got: {msg}");
    assert!(db.has_game_data("hsr"));
    assert_eq!(db.get_installed_games().len(), 1);

    // Exact lookup + variant matching
    let exact = db
        .get_translation_by_source_text(Some("hsr"), "[[Astral Express]]", "en_to_vi")
        .unwrap();
    assert_eq!(exact, "Đội Tàu Astral");

    // Bulk lookup with numeric color token + trailing <ref> reattachment
    let query_skill = "Deals {{Color|h|120%}} Fire DMG to a single enemy.<ref>Note</ref>";
    let query_bare = "Increases the wearer's ATK by 24%.";
    let bulk = db.get_bulk_translations(
        Some("hsr"),
        &[query_skill.to_string(), query_bare.to_string()],
        "en_to_vi",
    );
    let translated = bulk.get(query_skill).expect("color placeholder match");
    assert!(translated.contains("{{Color|h|120%}}"));
    assert!(translated.ends_with("<ref>Note</ref>"));
    assert_eq!(
        bulk.get(query_bare).map(String::as_str),
        Some("Tăng Tấn Công của người trang bị thêm 24%.")
    );

    // Paginated search
    let page = db.search_game_data_paginated(Some("hsr"), "Astral", "En", false, 1, 20);
    assert_eq!(page.total_count, 1);
    assert_eq!(page.items[0].name_vi, "Đội Tàu Astral");

    // Verify HAS_WORD & CLEAN_EXACT UDFs directly
    assert!(has_whole_word_ci("Nhà Khai Phá đến rồi", "khai phá"));
    assert!(!has_whole_word_ci("KhaiPhá", "khai"));
    assert_eq!(
        clean_string_for_exact_match(" \u{00A0}Hello\u{200B} World\u{FEFF} "),
        "hello world"
    );

    // Helper checks
    let (toks, pvars) = extract_numeric_color_tokens("Gain {{Color|h|25%}} ATK");
    assert_eq!(toks, vec!["{{Color|h|25%}}"]);
    assert_eq!(pvars.len(), 3);
    assert_eq!(
        restore_color_placeholders("Tăng {{Color|highlight|nobold=1|#1[i]%}} ATK", &toks),
        "Tăng {{Color|h|25%}} ATK"
    );
    let (body, refs) = split_trailing_ref_tags("Hello world.<ref>A</ref> <ref name=\"x\"/>");
    assert_eq!(body, "Hello world.");
    assert_eq!(refs, "<ref>A</ref> <ref name=\"x\"/>");
    assert!(get_term_search_variants("[[Kafka|Thợ Săn]]").contains(&"Kafka".to_string()));
    assert_eq!(
        adapt_translation_style("'''Bold'''", "Đậm"),
        "'''Đậm'''"
    );
}

#[test]
fn download_helpers_gzip_and_version_comparison() {
    assert_eq!(
        get_raw_url("https://github.com/DimbreathBot/TurnBasedGameData.git", "main", "TextMap/TextMapEN.json"),
        "https://raw.githubusercontent.com/DimbreathBot/TurnBasedGameData/main/TextMap/TextMapEN.json"
    );
    assert_eq!(
        get_raw_url("https://git.mero.moe/dimbreath/ZenlessData.git", "master", "TextMap/a.json"),
        "https://git.mero.moe/dimbreath/ZenlessData/raw/branch/master/TextMap/a.json"
    );
    assert!(is_version_newer("v4.7", "v4.6"));
    assert!(!is_version_newer("v4.6", "v4.6"));
    assert!(!is_version_newer("v---", "v4.6"));

    // Gzip detection + decompression
    let tmp = TempDir::new().unwrap();
    let p = tmp.path().join("test.json");
    {
        let f = fs::File::create(&p).unwrap();
        let mut enc = GzEncoder::new(f, Compression::default());
        enc.write_all(br#"{"1":"hello"}"#).unwrap();
        enc.finish().unwrap();
    }
    check_and_decompress_gzip(&p).unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), r#"{"1":"hello"}"#);
}

#[test]
fn fandom_api_and_calendar_parsers() {
    assert_eq!(get_subdomain("hsr_en"), "honkai-star-rail");
    assert_eq!(get_subdomain("Genshin Impact"), "genshin-impact");
    assert_eq!(get_subdomain("zzz"), "zenless-zone-zero");

    let rc_json = r#"{"query":{"recentchanges":[
        {"title":"Page 1","user":"A","timestamp":"2026-01-01T10:00:00Z","comment":"first"},
        {"title":"Page 2","user":"B","timestamp":"2026-01-01T11:00:00Z","comment":""}
    ]}}"#;
    let res = parse_mediawiki_recent_changes_json(rc_json, Some("2026-01-01T10:00:00Z"));
    assert_eq!(res.changes.len(), 1);
    assert_eq!(res.changes[0].title, "Page 2");
    assert_eq!(res.changes[0].safe_comment(), ether_core::strings::core_fandom::RC_NO_SUMMARY);

    let wt_json = r#"{"query":{"pages":{"123":{"revisions":[{"slots":{"main":{"*":"== Hello =="}}}]}}}}"#;
    assert_eq!(
        extract_wikitext_from_mediawiki_json(wt_json).as_deref(),
        Some("== Hello ==")
    );

    let mut headers = reqwest::header::HeaderMap::new();
    headers.append("set-cookie", "session=abc; Path=/; HttpOnly".parse().unwrap());
    headers.append("set-cookie", "token=xyz; Secure".parse().unwrap());
    let merged = extract_and_merge_cookies("session=old; keep=1", &headers);
    assert!(merged.contains("keep=1"));
    assert!(merged.contains("session=abc"));
    assert!(merged.contains("token=xyz"));
    assert!(!merged.contains("session=old"));

    // Calendar helpers
    assert_eq!(clean_version_title("Cập nhật HSR 4.6: \"Ánh Sao\" — "), "Cập nhật HSR 4.6");
    let filtered = filter_events(
        &[
            CalendarEventItem {
                game_id: "hsr".into(),
                title: "Kết thúc Battle Pass 4.5".into(),
                event_type: "update".into(),
                ..Default::default()
            },
            CalendarEventItem {
                game_id: "hsr".into(),
                title: "Cập nhật HSR 4.6".into(),
                event_type: "update".into(),
                ..Default::default()
            },
        ],
        "hsr",
    );
    assert_eq!(filtered.len(), 1);
}

#[test]
fn assistant_rules_logic_and_queue_parsing() {
    let tmp = TempDir::new().unwrap();
    let rules = AssistantRuleService::new(tmp.path());
    assert_eq!(rules.config().rules.len(), 8);
    assert!(rules.is_template_excluded("VO/HSR", None));
    assert!(rules.is_template_excluded("Navbox Characters", None));
    assert!(is_dialogue_line(":'''Kafka:''' Listen to me."));
    assert!(!is_dialogue_line("{{Dialogue Start}}"));

    let mut tracker = TemplateTracker::default();
    tracker.track_line("{{Character Story");
    assert_eq!(tracker.current_template(), Some("Character Story"));
    let (ext, rule) = rules
        .match_line("|text = A long story line.", tracker.current_template())
        .expect("should match rule_story");
    assert_eq!(rule.id, "rule_story");
    assert_eq!(ext, "A long story line.");

    assert_eq!(
        build_regex_from_pattern("== {tiêu đề} =="),
        r"^={2,}\s*(.*?)\s*={2,}$"
    );

    let leftovers = extract_leftover_lines(
        "{| class=\"wikitable\"\n| align=\"center\" | Cell Text\n|}\n[[File:Test.png|thumb|My Caption]]",
        &rules,
        true,
        false,
    );
    assert_eq!(leftovers.len(), 2);
    assert_eq!(leftovers[0].extracted_text, "Cell Text");
    assert_eq!(leftovers[1].extracted_text, "My Caption");

    // LogicService tests
    let db = DatabaseService::with_db_path(tmp.path(), tmp.path().join("db").join("bot_data.db"));
    let mut glossary = GlossaryService::new(tmp.path());
    glossary.add_term("hsr", "Dialogue", "Lời Thoại");
    glossary.add_term("hsr", "Credit", "Điểm Tín Dụng");
    let logic = LogicService::new(tmp.path(), &db, &glossary);

    assert_eq!(logic.process_header_line("== Dialogue ==", "hsr", "en_to_vi"), "== Lời Thoại ==");
    assert!(contains_item_quantity("Credit * 5,000"));
    assert_eq!(
        logic.translate_item_quantity_list("Credit * 5,000", "hsr", "en_to_vi"),
        "Điểm Tín Dụng * 5,000"
    );
    assert_eq!(
        logic.translate_prefix_speaker("Wave 2", "hsr", "en_to_vi"),
        "Lượt 2"
    );
    assert_eq!(
        logic.translate_prefix_speaker("Wave 4", "hsr", "en_to_vi"),
        "Đợt 4"
    );
    assert_eq!(
        localize_stat_annotation("(20% CRIT Rate, 2 Turns)"),
        "(20% Tỷ Lệ Bạo Kích, 2 Hiệp)"
    );
    assert_eq!(
        adapt_dialogue_markup("{{Color|h|Hello}} &mdash;", "{{Color|highlight|Xin chào}}..."),
        "{{Color|h|Xin chào}} &mdash;"
    );

    // Queue parser & VI title extractor
    let q = parse_queue_input_titles(
        "https://honkai-star-rail.fandom.com/wiki/Kafka_(Boss)?oldid=1\n[[Silver Wolf|SW]]\nAcheron • Firefly • Kafka (Boss)\n[Aventurine](https://honkai-star-rail.fandom.com/wiki/Aventurine)",
    );
    assert_eq!(q, vec!["Kafka (Boss)", "Silver Wolf", "Acheron", "Firefly", "Aventurine"]);

    let html_titles = parse_html_clipboard_titles(
        r#"<!--StartFragment--><a href="/wiki/File:A.png">img</a><a href="/wiki/Sunday">Sunday</a><!--EndFragment-->"#,
    );
    assert_eq!(html_titles, vec!["Sunday"]);

    let wt = "{{Other Languages\n|en = Trailblaze\n|vi = Khai Phá<!-- comment -->\n|zh_cn = 开拓\n}}";
    assert_eq!(
        extract_vietnamese_title_from_wikitext(wt).as_deref(),
        Some("Khai Phá")
    );
    let iws = extract_interwiki_from_other_languages(wt);
    assert!(iws.iter().any(|(c, v)| c == "zhs" && v == "开拓"));

    let (rep, n) = replace_whole_word_ci("Hello World world!", "world", "Thế Giới");
    assert_eq!(n, 2);
    assert_eq!(rep, "Hello Thế Giới Thế Giới!");
}

#[test]
fn wikitext_tokenizer_utf8_and_syntax_modes() {
    let line = "[[Thể loại:Nhân Vật|Đội Tàu]] và {{Color|h|'''Đậm'''}} <!-- chú thích -->";
    let tokens = tokenize_line(line, SyntaxMode::WikiText);
    // Every byte of the UTF-8 line must be covered contiguously without panicking
    let mut pos = 0usize;
    for tok in &tokens {
        assert_eq!(tok.start, pos);
        assert!(tok.end > tok.start);
        let _ = &line[tok.start..tok.end]; // panics if not valid UTF-8 boundary
        pos = tok.end;
    }
    assert_eq!(pos, line.len());
    assert!(tokens.iter().any(|t| t.kind == TokenKind::Namespace));
    assert!(tokens.iter().any(|t| t.kind == TokenKind::TemplateName));
    assert!(tokens.iter().any(|t| t.kind == TokenKind::Comment && t.italic));

    let hdr = tokenize_line("== Lời Thoại ==", SyntaxMode::WikiText);
    assert_eq!(hdr[0].kind, TokenKind::HeadingMark);
    assert_eq!(hdr[1].kind, TokenKind::HeadingTitle);

    let wl = tokenize_line("Xem [[Kafka|Thợ Săn]]", SyntaxMode::WikiLink);
    assert!(wl.iter().any(|t| t.kind == TokenKind::Bracket));
    assert!(wl.iter().any(|t| t.kind == TokenKind::Display));
}

#[test]
fn discord_rpc_framing_and_updater_zip_swap() {
    let pkt = encode_ipc_packet(0, r#"{"v":1}"#);
    assert_eq!(&pkt[0..4], &0i32.to_le_bytes());
    assert_eq!(&pkt[4..8], &7i32.to_le_bytes());
    assert_eq!(&pkt[8..], br#"{"v":1}"#);
    let _ = get_system_idle_seconds();

    // Build an in-memory zip with an exe + a zip-slip attempt
    let mut buf = Vec::new();
    {
        let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("ether-app.exe", opts).unwrap();
        zw.write_all(b"NEW_BINARY").unwrap();
        zw.start_file("../evil.txt", opts).unwrap();
        zw.write_all(b"NOPE").unwrap();
        zw.finish().unwrap();
    }

    let tmp = TempDir::new().unwrap();
    let old_exe = tmp.path().join("ether-app.exe");
    fs::write(&old_exe, b"OLD_BINARY").unwrap();

    let extracted = extract_zip_bytes_with_exe_swap(&buf, tmp.path(), Some(&old_exe)).unwrap();
    assert_eq!(extracted.len(), 1);
    assert_eq!(fs::read(&old_exe).unwrap(), b"NEW_BINARY");
    assert_eq!(fs::read(tmp.path().join("ether-app.exe.old")).unwrap(), b"OLD_BINARY");

    cleanup_previous_update_backup(&old_exe);
    assert!(!tmp.path().join("ether-app.exe.old").exists());
}

#[test]
fn assistant_engine_scan_apply_pills_and_bulk_prompt() {
    let tmp = TempDir::new().unwrap();
    let db = DatabaseService::with_db_path(tmp.path(), tmp.path().join("db").join("bot_data.db"));
    let mut glossary = GlossaryService::new(tmp.path());
    glossary.add_term("hsr", "Kafka", "Kafka");
    glossary.add_term("hsr", "Astral Express", "Đội Tàu Astral");
    glossary.add_term("hsr", "Dialogue", "Lời Thoại");
    let rules = AssistantRuleService::new(tmp.path());

    let sample = "\
{{Infobox Character
|name = Astral Express
|image = test.png
}}
== Dialogue ==
The [[Astral Express]] travels across the stars.<ref>Official lore note</ref>
{{Other Languages
|en = Astral Express
|ja = 星穹列車
}}";

    let mut scan = scan_wikitext(sample, "hsr", &db, &glossary, &rules, None);
    assert_eq!(scan.wikilinks.len(), 1);
    assert_eq!(scan.wikilinks[0].draft_vi, "Đội Tàu Astral");
    assert_eq!(scan.infobox.len(), 1);
    assert_eq!(scan.infobox[0].draft_vi, "Đội Tàu Astral");
    assert_eq!(scan.auto_rules.len(), 1);
    assert_eq!(scan.auto_rules[0].draft_vi, "== Lời Thoại ==");
    assert_eq!(scan.interwiki.len(), 2);
    assert_eq!(scan.refs.len(), 1);
    assert_eq!(scan.prose.len(), 1);
    assert_eq!(scan.prose[0].pills.len(), 1);

    // Apply pipeline
    let s1 = apply_wikilinks(sample, &scan.wikilinks);
    assert!(s1.contains("[[Đội Tàu Astral]]"));
    let s2 = apply_infobox(&s1, &scan.infobox);
    assert!(s2.contains("|name = Đội Tàu Astral"));
    let s3 = apply_auto_rules(&s2, &scan.auto_rules);
    assert!(s3.contains("== Lời Thoại =="));
    scan.refs[0].draft_vi = "Ghi chú cốt truyện chính thức".into();
    let s4 = apply_refs(&s3, &scan.refs);
    assert!(s4.contains("<ref>Ghi chú cốt truyện chính thức</ref>"));
    let s5 = apply_interwiki(&s4, &scan.interwiki);
    assert!(s5.contains("[[ja:星穹列車]]"));

    // Pill drag-drop / wheel word replacement (1..15)
    assert_eq!(
        apply_pill_to_text("Đoàn tàu đi qua các vì sao", "Astral Express", "Đội Tàu Astral", 2),
        "Đoàn tàu đi qua các [[Đội Tàu Astral]]"
    );
    assert_eq!(
        apply_pill_to_text("Chào Astral Express nhé", "Astral Express", "Đội Tàu Astral", 1),
        "Chào [[Đội Tàu Astral]] nhé"
    );

    // Bulk Prose Prompt roundtrip
    let prompt = build_bulk_prose_prompt(None, &scan.prose, &[("Astral Express".into(), "Đội Tàu Astral".into())]);
    assert!(prompt.contains("[1] The [[Astral Express]]"));
    let parsed = parse_bulk_prose_output("[1] [[Đội Tàu Astral]] du hành giữa các vì sao.");
    assert_eq!(parsed.get(&1).map(String::as_str), Some("[[Đội Tàu Astral]] du hành giữa các vì sao."));
    scan.prose[0].draft_vi = parsed[&1].clone();
    let s6 = apply_prose(sample, &scan.prose);
    assert!(s6.contains("[[Đội Tàu Astral]] du hành giữa các vì sao."));
}

#[test]
fn wikitext_tokenizer_never_panics_on_multibyte_utf8_byte_9() {
    let stress_lines = [
        "Đội Tàu Astral là con tàu của [[Nhà Khai Phá]].",
        "Tiếng Việt có dấu ở vị trí byte thứ 9 như chữ à, ế, ộ.",
        "|ja = カフカ（星核ハンター）",
        "|zh-hans = 卡芙卡・星核猎手",
        "|ko = 카프카 (스텔라론 헌터)",
        "🌟🔥✨⭐💫🎉🚀",
        "   #redirect [[Trang Chính]]",
        "== Tiếng Việt ==",
        "'''Đậm''' ''Nghiêng'' '''''Đậm nghiêng''''' {{Unclosed|a=Đội Tàu",
    ];
    for line in stress_lines {
        for mode in [SyntaxMode::WikiText, SyntaxMode::WikiLink] {
            let toks = tokenize_line(line, mode);
            let mut prev_end = 0usize;
            for tok in toks {
                assert!(tok.start <= tok.end && tok.end <= line.len());
                assert!(line.is_char_boundary(tok.start));
                assert!(line.is_char_boundary(tok.end));
                assert!(tok.start >= prev_end);
                prev_end = tok.end;
            }
        }
    }
}

#[test]
fn strings_toml_catalog_validation_and_fmt() {
    use ether_core::strings;

    assert!(
        strings::ALL_ENTRIES.len() >= 250,
        "Expected full strings.toml catalog, got {}",
        strings::ALL_ENTRIES.len()
    );
    for (sec, key, val) in strings::ALL_ENTRIES {
        if *sec == "settings" && *key == "footer_dpapi_note" {
            continue;
        }
        assert!(!val.is_empty(), "Empty string value at [{sec}].{key}");
    }

    assert_eq!(
        strings::fmt("Đã nhập xong {count} mục cho {game}.", &[("game", "HSR"), ("count", "42")]),
        "Đã nhập xong 42 mục cho HSR."
    );
    // Unmatched braces (such as Wikitext templates) pass through untouched.
    assert_eq!(
        strings::fmt("Chưa thấy {{Other Languages}} ở {tab}", &[("tab", "Kafka")]),
        "Chưa thấy {{Other Languages}} ở Kafka"
    );
}

#[test]
fn onboarding_first_run_and_legacy_upgrade_detection() {
    let tmp = TempDir::new().unwrap();

    // Fresh install: no app_settings.json -> onboarding runs only when no games installed
    let fresh = AppSettingsConfig::load_from_dir(tmp.path());
    assert!(!fresh.onboarding_completed);
    assert!(fresh.should_run_onboarding(false));
    assert!(!fresh.should_run_onboarding(true));

    // Legacy app_settings.json without OnboardingCompleted -> treated as already onboarded
    fs::write(
        tmp.path().join("app_settings.json"),
        r#"{"FontSize": "14 (Mặc định)"}"#,
    )
    .unwrap();
    let legacy = AppSettingsConfig::load_from_dir(tmp.path());
    assert!(legacy.onboarding_completed);
    assert!(!legacy.should_run_onboarding(false));

    // Explicit OnboardingCompleted: false respects flag unless BotUser or games exist
    fs::write(
        tmp.path().join("app_settings.json"),
        r#"{"OnboardingCompleted": false, "BotUser": ""}"#,
    )
    .unwrap();
    let explicit = AppSettingsConfig::load_from_dir(tmp.path());
    assert!(!explicit.onboarding_completed);
    assert!(explicit.should_run_onboarding(false));

    let mut completed = explicit;
    completed.onboarding_completed = true;
    completed.save_to_dir(tmp.path()).unwrap();
    let reloaded = AppSettingsConfig::load_from_dir(tmp.path());
    assert!(reloaded.onboarding_completed);
    assert!(!reloaded.should_run_onboarding(false));
}

#[test]
fn embedded_guides_catalog_loads_and_resolves() {
    use ether_core::guides::{ALL_GUIDES, find_guide, find_image};

    assert!(ALL_GUIDES.len() >= 2);
    for g in ALL_GUIDES {
        assert!(!g.id.is_empty());
        assert!(!g.title.is_empty());
        assert!(!g.category.is_empty());
        assert!(!g.markdown.trim().is_empty());
    }
    let bot = find_guide("botpassword").expect("botpassword guide embedded");
    assert!(bot.markdown.contains("BotPasswords"));
    assert!(find_guide("troubleshooting").is_some());
    assert!(find_image("images/does-not-exist.png").is_none());
}

#[test]
fn delete_game_data_with_progress_chunks_and_vacuums() {
    let tmp = TempDir::new().unwrap();
    let db = DatabaseService::new(tmp.path());
    db.create_tables().unwrap();

    // Seed two games via JSON + populate
    let gd = tmp.path().join("gamedata");
    fs::create_dir_all(&gd).unwrap();
    fs::write(
        gd.join("hsr.json"),
        r#"{"1":{"name_en":"Kafka","name_vi":"Kafka","description_en":"","description_vi":""},"2":{"name_en":"Blade","name_vi":"Blade","description_en":"","description_vi":""}}"#,
    )
    .unwrap();
    fs::write(
        gd.join("genshin.json"),
        r#"{"10":{"name_en":"Furina","name_vi":"Furina","description_en":"","description_vi":""}}"#,
    )
    .unwrap();
    db.populate_games_table().unwrap();
    db.populate_game_data_from_json(None, |_, _| {}).unwrap();
    assert!(db.has_game_data("hsr"));
    assert!(db.has_game_data("genshin"));

    let mut progress_steps = Vec::new();
    db.delete_game_data_with_progress("hsr", true, |_msg, pct| {
        progress_steps.push(pct);
    })
    .unwrap();

    assert!(!progress_steps.is_empty());
    assert_eq!(*progress_steps.last().unwrap(), 100);
    assert!(progress_steps.windows(2).all(|w| w[0] <= w[1]));
    assert!(!db.has_game_data("hsr"));
    assert!(db.has_game_data("genshin"));
}

#[test]
fn parse_content_range_total_extracts_byte_length() {
    use ether_core::download::parse_content_range_total;
    assert_eq!(parse_content_range_total("bytes 0-0/45678901"), Some(45_678_901));
    assert_eq!(parse_content_range_total("bytes 0-0/*"), None);
    assert_eq!(parse_content_range_total("invalid"), None);
}

#[test]
fn embedded_credits_catalog_loads_cleanly() {
    use ether_core::credits;

    assert!(!credits::GROUPS.is_empty());
    assert!(!credits::DISCLAIMER.is_empty());
    assert!(credits::REPO_URL.starts_with("https://"));
    for grp in credits::GROUPS {
        assert!(!grp.title.is_empty());
        assert!(!grp.items.is_empty());
        for item in grp.items {
            assert!(!item.name.is_empty());
        }
    }
}

#[test]
fn glossary_seeds_default_on_fresh_dir_and_preserves_user_edits() {
    let tmp = TempDir::new().unwrap();
    let mut svc = GlossaryService::new(tmp.path());

    // First launch in a clean directory seeds default glossary on disk
    assert!(tmp.path().join("data").join("priority_glossary.json").is_file());
    assert_eq!(svc.lookup_ci("Dialogue"), Some("Lời Thoại"));

    // User adds a custom term and saves; subsequent launches must keep it
    svc.add_term("global", "CustomTermXYZ", "Thuật Ngữ Tùy Chỉnh");
    svc.save().unwrap();

    let reloaded = GlossaryService::new(tmp.path());
    assert_eq!(reloaded.lookup_ci("CustomTermXYZ"), Some("Thuật Ngữ Tùy Chỉnh"));
    assert_eq!(reloaded.lookup_ci("Dialogue"), Some("Lời Thoại"));
}

#[test]
fn filenames_are_never_auto_translated_or_replaced() {
    use ether_core::paths::{is_filename_token, restore_original_filenames};

    // Valid extensions (1–10 ASCII alphanumeric chars starting with a letter) & compound extensions
    assert!(is_filename_token("Primogem.png"));
    assert!(is_filename_token("Item Primogem.webp"));
    assert!(is_filename_token("VO_Kafka_01.ogg"));
    assert!(is_filename_token("archive.tar.gz"));
    assert!(is_filename_token("main.c"));
    assert!(is_filename_token("README.markdown"));

    // Negative cases: versions, plain words, sentence periods, abbreviations
    assert!(!is_filename_token("Primogem"));
    assert!(!is_filename_token("Primogem. Next sentence"));
    assert!(!is_filename_token("Version 4.6"));
    assert!(!is_filename_token("v1.0.0"));
    assert!(!is_filename_token("e.g."));
    assert!(!is_filename_token("U.S."));

    // Whole-word replacement translates prose occurrences but leaves filenames intact,
    // including filenames with spaces inside File:/Image:/Media: targets.
    let (res, count) = replace_whole_word_ci(
        "Primogem dùng để cầu nguyện, xem Primogem.png hoặc [[File:Item Primogem.png|thumb|Primogem icon]].",
        "Primogem",
        "Nguyên Thạch",
    );
    assert_eq!(count, 2);
    assert_eq!(
        res,
        "Nguyên Thạch dùng để cầu nguyện, xem Primogem.png hoặc [[File:Item Primogem.png|thumb|Nguyên Thạch icon]]."
    );

    // Positional restoration per lowercased extension protects against LLM/manual renames.
    let source = "See [[File:Item Primogem.png|thumb|Primogem icon]], [[File:Banner_A.png]], and VO_Kafka_01.ogg.";
    let draft = "Xem [[File:Vật Phẩm Nguyên Thạch.png|thumb|Biểu tượng Nguyên Thạch]], [[File:Biểu_ngữ_A.png]], và Âm_Kafka_01.ogg.";
    let restored = restore_original_filenames(source, draft);
    assert_eq!(
        restored,
        "Xem [[File:Item Primogem.png|thumb|Biểu tượng Nguyên Thạch]], [[File:Banner_A.png]], và VO_Kafka_01.ogg."
    );

    // Sentence periods & abbreviations are not misclassified as filenames.
    let src_sent = "Use Primogem. Next sentence, e.g. v1.0.0.";
    let dst_sent = "Dùng Nguyên Thạch. Câu tiếp theo, e.g. v1.0.0.";
    assert_eq!(restore_original_filenames(src_sent, dst_sent), dst_sent);
}

#[test]
fn qa_linter_detects_syntax_filenames_parity_categories_and_english() {
    use ether_core::lint::{LintSeverity, lint_wikitext};

    // Clean wikitext with matching source produces 0 issues.
    let clean_src = "{{Other Languages\n|en = Trailblaze\n|vi = Khai Phá\n}}\n[[File:Item Primogem.png|thumb|Primogem icon]]\n<ref>Nguồn</ref>\n[[Thể loại:Nhân Vật]]\n[[en:Trailblaze]]";
    let clean_cur = "{{Other Languages\n|en = Trailblaze\n|vi = Khai Phá\n}}\n[[File:Item Primogem.png|thumb|Biểu tượng Nguyên Thạch]]\n<ref>Nguồn tham khảo</ref>\n[[Thể loại:Nhân Vật]]\n[[en:Trailblaze]]";
    assert!(lint_wikitext(clean_src, clean_cur).is_clean());

    // Empty source skips parity & filename-diff checks but still catches syntax/duplicates/EN.
    let no_src = "{{Unclosed\n'''Bold\n[[Thể loại:A]]\n[[Thể loại:A]]\n[[zz:Unknown]]\nThis is definitely leftover English prose.";
    let rep_no_src = lint_wikitext("", no_src);
    assert!(rep_no_src.issues.iter().any(|i| i.code == "brace_unclosed" && i.severity == LintSeverity::Error));
    assert!(rep_no_src.issues.iter().any(|i| i.code == "quote_bold_unclosed" && i.line == Some(2)));
    assert!(rep_no_src.issues.iter().any(|i| i.code == "category_duplicate" && i.line == Some(4)));
    assert!(rep_no_src.issues.iter().any(|i| i.code == "interwiki_invalid" && i.line == Some(5)));
    assert!(rep_no_src.issues.iter().any(|i| i.code == "leftover_en" && i.line == Some(6)));
    assert!(!rep_no_src.has_filename_mismatch());

    // With source: catches renamed filenames, missing {{Other Languages}} key, ref count mismatch, and stray comments.
    let src = "{{Other Languages\n|en = Test\n|vi = Thử\n}}\n[[File:Item Primogem.png]]\n<ref>A</ref>";
    let cur = "{{Other Languages\n|en = Test\n}}\n[[File:Nguyên Thạch.png]]\n<!-- unclosed";
    let rep = lint_wikitext(src, cur);
    assert!(rep.has_filename_mismatch());
    assert!(rep.issues.iter().any(|i| i.code == "comment_unclosed" && i.severity == LintSeverity::Error));
    assert!(rep.issues.iter().any(|i| i.code == "ref_count_mismatch" && i.severity == LintSeverity::Warning));
    assert!(rep.issues.iter().any(|i| i.code == "param_key_missing" && i.message.contains("vi")));
}

#[test]
fn vi_langlink_parser_and_candidate_dedup() {
    use ether_core::fandom_api::{
        collect_vi_title_candidates, extract_vi_langlink_from_mediawiki_json,
    };

    let json = r#"{"query":{"pages":{"42":{"title":"Trailblaze","langlinks":[{"lang":"vi","*":"Khai Phá"}]}}}}"#;
    assert_eq!(
        extract_vi_langlink_from_mediawiki_json(json).as_deref(),
        Some("Khai Phá")
    );
    let missing_json = r#"{"query":{"pages":{"-1":{"title":"Nope","missing":""}}}}"#;
    assert_eq!(extract_vi_langlink_from_mediawiki_json(missing_json), None);

    let cands = collect_vi_title_candidates(
        Some("  Khai Phá "),
        Some("khai phá"),
        Some("Hành Trình Khai Phá"),
        Some("Khai Phá"),
    );
    assert_eq!(cands, vec!["Khai Phá", "Hành Trình Khai Phá"]);
}

#[test]
fn ai_config_dpapi_url_parser_and_filename_restore() {
    use ether_core::ai::{
        chat_completions_url, extract_chat_completion_text, extract_model_options,
        find_preset_by_id, is_text_generation_model, models_url,
    };
    use ether_core::paths::restore_original_filenames;
    use ether_core::settings::AppSettingsConfig;

    // URL normalization
    assert_eq!(
        chat_completions_url("https://api.openai.com/v1/"),
        "https://api.openai.com/v1/chat/completions"
    );
    assert_eq!(
        chat_completions_url("http://localhost:11434/v1/chat/completions"),
        "http://localhost:11434/v1/chat/completions"
    );
    assert_eq!(
        models_url("https://api.openai.com/v1/"),
        "https://api.openai.com/v1/models"
    );
    assert_eq!(
        models_url("https://api.openai.com/v1/chat/completions"),
        "https://api.openai.com/v1/models"
    );
    assert!(is_text_generation_model("gemini-3.8-flash"));
    assert!(is_text_generation_model("gpt-6-luna"));
    assert!(is_text_generation_model("deepseek-flash"));
    assert!(!is_text_generation_model("imagen-3.0-generate-002"));
    assert!(!is_text_generation_model("veo-2.0-generate"));
    assert!(!is_text_generation_model("whisper-1"));
    assert!(!is_text_generation_model("text-embedding-3-small"));
    assert!(!is_text_generation_model("gpt-healthcare"));
    assert!(!is_text_generation_model("gpt-codex-mini"));
    assert!(!is_text_generation_model("gpt-search-api"));
    assert!(!is_text_generation_model("gpt-4o-2025-04-14"));
    assert!(!is_text_generation_model("gpt-4o-0806"));
    assert!(!is_text_generation_model("gemini-live-translate"));
    assert!(!is_text_generation_model("gemini-2.5-pro-preview"));
    assert!(!is_text_generation_model("gemini-2.5-flash-thinking"));
    assert!(!is_text_generation_model("gemini-omni"));
    assert!(!is_text_generation_model("gemini-deep-research"));
    assert!(!is_text_generation_model("gemini-antigravity"));
    assert!(!is_text_generation_model("gemini-decision"));
    assert!(!is_text_generation_model("gemini-live-duplex"));
    assert!(!is_text_generation_model("gemini-live-extended"));
    let models_json = r#"{"data":[{"id":"models/gemini-2.5-flash"},{"id":"gpt-4o-mini"},{"id":"gpt-4o-mini"},{"id":"imagen-3.0-generate"},{"id":"veo-2"},{"id":"google/gemini-2.5-pro","name":"Gemini 2.5 Pro"}]}"#;
    let opts = extract_model_options(models_json).unwrap();
    assert_eq!(opts.len(), 3);
    assert_eq!(opts[0].display_name, "Gemini 2.5 Flash");
    assert_eq!(opts[1].display_name, "Gemini 2.5 Pro");
    assert_eq!(opts[2].display_name, "GPT 4o Mini");
    assert!(!find_preset_by_id("ollama").requires_key);
    assert!(find_preset_by_id("gemini").requires_key);

    // Response parser
    let body = r#"{"choices":[{"message":{"content":"  Xin chào  "}}]}"#;
    assert_eq!(extract_chat_completion_text(body).unwrap(), "Xin chào");
    let err_body = r#"{"error":{"message":"invalid key"}}"#;
    assert!(extract_chat_completion_text(err_body).unwrap_err().contains("invalid key"));

    // DPAPI roundtrip for AiApiKey
    let tmp = TempDir::new().unwrap();
    let mut cfg = AppSettingsConfig::default();
    cfg.ai_api_key = "sk-test-secret-123".into();
    cfg.save_to_dir(tmp.path()).unwrap();
    let raw = std::fs::read_to_string(AppSettingsConfig::settings_path(tmp.path())).unwrap();
    assert!(!raw.contains("sk-test-secret-123"));
    let loaded = AppSettingsConfig::load_from_dir(tmp.path());
    assert_eq!(loaded.ai_api_key, "sk-test-secret-123");

    // Filename restoration after AI output
    let src = "See [[File:Item Primogem.png|thumb|Primogem icon]] and VO_Kafka_01.ogg.";
    let ai_out = "Xem [[File:Nguyên Thạch.png|thumb|Biểu tượng Nguyên Thạch]] và Âm_Kafka_01.ogg.";
    assert_eq!(
        restore_original_filenames(src, ai_out),
        "Xem [[File:Item Primogem.png|thumb|Biểu tượng Nguyên Thạch]] và VO_Kafka_01.ogg."
    );
}

#[test]
fn assistant_ai_term_and_prose_helpers() {
    use ether_core::ai::{
        AssistantAiMode, build_assistant_ai_prompt, sanitize_assistant_ai_output,
    };

    let sources = vec!["Item Primogem.png".to_string(), "Star Rail Pass".to_string()];
    let (sys, usr) = build_assistant_ai_prompt(
        AssistantAiMode::Term,
        &sources,
        &[("Trailblaze".into(), "Khai Phá".into())],
        None,
    );
    assert!(sys.contains("KHÔNG thêm dấu chấm cuối câu"));
    assert!(usr.contains("[1] Item Primogem.png"));
    assert!(usr.contains("[2] Star Rail Pass"));
    assert!(usr.contains("Trailblaze => Khai Phá"));

    assert_eq!(
        sanitize_assistant_ai_output(AssistantAiMode::Term, "Star Rail Pass", "Vé Tinh Cầu."),
        "Vé Tinh Cầu"
    );
    assert_eq!(
        sanitize_assistant_ai_output(
            AssistantAiMode::Prose,
            "Look at [[File:Item Primogem.png]].",
            "Nhìn [[File:Nguyên Thạch.png]]."
        ),
        "Nhìn [[File:Item Primogem.png]]."
    );
}

#[test]
fn low_spec_mode_override_forces_reduced_motion() {
    use ether_core::settings::AppSettingsConfig;

    let mut cfg = AppSettingsConfig::default();
    cfg.low_spec_mode = Some(true);
    assert!(cfg.effective_low_spec_mode());
    assert!(cfg.prefers_reduced_motion());

    cfg.low_spec_mode = Some(false);
    assert!(!cfg.effective_low_spec_mode());
}
