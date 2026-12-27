# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- **Primary users:** A small core team / private editing group of Vietnamese HoYoverse Fandom Wiki editors maintaining Vietnamese wiki pages for Genshin Impact, Honkai: Star Rail, and Zenless Zone Zero.
- **Situation & job:** Translating and publishing English Fandom Wikitext articles into accurate Vietnamese wiki pages during long desktop editing sessions, often processing multiple related articles in batches around game updates.

## Product Purpose

Ether Editor is a native desktop Wikitext translation and publishing workbench for Vietnamese HoYoverse Fandom Wikis (v1.0.0, rewritten in Rust from a legacy C# version). It exists to replace fragmented browser editing and manual glossary lookup with a fast, unified desktop workflow. Success means faster, terminology-consistent Wikitext translations with minimal friction from fetching English source pages to publishing verified Vietnamese pages.

## Positioning

Unlike editing directly in Fandom's web editor or in a generic text editor, Ether Editor combines three capabilities in one native application:
- **Game-accurate offline terminology & structured Wikitext assistance:** Local SQLite TextMap search, a team-managed Priority Glossary, and a Wikitext Assistant that parses and maps `[[Wikilink]]`, Infoboxes, Templates, Auto-rules, Interwiki links, `<ref>` citations, and prose (including drag-and-drop vocabulary pills).
- **End-to-end batch translation pipeline:** Fetch EN Fandom articles individually or via a queue, run structured rules or export/paste numbered bulk LLM prose translations, inspect live rendered Fandom HTML preview, and publish directly to the VI wiki via MediaWiki BotPassword.
- **Native Rust desktop speed:** Low-overhead daily-driver responsiveness built in Rust (`iced`), upgrading from the legacy C# desktop app.

## Operating Context

- **Runtime environment:** Windows-first native desktop application (`Rust` + `iced 0.14` + `wry` WebView2 for embedded Fandom HTML preview, with browser fallback when WebView2 Runtime is unavailable). Note: `## Platform` uses `web` only as Impeccable's non-mobile schema value; the product itself is a native Windows desktop app, not a browser web app.
- **Usage pattern:** Long-running, keyboard-driven desktop editing sessions (multi-tab editor, `Ctrl+K` command palette, keyboard shortcuts, auto-save, optional Discord Rich Presence).
- **External services & artifacts:** English and Vietnamese Fandom MediaWiki APIs (article fetch, recent changes, HTML parse preview, BotPassword edit/publish), game TextMap datasets, local SQLite databases and saved `.txt`/Wikitext files, and GitHub Releases (`ZedDezMC/Ether-Editor-Rust`) `.zip` updates.

## Capabilities and Constraints

- **Confirmed core surfaces & workflows:**
  - **Home (`Trang chủ`):** Per-game TextMap version check/download/delete, Wiki growth stats chart, HoYoverse version/livestream/upload calendar, recent local files with rename/filter/delete, and local storage breakdown.
  - **Translate (`Dịch thuật`):** Multi-tab Wikitext editor with syntax highlighting and find/replace; EN wiki fetch & batch translation queue; live VI recent changes; **Translation Assistant (`Trợ lý dịch`)** (Auto, Interwiki, Prose/Refs tabs with per-block or bulk apply/revert); **Lookup drawer (`Tra cứu`)** (offline TextMap DB search + pinned flags, Priority Glossary manager, numbered `[1], [2]...` bulk prose prompt builder & parser); Fandom live HTML preview (editor / split / full preview); and VI page existence check + BotPassword publish flow.
  - **App utilities:** Settings modal (General + Fandom BotPassword), Command Palette (`Ctrl+K`), Shortcuts modal, Notifications panel, and GitHub zip updater.
- **Hard constraints:**
  - **Windows-first native desktop app** built with Rust / Iced + WebView2.
  - **Vietnamese-only UI** with `data/strings.toml` as the single source of truth for all `ether-app` and `ether-core` display strings (compile-time keys must be preserved).
- **Current scope & open decisions:**
  - Currently supports Genshin Impact, Honkai: Star Rail, and Zenless Zone Zero; whether to add other games later is undecided.
  - Currently preserves legacy C# `app_settings.json` (`PascalCase` JSON + Windows DPAPI `dpapi:` BotPassword encryption) and local directory layout (`saves/`, `user_data/`, `db/`, `gamedata/`); whether strict long-term C# backward compatibility remains mandatory is undecided.

## Brand Commitments

- **Name:** Ether Editor (`v1.0.0`).
- **Voice & copy:** Clear, direct Vietnamese editing terminology in `data/strings.toml`, paired with light, playful HoYoverse in-jokes in flavor/status copy (such as TextMap download steps referencing Astral Express, Hollows, Rex Lapis, Tika, and Glenn's shop).
- **Existing assets:** `assets/logo.png`, `assets/app.ico`, `assets/genshin.png`, `assets/hsr.png`, `assets/zzz.png`.

## Evidence on Hand

- `data/strings.toml` — complete Vietnamese UI copy, error messages, and default bulk translation prompt.
- `data/assistant_rules.json` & `data/priority_glossary.json` — real Wikitext translation rules and priority glossary entries.
- `assets/logo.png`, `assets/app.ico`, `assets/genshin.png`, `assets/hsr.png`, `assets/zzz.png` — existing app and game icons.
- `docs/animation-design.md` — existing motion engineering specification for the Rust/Iced rewrite.
- `legacy-csharp/` — previous C# implementation for functional reference.
- **Absences not to fabricate:** Live wiki statistics, recent changes, and release calendar data come from Fandom APIs at runtime; do not invent user metrics, benchmarks, or community testimonials.

## Product Principles

- **Terminology accuracy first:** Ground every translation in official offline TextMap data and the team's Priority Glossary before freeform prose editing.
- **One continuous pipeline:** Keep EN fetching, batch queuing, structured Wikitext assistance, lookup, Fandom preview, and BotPassword publishing inside a single desktop workspace without context switching.
- **Native desktop discipline:** Maintain fast interaction during long sessions and minimal idle resource usage.
- **Editor-in-the-loop automation:** Automated rules and bulk prompts draft and accelerate translation, while editors explicitly inspect, apply, revert, and confirm before publishing live wiki changes.

## Accessibility & Inclusion

- Supports automatic display-based and manual global UI scaling (`A−` / `A+`), plus configurable editor font size and line height.
- Supports motion preferences (`System` respecting Windows Reduced Motion, `Full`, and `Reduced`).
- Supports full keyboard navigation (`Ctrl+K` command palette, documented shortcuts) and Dark/Light themes.
- No formal external accessibility compliance target is established.
