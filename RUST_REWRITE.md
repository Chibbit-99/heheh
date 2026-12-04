# Rust rewrite checklist

The [original snapshot](https://github.com/Chibbit-99/scBrowser-in-rust/tree/7b7943774120b021254a9174587c686e25fb14b6) contains 615 tracked files.
This checklist tracks 512 files. **139 done**, **171 in progress**, and **202 pending**. **27.1% verified**.
The 88 VPN- or Terra Code-specific files and 15 reference-only files are listed at the end for inventory verification.

**Pending** = unclaimed. **In progress** = claimed. **Done** = the Rust equivalent has been verified against the original.
**Claimed by** records the owner named on the row. **Not recorded** flags an in-progress row whose owner is unknown; confirm ownership before reassigning. A recorded claim does not mean the owner is actively working on the row.
A shared-scope row covers the browser behavior in a file that also references an excluded feature.
Tests map to Rust tests or desktop smoke tests. Media, license text and configuration use the formats required by their consumers.

> **Waiting on the AI assistant.** These pages match the original apart from their AI features, and stay **In progress** until the assistant is ported and those features are wired: History (Ask AI, day recaps), Reading list (Summarise, Summarise unread, digest) and Downloads (name suggestion). Each row's Notes name what is missing.
>
> **Assistant dependency (arena.ai agent #4).** Nine of agent #4's rows wait on the assistant port, which Codex is working on now: History, ReadingPage, DownloadsPage, Omnibox, Toolbar, Tab, NewTabPage, SettingsPage and InternalApp. Their non-AI parts are ported; each stays **In progress** until the assistant lands and its features (Ask AI, summaries, name suggestions, the assistant button and panel, AI settings) are wired. ColorPicker is only opened from the new tab page's Customise panel, VerticalTabs' Organise tabs and Clean up tabs ask the assistant, and Settings' “Kept from the assistant” list needs its mini apps. Agent #4's other non-AI rows name their own dependencies (Dot, agents #5 and #6) in their Notes.

Agent #3 audit: all 20 previously **Done** rows below were rechecked against the original snapshot and returned to **In progress**. Portable policy/unit tests or partial desktop smoke coverage do not verify full browser parity; each row records the remaining implementation or verification gaps. A row returns to **Done** only after its own parity gaps are closed and verified.

## Desktop process

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `apps/desktop/src/main/actions.ts` | **Done** | arena.ai agent #1 | [`src/desktop/mod.rs`](src/desktop/mod.rs) | Shared scope · Typed `Command` enum and window dispatch cover navigation, tabs, split view, workspaces, find, zoom, fullscreen, bookmarking, print, reader, file actions, clear data and page translation; assistant/extension actions are tracked by their own modules. |
| `apps/desktop/src/main/ai/agent.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/ai/chatTools.ts` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/main/ai/googleTranslate.ts` | **Done** | Codex (browser services) | [`src/assistant/google_translate.rs`](src/assistant/google_translate.rs) · [`src/desktop/assistant_actions.rs`](src/desktop/assistant_actions.rs) · [`tests/browser_services.rs`](tests/browser_services.rs) | Verified form requests, endpoint selection and response handling through CEF; the desktop menu translates and restores a page in an isolated world. Language preference and status presentation remain tracked by their own files. |
| `apps/desktop/src/main/ai/pageText.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/ai/pageTools.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/ai/pageView.ts` | **Done** |  | [`src/page_tools/page_view.rs`](src/page_tools/page_view.rs) | Compared with the original snapshot; preserves article threshold, UTF-16 length semantics, fallback, and output ordering. |
| `apps/desktop/src/main/ai/pdfText.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/ai/pdfWorker.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/ai/reportCall.test.ts` | **Done** |  | [`tests/reports.rs`](tests/reports.rs) | Exercises incremental reports whole-call fallback empty calls and multiple reports. |
| `apps/desktop/src/main/ai/reportCall.ts` | **Done** |  | [`src/reports/report_call.rs`](src/reports/report_call.rs) | Ports provider report tool calls into streaming fenced report text. |
| `apps/desktop/src/main/ai/service.ts` | **In progress** | Codex (web search integration) |  | Shared scope |
| `apps/desktop/src/main/ai/siteTweak.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/ai/store.ts` | **In progress** | Codex (web search integration) |  |  |
| `apps/desktop/src/main/ai/voice.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/ai/webSearch.test.ts` | **Done** |  | [`tests/web_search.rs`](tests/web_search.rs) · [`src/assistant/web_search.rs`](src/assistant/web_search.rs) | Verified all six original redirect, result parsing, page extraction and entity cases; local fixtures also cover request and context behavior. |
| `apps/desktop/src/main/ai/webSearch.ts` | **In progress** | Codex (web search) | [`src/assistant/web_search.rs`](src/assistant/web_search.rs) · [`tests/web_search.rs`](tests/web_search.rs) | Result and page parsing, search fallback, recency, pinned sites and context construction have a CEF request-context transport verified through a local proxy. Assistant action wiring and exact UTF-16 truncation parity remain. |
| `apps/desktop/src/main/appLinks.ts` | **Done** | arena.ai agent #1 | [`src/privacy/app_links.rs`](src/privacy/app_links.rs) · [`tests/privacy_ports.rs`](tests/privacy_ports.rs) · [`tests/navigation.rs`](tests/navigation.rs) | Verified per-origin `app:{scheme}` permission lookup, background-tab suppression, active-tab prompt dismissal on navigation/close/switch, and missing-app message copy; OS handler discovery and prompt chrome remain native. |
| `apps/desktop/src/main/blocker.ts` | **Done** | arena.ai agent #1 | [`src/privacy/blocker.rs`](src/privacy/blocker.rs) · [`tests/privacy_ports.rs`](tests/privacy_ports.rs) | Verified rule/allowlist bounds, overnight weekday schedules, exponential grace wait (`-250 ms` tolerance, local-day reset), 15-minute passes and 5,000-host category cache; AI model classification and live navigation blocking remain pending. |
| `apps/desktop/src/main/briefs.test.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/briefs.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/browserCore.ts` | **Done** | arena.ai agent #1 | [`src/desktop/mod.rs`](src/desktop/mod.rs) | Shared scope · Coordinates profile locking, CEF context and scheme registration, multi-window session restore, periodic clocks/tab routines, download state and clean shutdown; unported AI/sync services are tracked separately. |
| `apps/desktop/src/main/certificates.ts` | **Done** | arena.ai agent #1 | [`src/privacy/certificates.rs`](src/privacy/certificates.rs) | Verified 500-host LRU certificate cache, revisit recency refresh and `camelCase` timestamp serialization with unit tests; CEF certificate-verify observation and padlock UI remain pending. |
| `apps/desktop/src/main/chatExport.ts` | **Done** | arena.ai agent #1 | [`src/reports/chat_export.rs`](src/reports/chat_export.rs) · [`tests/reports.rs`](tests/reports.rs) | Verified 60-UTF-16 title truncation, forbidden-character filename sanitization, Markdown export and `(n)` collision-safe note saving with unit tests; native save-dialog wiring awaits the assistant UI. |
| `apps/desktop/src/main/citations.ts` | **Done** | arena.ai agent #1 | [`src/reports/citation_navigation.rs`](src/reports/citation_navigation.rs) · [`src/citations.rs`](src/citations.rs) · [`tests/citations.rs`](tests/citations.rs) | Verified same-page origin/path/`v`-param matching (including opaque `"null"` origins) and citation link/target helpers with unit tests; CEF isolated-world range reveal and video seek remain pending. |
| `apps/desktop/src/main/clearData.ts` | **Done** | arena.ai agent #1 | [`src/desktop/clear_data.rs`](src/desktop/clear_data.rs) · [`src/clear_data.rs`](src/clear_data.rs) · [`tests/clear_data.rs`](tests/clear_data.rs) | Shared scope · Verified elapsed time cutoffs and Settings `#privacy/clear-data` round-trip clearing history, finished downloads, CEF cookies and HTTP cache; remaining Chromium site-storage quota types are tracked separately. |
| `apps/desktop/src/main/closedGroups.ts` | **Done** | arena.ai agent #1 | [`src/tab_tools/closed_groups.rs`](src/tab_tools/closed_groups.rs) · [`src/internal_pages/archive.rs`](src/internal_pages/archive.rs) · [`tests/archive.rs`](tests/archive.rs) | Verified empty-group rejection, same-name replacement, newest-first 10-group retention, `take`/`clear`, profile persistence and Archive page listing; live tab-group creation is tracked separately. |
| `apps/desktop/src/main/cookieBanners.ts` | **Done** | arena.ai agent #1 | [`src/privacy/cookie_banners.rs`](src/privacy/cookie_banners.rs) · [`tests/privacy_ports.rs`](tests/privacy_ports.rs) | Verified multilingual reject-label matching with 60-UTF-16 cap, consent-origin detection and 2-per-3-minute 500-origin press budget; isolated-world DOM clicking remains pending. |
| `apps/desktop/src/main/crashGuards.test.ts` | **In progress** | Dot (rust-snooze) | [`tests/original_crash_guards_fixtures.rs`](tests/original_crash_guards_fixtures.rs) | Synthetic bounded recovery; no browser operations. |
| `apps/desktop/src/main/crashReload.ts` | **In progress** | Dot (rust-feature-integration) | [`src/crash_reload.rs`](src/crash_reload.rs) · [`tests/crash_reload.rs`](tests/crash_reload.rs) | Local crash backoff policy; no native recovery hooks. Bounded rolling-window policy tested; native timer and reload hookup pending. |
| `apps/desktop/src/main/downloads.ts` | **Done** | arena.ai agent #1 | [`src/desktop/downloads.rs`](src/desktop/downloads.rs) · [`src/desktop/client.rs`](src/desktop/client.rs) · [`src/internal_pages/downloads.rs`](src/internal_pages/downloads.rs) | Verified sanitized save-dialog names, stable transfer IDs, pause/resume/cancel, open, show-in-folder, open-when-done, clear-finished and extension-preserving rename; custom folder routing and AI naming remain tracked separately. |
| `apps/desktop/src/main/drm.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/env.d.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/extensionPanel.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/extensionPopover.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/extensions.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/filePreview.ts` | **In progress** | arena.ai agent #1 | [`src/page_tools/file_preview.rs`](src/page_tools/file_preview.rs) · [`tests/page_tools.rs`](tests/page_tools.rs) · [`tests/desktop_smoke.rs`](tests/desktop_smoke.rs) | Returned from Done after Ubuntu CEF verification: CLI/omnibox navigation refuses `sc-preview://` tabs and unit tests cover 200/2,000,000-UTF-16 bounds, safe filenames, 24-entry LRU eviction, subframe guard policy and escaped source HTML, but `FilePreviews` is unwired in `src/desktop/` (no CEF `sc-preview` scheme registration/handler, active `.html`/`.svg`/`.js` `scriptPage` + `allow-scripts allow-modals` CSP or 404 expired-preview page, `on_before_browse` frame guard, or `saveFile`/`files` IPC). |
| `apps/desktop/src/main/flags.ts` | **In progress** | Dot (rust-feature-integration) | [`src/browser_flags.rs`](src/browser_flags.rs) · [`tests/browser_flags.rs`](tests/browser_flags.rs) | Local known flag filtering and toggle decisions only; no live restart or Chromium changes. Known-ID filtering and startup decisions tested; native switches and settings wiring pending. |
| `apps/desktop/src/main/focusTimer.test.ts` | **Done** |  | [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Timed and startup end, manual stop, round and break progression, completion and cancellation transitions. |
| `apps/desktop/src/main/focusTimer.ts` | **Done** | arena.ai agent #1 | [`src/tab_tools/focus_timer.rs`](src/tab_tools/focus_timer.rs) · [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Verified 15/25/50-minute focus presets, 25/5 study round and break state transitions, startup reconciliation and `i32::MAX` timer clamping; live desktop event-loop scheduling remains pending. |
| `apps/desktop/src/main/forceDark.ts` | **Done** | arena.ai agent #1 | [`src/page_tools/force_dark.rs`](src/page_tools/force_dark.rs) · [`tests/page_tools.rs`](tests/page_tools.rs) | Verified `DARK_CSS`, 9-point luminance sampling, declared-scheme canvas/bright-text `already_dark` rules and `Apply`/`Remove`/`Keep` transitions with unit tests; live renderer sampling hooks remain pending. |
| `apps/desktop/src/main/googleSignIn.test.ts` | **Done** |  | [`tests/browser_services.rs`](tests/browser_services.rs) | Verified original sign-in host and case-insensitive Chrome Web Store brand cases; CEF integration is tracked separately. |
| `apps/desktop/src/main/googleSignIn.ts` | **Done** | Codex (browser services) | [`src/google_sign_in.rs`](src/google_sign_in.rs) · [`src/desktop/client.rs`](src/desktop/client.rs) · [`tests/browser_services.rs`](tests/browser_services.rs) | Verified host matching, privacy signal and scoped Web Store request and early page-script brands; native CEF reports the same real user agent to requests and scripts. |
| `apps/desktop/src/main/hiddenPage.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/highlights.ts` | **Done** | arena.ai agent #1 | [`src/library/highlights.rs`](src/library/highlights.rs) · [`src/highlights.rs`](src/highlights.rs) · [`tests/highlights.rs`](tests/highlights.rs) | Verified fragmentless page deduplication, UTF-16 text/title/note bounds, empty-selection error copy, Markdown/report formatting and unit tests; isolated-world DOM range painting remains pending. |
| `apps/desktop/src/main/httpAuth.ts` | **In progress** | Dot (rust-feature-integration) | [`src/http_auth.rs`](src/http_auth.rs) · [`tests/http_auth.rs`](tests/http_auth.rs) | Non-secret active-tab challenge queue only; no credentials, network, or CEF hooks. Bounded per-tab metadata queue tested; native credential response UI not in this port. |
| `apps/desktop/src/main/imageAsk.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/import/browsers.test.ts` | **Done** |  | [`tests/library.rs`](tests/library.rs) | Chromium roots and timestamps, live WAL history, and Firefox profile and folders passed against SQLite fixtures. |
| `apps/desktop/src/main/import/browsers.ts` | **Done** |  | [`src/library/browser_import.rs`](src/library/browser_import.rs) · [`src/desktop/bookmark_actions.rs`](src/desktop/bookmark_actions.rs) | Settings imports Chromium or Firefox bookmark hierarchies and visited addresses through read-only SQLite snapshots and shows per-source totals. |
| `apps/desktop/src/main/index.ts` | **Done** | arena.ai agent #1 | [`src/main.rs`](src/main.rs) · [`src/desktop/mod.rs`](src/desktop/mod.rs) · [`src/navigation.rs`](src/navigation.rs) · [`tests/navigation.rs`](tests/navigation.rs) | Shared scope · Linux CEF entry point, subprocess handoff and `urlsFromArgv` startup URL/local-document resolution (`.html`/`.htm`/`.xhtml`/`.svg`/`.pdf` to `file://`) verified; single-instance IPC and macOS/Windows hooks remain tracked separately. |
| `apps/desktop/src/main/internal/background.ts` | **Done** | arena.ai agent #1 | [`src/new_tab_background.rs`](src/new_tab_background.rs) | Verified profile-local background storage, 25 MB pre-read check, PNG/JPEG/WebP/GIF/AVIF validation with original error messages and idempotent removal in unit tests; New Tab picker wiring is tracked separately. |
| `apps/desktop/src/main/internal/error.ts` | **Done** | arena.ai agent #1 | [`src/desktop/pages.rs`](src/desktop/pages.rs) · [`src/desktop/client.rs`](src/desktop/client.rs) · [`src/navigation.rs`](src/navigation.rs) · [`tests/navigation.rs`](tests/navigation.rs) | Shared scope · Verified original `This page didn't load` shell, all 17 `WORDS` Chromium error explanations plus `ERR_CERT_*` fallback, `#code` display, web-only retry and `Continue without HTTPS` action under a stricter script-free CSP. |
| `apps/desktop/src/main/internal/missing.ts` | **In progress** | Dot (rust-paste) | [`src/missing_page.rs`](src/missing_page.rs) · [`tests/missing_page.rs`](tests/missing_page.rs) | Standalone missing and expired reader presentation only. Missing-address and expired-reader copy, escaping and static links verified; browser route wiring remains. |
| `apps/desktop/src/main/internal/pdf.ts` | **In progress** | Dot (rust-snooze) | [`src/pdf_response_policy.rs`](src/pdf_response_policy.rs) · [`tests/pdf_response_policy.rs`](tests/pdf_response_policy.rs) | Supplied metadata checks only; no fetch/viewer. |
| `apps/desktop/src/main/internal/protocol.ts` | **Done** | arena.ai agent #1 | [`src/desktop/pages.rs`](src/desktop/pages.rs) · [`src/desktop/mod.rs`](src/desktop/mod.rs) · [`src/missing_page.rs`](src/missing_page.rs) | Verified privileged `sc://` scheme registration, `frame-ancestors 'none'` isolation, Reader `READER_CSP` routing and 404 `missingPage` responses for expired articles and unknown internal hosts; `sc-preview` and mini-app schemes remain tracked by their modules. |
| `apps/desktop/src/main/internal/reader.ts` | **In progress** | arena.ai agent #1 | [`src/desktop/reader_actions.rs`](src/desktop/reader_actions.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) · [`src/page_tools/reader.rs`](src/page_tools/reader.rs) · [`tests/page_tools.rs`](tests/page_tools.rs) · [`tests/desktop_smoke.rs`](tests/desktop_smoke.rs) | Returned from Done after Ubuntu CEF verification: server- and client-rendered F9 extraction/return, 20-article cache, `READER_CSP` script/HTTP-image blocking and post-restart 404 `This article has gone` F9 recovery pass in live CEF, but `pages.rs` hardcodes `ReaderStyle::default()` without persisted `settings.readerStyle` or toolbar style controls, `reader_actions.rs` hardcodes `byline: None` and silently no-ops on unreadable pages instead of notifying the user, and `ARTICLE_CSS` omits `pageShell` Geist/tokens. |
| `apps/desktop/src/main/internal/shell.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/internalIpc.ts` | **In progress** | Dot (rust-feature-integration) | [`src/desktop/mod.rs`](src/desktop/mod.rs) | Shared scope · Native handlers for browser-owned history, bookmark and settings actions are wired to the Rust desktop command model; CEF round-trips for each action remain.|
| `apps/desktop/src/main/ipc.ts` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/main/ipcRouter.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/jsonViewer.ts` | **In progress** | Dot (rust-feature-integration) | [`src/page_tools/json_viewer.rs`](src/page_tools/json_viewer.rs) | Ports content-type detection, bounded Rust parsing, a foldable syntax-colored tree, and raw rendering (verified against the original). Automatic page replacement and original toolbar controls remain native.|
| `apps/desktop/src/main/linkCheck.ts` | **Done** |  | [`src/link_check.rs`](src/link_check.rs) · [`src/desktop/bookmark_actions.rs`](src/desktop/bookmark_actions.rs) · [`tests/browser_services.rs`](tests/browser_services.rs) | Compared with the original: bounded CEF session requests omit credentials, follow redirects, retry refused HEAD, time out and conservatively classify offline failures. Loopback and proxy desktop checks verified requests, timeout and two-press removal. |
| `apps/desktop/src/main/linkHints.ts` | **In progress** | Dot (rust-feature-integration) | [`src/page_tools/link_hints.rs`](src/page_tools/link_hints.rs) | Ports prefix-free labels and background-aware keyboard matching with shared test coverage. Viewport target collection and in-page overlay remain native.|
| `apps/desktop/src/main/linkPreview.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/macUpdate.test.ts` | **In progress** | Dot (rust-snooze) | [`tests/original_mac_update_manifest_fixtures.rs`](tests/original_mac_update_manifest_fixtures.rs) | Synthetic manifest mismatch cases. |
| `apps/desktop/src/main/macUpdate.ts` | **In progress** | Dot (rust-feature-integration) | [`src/mac_update_policy.rs`](src/mac_update_policy.rs) · [`tests/mac_update_policy.rs`](tests/mac_update_policy.rs) | Local update metadata and eligibility only; no launch or mutation. Architecture ZIP choice and bundle eligibility tested; native download, signing checks, install and launch remain out of scope for this port. |
| `apps/desktop/src/main/media.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/memorySaver.test.ts` | **Done** |  | [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Relative and absolute pressure plus disabled and unknown measurement handling. |
| `apps/desktop/src/main/memorySaver.ts` | **In progress** | Dot (rust-feature-integration) | [`src/tab_tools/memory_saver.rs`](src/tab_tools/memory_saver.rs) | Ports original memory thresholds, cadence and callback contract; unit-tested. Native OS signal and live tab sleep remain.|
| `apps/desktop/src/main/menus.ts` | **In progress** | Dot (rust-feature-integration) | [`src/desktop/mod.rs`](src/desktop/mod.rs) · [`src/desktop/tab_utility_actions.rs`](src/desktop/tab_utility_actions.rs) | Shared scope · Native commands expose page files, Reader, QR sharing, Reading List and Archived Tabs; unit-tested menu metadata. Full original menus and their styling remain.|
| `apps/desktop/src/main/miniApps.ts` | **In progress** | Dot (rust-snooze) | [`src/mini_app_metadata.rs`](src/mini_app_metadata.rs) · [`tests/mini_app_metadata.rs`](tests/mini_app_metadata.rs) | Local metadata naming, deduplication and caps only. |
| `apps/desktop/src/main/omnibox/searchSuggestions.ts` | **In progress** | Dot (rust-feature-integration) | [`src/search_suggestions.rs`](src/search_suggestions.rs) | Cookie-free fetching, response parsing, UTF-16 query bounds, timeout, and latest-query cancellation implemented and unit-tested. The Rust fetcher's omnibox call site remains native.|
| `apps/desktop/src/main/onboarding.ts` | **In progress** | Dot (rust-feature-integration) | [`src/onboarding.rs`](src/onboarding.rs) · [`tests/onboarding.rs`](tests/onboarding.rs) | Saved progress validation and pure state transitions tested. Persistence and UI wiring remain native.|
| `apps/desktop/src/main/overlay.ts` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/main/pageErrors.ts` | **In progress** | Dot (rust-feature-integration) | [`src/desktop/client.rs`](src/desktop/client.rs) | Shared scope · Top-level error pages and renderer crash recovery path wired to the Rust client model. Native crash-hook plumbing remains.|
| `apps/desktop/src/main/pageWatch.ts` | **In progress** | Dot (rust-feature-integration) | [`src/watch.rs`](src/watch.rs) · [`tests/page_tools.rs`](tests/page_tools.rs) | Ports persisted per-watch state, due calculation, successful and failed readings, history, threshold transitions, and notification text; covered by unit tests. Scheduled page loads and native notifications remain.|
| `apps/desktop/src/main/passwordFill.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/passwords.test.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/passwords.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/permissions.ts` | **In progress** | Dot (rust-feature-integration) | [`src/privacy/permissions.rs`](src/privacy/permissions.rs) | Ports permission mapping, decisions and active-tab quiet prompt state; covered by unit tests. Browser callbacks and chrome remain.|
| `apps/desktop/src/main/printing.ts` | **In progress** | Dot (rust-feature-integration) | [`src/page_tools/print.rs`](src/page_tools/print.rs) · [`src/desktop/print_dialog.rs`](src/desktop/print_dialog.rs) · [`src/desktop/file_actions.rs`](src/desktop/file_actions.rs) | CEF handles print-to-PDF orientation and page ranges, native Save as PDF, and system print fallback; CUPS discovery and submission support copies, color, and duplex when installed. The PDF save flow passed an Xvfb test. Physical printing remains unverified.|
| `apps/desktop/src/main/privacy/service.ts` | **In progress** | Dot (rust-feature-integration) | [`src/privacy/service.rs`](src/privacy/service.rs) | Ports HTTPS upgrades, falling back to HTTP where explicitly allowed, tracking exception policies, and image rules; covered by unit tests. Filter-list loading and cosmetic enforcement remain.|
| `apps/desktop/src/main/privacyAndPasswords.test.ts` | **In progress** | Dot (rust-feature-integration) | [`tests/privacy_ports.rs`](tests/privacy_ports.rs) | Ported both multilingual cookie banner wording cases from this mixed suite and verified against the original fixtures.|
| `apps/desktop/src/main/privacyStats.test.ts` | **Done** |  | [`tests/privacy_ports.rs`](tests/privacy_ports.rs) | Ported both seven-day summary and fourteen-day retention cases, including hydration after serialization. |
| `apps/desktop/src/main/privacyStats.ts` | **In progress** | Dot (rust-feature-integration) | [`src/privacy/stats.rs`](src/privacy/stats.rs) | Ports calendar week aggregation, tracker host limits, and retained snapshot data; covered by unit tests. Event capture and periodic flushing remain native.|
| `apps/desktop/src/main/private.ts` | **In progress** | Dot (rust-feature-integration) | [`src/profile.rs`](src/profile.rs) | Ports the diskless profile state and in-memory browser-state model used by private windows; CEF diskless context creation remains native.|
| `apps/desktop/src/main/profiles.ts` | **In progress** | Dot (rust-feature-integration) | [`src/named_profiles.rs`](src/named_profiles.rs) · [`tests/named_profiles.rs`](tests/named_profiles.rs) | Local named-profile argument and path policy only; no I/O or spawning. Name validation, argument selection, and ordering tested; profile filesystem and launch wiring pending. |
| `apps/desktop/src/main/projects.test.ts` | **Done** |  | [`tests/reports.rs`](tests/reports.rs) | Exercises create update ordering fallback names deletion bounded files replacement and persistence. |
| `apps/desktop/src/main/projects.ts` | **In progress** | Dot (rust-feature-integration) | [`src/reports/projects.rs`](src/reports/projects.rs) | Ports project CRUD and bounded file import with an atomic JSON store; covered by unit tests. Browser-profile and desktop action integration remain.|
| `apps/desktop/src/main/readAloud.ts` | **In progress** | Dot (rust-snooze) | [`src/read_aloud_segments.rs`](src/read_aloud_segments.rs) · [`tests/read_aloud_segments.rs`](tests/read_aloud_segments.rs) | Pure sentence segmentation; no DOM or audio. |
| `apps/desktop/src/main/readingList.ts` | **In progress** | Dot (rust-feature-integration) | [`src/reading_library.rs`](src/reading_library.rs) · [`src/profile.rs`](src/profile.rs) · [`src/desktop/reading_page.rs`](src/desktop/reading_page.rs) · [`src/desktop/mod.rs`](src/desktop/mod.rs) | Save, open, mark, remove, and visit tracking wired and covered by unit tests. CEF scroll capture and restore, local-file support, and summarization remain.|
| `apps/desktop/src/main/recap.ts` | **In progress** | Dot (rust-feature-integration) | [`src/reports/recap_flow.rs`](src/reports/recap_flow.rs) | Ports history limits and AI-off host filtering plus prompt handoff; covered by unit tests. Actual browser-data hookup remains native.|
| `apps/desktop/src/main/refinements.test.ts` | **In progress** | Dot (rust-feature-integration) | [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Ported site-triggered snooze, covering a mismatched host and www normalization, against the original fixtures. Other original refinements cover separate features.|
| `apps/desktop/src/main/release0100.test.ts` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/main/release080.test.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/release090.test.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/release091.test.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/release092.test.ts` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/main/release093.test.ts` | **In progress** | Dot (rust-snooze) | [`tests/original_release093_local_page_fixtures.rs`](tests/original_release093_local_page_fixtures.rs) | Safe file naming and Reader-style cases. |
| `apps/desktop/src/main/release103.test.ts` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/main/reportDocx.ts` | **Done** |  | [`src/reports/office/docx.rs`](src/reports/office/docx.rs) · [`src/reports/office/mod.rs`](src/reports/office/mod.rs) · [`src/reports/export.rs`](src/reports/export.rs) | Builds Word documents with original styles, tables, independent list numbering and sources. Verified ZIP contents, escaped XML and a Word-format reader. |
| `apps/desktop/src/main/reportExport.ts` | **In progress** | Dot (rust-feature-integration) | [`src/reports/export.rs`](src/reports/export.rs) | Ports save validation, source checks, notes selection and file writing; covered by unit tests. Desktop dialog PDF and structured document rendering remain native.|
| `apps/desktop/src/main/reportNotes.ts` | **Done** |  | [`src/reports/notes.rs`](src/reports/notes.rs) | Ports model-independent speaker notes prompts and parsing with slide count normalization. |
| `apps/desktop/src/main/reportPptx.test.ts` | **Done** |  | [`tests/report_office.rs`](tests/report_office.rs) | Ports all six original test cases and adds independent archive validation, Word export and report-save coverage. Eight tests passed. |
| `apps/desktop/src/main/reportPptx.ts` | **Done** |  | [`src/reports/office/pptx.rs`](src/reports/office/pptx.rs) · [`src/reports/office/mod.rs`](src/reports/office/mod.rs) · [`src/reports/export.rs`](src/reports/export.rs) | Builds themed PowerPoint decks with slide splitting, tables, figures and optional speaker notes. Verified ZIP contents, relationships and a PowerPoint-format reader. |
| `apps/desktop/src/main/reporter.test.ts` | **Done** | arena.ai agent #3 | [`tests/reports.rs`](tests/reports.rs) · [`tests/reporter_runtime.rs`](tests/reporter_runtime.rs) · [`tests/desktop_smoke.rs`](tests/desktop_smoke.rs) | Verified all four original Reporter cases with durable profile state, plus live consent changes, UTC-day deduplication, stopped checks, retention/clear, private isolation and local HTTP/error/redirect delivery. Native smoke verifies abrupt restart, clean exit and log clear. Remaining runtime event sources are tracked by reporter.ts. |
| `apps/desktop/src/main/reporter.ts` | **In progress** | arena.ai agent #3 | [`src/reports/diagnostics.rs`](src/reports/diagnostics.rs) · [`src/reports/runtime.rs`](src/reports/runtime.rs) · [`src/desktop/reporting.rs`](src/desktop/reporting.rs) | Native startup/clean-exit markers, persisted crash logs and usage-day state, an hourly check, default-off sharing controls, bounded consent-gated HTTP delivery and page-crash callbacks are wired. Private profiles do not log/send. Rust panic hooks now write a bounded, payload-free journal without entering poisoned profile/UI locks, recovered once through the consent-gated reporter on restart; subprocess recovery tests are added. GPU/utility hooks still need implementation; portable/runtime tests and native restart/clear smoke tests pass, but full native event parity remains incomplete. |
| `apps/desktop/src/main/savePage.ts` | **In progress** | arena.ai agent #3 | [`src/desktop/file_actions.rs`](src/desktop/file_actions.rs) · [`src/page_tools/save.rs`](src/page_tools/save.rs) | Ctrl+S opens a native chooser and saves current HTML; a web-archive menu/chooser option now captures real MHTML through CEF/Chromium, with bounded results, URL guards, timeout cleanup and atomic writes. Added a native chooser/subresource archive smoke test; traces now confirm successful capture and atomic write. The GTK chooser fixture was entering a duplicate extension; full filename selection and decoded MIME-part assertions passed 39afe57 native CI. The dedicated MHTML key is Ctrl+Alt+S, leaving the original screenshot key free. Added `.html` complete bundles from the rendered MHTML snapshot, with bounded MIME decoding, numeric local resource names, HTML/CSS/base/srcset/frame URL rewriting and staged atomic root replacement; `.htm` retains source-only behavior. Added portable malformed-input/path-isolation/rewriting tests and a native complete-save chooser/stylesheet fixture. The earlier MHTML late-session-save shutdown panic is fixed and passed 4f14148 native CI. The first build was blocked by a feature-unification lockfile mismatch; after reconciling the lockfile and updating to cssparser 0.38’s API, all five complete-save portable regressions passed aefb676 CI. Native aefb676 captured/wrote the complete HTML and its stylesheet, but its subsequent Open-file chooser step failed before reopen. At d4a618c, native capture/write, local CSS contents and rewritten-link assertions passed, but the file-reopen/computed-style title assertion failed (actual title stayed Archive snapshot fixture); offline rendering remains unverified; legacy encodings and less common resource-reference formats still need parity review. |
| `apps/desktop/src/main/savedPages.test.ts` | **In progress** | Dot (rust-snooze) | [`tests/original_saved_pages_fixtures.rs`](tests/original_saved_pages_fixtures.rs) | In-memory archive, reading and highlight cases. |
| `apps/desktop/src/main/selfLaunch.ts` | **In progress** | Dot (rust-feature-integration) | [`src/self_launch.rs`](src/self_launch.rs) · [`tests/self_launch.rs`](tests/self_launch.rs) | Local launch-path/environment selection only; no spawning or packaging changes. Pure launcher and environment selection tested; native launch hook pending. |
| `apps/desktop/src/main/session.ts` | **In progress** | arena.ai agent #3 | [`src/desktop/mod.rs`](src/desktop/mod.rs) | Persists multiple windows, selected/pinned tabs, zoom, split pairs and window size. Normal bounds, monitor-safe restoration, maximized state, split ratio and a one-second coalesced saver are now implemented, with passing portable geometry and native move/resize/restart tests. Navigation-stack restoration remains unported; full session parity is unverified. |
| `apps/desktop/src/main/sessionCookies.test.ts` | **Done** |  | [`src/session_cookies.rs`](src/session_cookies.rs) | Verified all original host-only, domain and missing-domain conversion cases. Native cookie observation is tracked separately. |
| `apps/desktop/src/main/sessionCookies.ts` | **In progress** | arena.ai agent #3 | [`src/session_cookies.rs`](src/session_cookies.rs) | Session-cookie eligibility and persistent-cookie conversion policy are implemented and unit-tested. CEF cookie-change observation and cookie-store replacement are not wired; native cookie behavior must be verified before completion. |
| `apps/desktop/src/main/settings.ts` | **In progress** | arena.ai agent #3 | [`src/profile.rs`](src/profile.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) | Persists core search, layout, bookmarks bar, startup and privacy settings. Per-key changed-at timestamps now follow actual profile settings mutations (including resets), retain valid imported timestamps and ignore unrelated writes. CEF context color-scheme updates and native theme-reset callbacks are wired; persistence tests passed CI; live OS-theme changes still need native verification. Added per-key tolerant persisted-input decoding so one malformed preference no longer breaks startup or hides valid neighboring values; corrupt-profile regressions passed b6c3837 portable/native-enabled CI. Added field-by-field nested privacy decoding so partial profiles keep the browser’s HTTPS-only default and malformed nested values do not discard valid siblings; mixed startup/sidebar arrays retain independently valid entries. Nested-settings reload regressions passed 1c1f44e portable and native-enabled CI. Merged main’s resizable tab/sidebar-site native models without dropping tolerant decoding, remapping or change tracking; bounded legacy width import plus malformed-width/changed-at/restart regressions passed aefb676 portable CI. Remaining original defaults/sanitization and settings migrations are incomplete. |
| `apps/desktop/src/main/shortcuts.ts` | **In progress** | arena.ai agent #3 | [`src/desktop/mod.rs`](src/desktop/mod.rs) · [`src/tab_tools/shortcuts.rs`](src/tab_tools/shortcuts.rs) | Native accelerators now derive from the shared validated keymap, honoring imported/persisted overrides and disabled bindings; fixed tab/workspace keys, modified function-key fallback and frozen recent-order cycles with Ctrl-release cleanup are wired. Added dispatcher/cycle/native-key tests and Settings tab-cycle control. Native custom-binding/recent-cycle tests passed 2f22e51 and 39afe57 desktop CI. Ctrl+Shift+S now captures a real viewport PNG through a cancelable native chooser; native save/cancel coverage passed c81dc53 CI (the original markup editor is not integrated). Added Settings keyboard record/disable/reset controls, atomic conflict/fixed-key validation and trusted-document-only native accelerator suppression. Four executable recorder JavaScript tests pass locally; portable edit validation and native suppression/save/restart tests passed 1d242b1 CI. Added native Bookmark all tabs dispatch with URL deduplication, unique dated folders and no relocation of existing bookmarks; portable persistence and native shortcut/restart coverage passed 1c1f44e CI. Added plain-text native Bookmark all tabs result notices for empty/all-existing/new-page cases, including the actual unique folder and duplicate count, with non-focus-stealing display and generation-guarded expiry. Message unit tests passed aefb676 desktop-enabled CI; its native fixture failed during rapid new-tab navigation before invoking the action. After explicit document-load synchronization, the full Bookmark all tabs result/persistence/restart scenario passed d4a618c native CI. This is not full shortcut parity. Localized date naming, other result notices and installed-app integration remain incomplete. |
| `apps/desktop/src/main/sidebarSites.ts` | **In progress** | arena.ai agent #3 | [`src/desktop/sidebar_sites.rs`](src/desktop/sidebar_sites.rs) · [`src/profile.rs`](src/profile.rs) | Per-window profile-sharing site views support opening, four-view caching, navigation, promotion and removal. Main-frame web-only and subframe sc/sc-preview restrictions are wired. Resize and fullscreen hiding now use independent reasons, with delayed resize settling that cannot reveal fullscreen content; policy and independent-reason tests passed b6c3837 CI; full native resize verification remains pending. Added shared always/scheduled-rule navigation screening and a native sidebar handoff that retires the blocked view and opens an escaped explanation in a regular tab without requesting the blocked destination. Native redirect/handoff/no-network coverage passed f3ec863 CI. Added an actual native resize/fullscreen visibility/cache-reuse regression after integrating main’s new rail/header/drag handles. aefb676 traces verified hidden state through fullscreen exit until resize settled; corrected its overly eager final visibility assertion; the full resize/fullscreen/cache-reuse scenario passed d4a618c. Focus/category classification remains incomplete. |
| `apps/desktop/src/main/siteData.ts` | **In progress** | Dot (rust-snooze) | [`src/site_data_origins.rs`](src/site_data_origins.rs) · [`tests/site_data_origins.rs`](tests/site_data_origins.rs) | Passive origin order and deduplication only. |
| `apps/desktop/src/main/siteIcons.ts` | **In progress** | Dot (rust-snooze) | [`src/site_icon_validation.rs`](src/site_icon_validation.rs) · [`tests/site_icon_validation.rs`](tests/site_icon_validation.rs) | Shared scope · Pure local favicon byte validation only. 128 KiB cap and raster signatures tested; requests, native decoding and cache wiring remain. |
| `apps/desktop/src/main/siteNotifications.ts` | **In progress** | arena.ai agent #3 | [`src/privacy/site_notifications.rs`](src/privacy/site_notifications.rs) | Ports the rate-limited inbox, UTF-16-bounded text, read states and unit tests. Added a notification-only renderer V8/CEF IPC bridge installed before page scripts, browser-side sender/origin/permission and payload validation, synchronous closed stand-ins for Do not disturb, page-side service-worker wrapper, live hold-policy updates, memory-only per-profile shared inbox with collision-safe window/tab targeting, tab-close detachment and native Notifications menu with read/clear/activation. Eight Node wrapper tests pass locally, including early about:blank installation with secure checks at call time; Rust bridge/policy and Settings tests passed 44c9f9f CI. The native hold assertion failed 4f14148; per-frame policy synchronization alone did not resolve it. Added early about:blank installation with secure-origin checks on every report plus skip/wrap/bridge diagnostics; native verification remains pending, not successful. The 0973e8b build stopped at a lockfile mismatch before native execution; aefb676 compiled but still failed the held assertion (adapter result empty). Added a one-time document-readiness retry for contexts created before Web APIs are available, plus retained renderer diagnostics. At d4a618c, the native scenario passed held/shown construction, reports, live policy update, read state and cross-window inbox assertions, then failed its first Settings transition; closed-tab detachment, clear and clean shutdown were not reached. Eager before-page-script and worker-global parity remain unverified. Shared-window source-token isolation, stale/evicted-target rejection, exact-origin grant/revoke validation and closed-window cleanup have portable coverage. Focus-session policy and worker-global execution parity remain incomplete. |
| `apps/desktop/src/main/siteTweaks.ts` | **In progress** | arena.ai agent #3 | [`src/desktop/site_appearance.rs`](src/desktop/site_appearance.rs) · [`src/site_tweaks/settings.rs`](src/site_tweaks/settings.rs) · [`src/desktop/client.rs`](src/desktop/client.rs) · [`src/profile.rs`](src/profile.rs) | Per-site CSS and hidden selectors persist and preserve cascade order; a desktop smoke test covers updating an already-open page. Added the original closed-shadow-root picker in a CEF isolated world, with parent/child selection, cancel, document-generation guards and persistent hide updates; native cancellation/isolation/restart passed 39afe57 desktop CI. Author-origin inspector stylesheets now support CSS @import, with serialized/coalesced replacement and native observer cleanup; native import and existing open-page updates passed 2d9cf70 desktop tests (that run failed unrelated clear-control fixtures); Fixed reinsertion after same-URL reload and stylesheet identity across same-document URL changes. The stronger c81dc53 fixture requested an external import forbidden by its own CSP; its corrected regression permits same-origin imports while independently asserting page-inline styles stay blocked. Import, same-URL reload, same-document URL change, replacement and complete removal passed 1d242b1 native CI. Added the shared isolated picker’s Watch purpose with distinct instruction, private-window and document-generation guards, profile-backed deduplication, Ctrl+Alt+J/menu entry and no hide-CSS side effect. Native cancel/select/deduplicate/restart persistence passed 4f14148 (the run failed the independent notification assertion). Watch scheduling/loading and full cross-consumer parity remain incomplete. |
| `apps/desktop/src/main/smokeTest.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/snooze.test.ts` | **Done** |  | [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Wake time/order, retained container in the store and retry with no window. |
| `apps/desktop/src/main/snooze.ts` | **In progress** | arena.ai agent #3 | [`src/tab_tools/snooze.rs`](src/tab_tools/snooze.rs) · [`src/desktop/tab_utility_actions.rs`](src/desktop/tab_utility_actions.rs) · [`src/profile.rs`](src/profile.rs) | Bounded profile-backed store, browser startup/repeating timers, visit-triggered host wake and portable retry tests exist. Native b6c3837 CI verified startup-overdue background wake, retained future entries through restart and one-time host-triggered wake; saved group/container restoration awaits the native models. |
| `apps/desktop/src/main/storage/bookmarks.ts` | **Done** |  | [`src/library/bookmarks.rs`](src/library/bookmarks.rs) · [`src/profile.rs`](src/profile.rs) · [`src/desktop/bookmark_actions.rs`](src/desktop/bookmark_actions.rs) | Nested groups and ordered entries persist in Rust and retain compatibility with earlier flat profile JSON. |
| `apps/desktop/src/main/storage/chats.ts` | **In progress** | Dot (rust-paste) | [`src/chat_search.rs`](src/chat_search.rs) · [`tests/chat_search.rs`](tests/chat_search.rs) | Shared scope · Browser title/search helpers now back a profile-persisted Chats repository (`src/library/chats.rs`), with preset-title, CRUD, newest-200 listing, message-only search, reload and private-profile isolation tests. Native assistant UI integration and complete original storage parity remain unverified. |
| `apps/desktop/src/main/storage/database.ts` | **In progress** | arena.ai agent #3 | [`src/profile.rs`](src/profile.rs) | Atomic JSON profile persistence and single-writer locking exist, including library permissions and key-value data. Added the six original transactional SQLite migrations and non-destructive browser.db startup import via an in-memory backup, including bookmark hierarchy/IDs/icons, visits, permissions, chats, downloads and valid JSON key-value rows. Import/reopen/rollback/corruption/old-schema cases passed portable CI. Supported legacy settings, first/extra sessions, bounds/maximized state, site CSS/hidden selectors and one-time vertical-layout migration now map into native models; unknown preferences and original navigation stacks remain retained in raw key-value state. Mapping tests passed portable CI; native 2f22e51 startup also imported the original database without rewriting it and used its saved tab, Home address, theme/layout and bookmark. Full legacy-profile compatibility remains under audit; unsupported consumers still retain raw values. |
| `apps/desktop/src/main/storage/downloads.ts` | **Done** | arena.ai agent #3 | [`src/desktop/downloads.rs`](src/desktop/downloads.rs) · [`src/profile.rs`](src/profile.rs) · [`src/library/downloads.rs`](src/library/downloads.rs) | CEF records persist with startup interruption recovery; the portable repository covers newest-first listing and finished/date-based clearing. CEF updates now mirror into the shared repository, preserving legacy string IDs and stable start times through progress, restart, rename, removal and date-based clearing. Progress/restart/date-boundary regression tests passed portable CI; legacy browser.db downloads now import into both stores. Native 39afe57 verified the real CEF save dialog, completed bytes, repository consistency, restart and clear-without-deleting-file behavior. Repository-only clears and native newest-500 display tests passed 2d9cf70 portable CI. Date-range clearing now matches the original newest-500 selection while Clear finished remains unbounded; the 502-record cross-store regression passed c81dc53 portable and native-enabled CI. Native clear-control focus regressions also passed b6c3837 CI; the final range-bound change passed c81dc53 portable and native-enabled tests; the associated native transfer/restart/clear smoke also passed. |
| `apps/desktop/src/main/storage/history.test.ts` | **Done** |  | [`tests/library.rs`](tests/library.rs) | The history tests cover navigation eligibility, repeated visits, title lookup, prefix ranking, and literal wildcard characters. |
| `apps/desktop/src/main/storage/history.ts` | **Done** |  | [`src/library/history.rs`](src/library/history.rs) · [`src/profile.rs`](src/profile.rs) | Visit recording and title updates use the Rust store, which also supports imports, ranking, date queries, and deletion. |
| `apps/desktop/src/main/storage/kv.ts` | **Done** |  | [`src/library/storage.rs`](src/library/storage.rs) · [`src/profile.rs`](src/profile.rs) | Typed profile JSON stores, reads, and deletes arbitrary settings values by key. |
| `apps/desktop/src/main/storage/library.test.ts` | **Done** | arena.ai agent #3 | [`tests/library.rs`](tests/library.rs) · [`tests/library_reference.rs`](tests/library_reference.rs) · [`tests/chat_storage.rs`](tests/chat_storage.rs) | Verified all 12 original library-suite cases: bookmark toggle/edit/group ordering, preset-chat title and chat CRUD/order, JSON key-value round-trip/corrupt-row tolerance, download interruption/finished clearing, permission save/revoke, history date-term search and management, and import preservation. Rust reference/profile-reload/SQLite suites passed portable CI on c0b634e; native persisted permission allow/deny also passed. Remaining production integration gaps stay on their respective storage rows. |
| `apps/desktop/src/main/storage/permissions.ts` | **Done** | arena.ai agent #3 | [`src/privacy/permissions.rs`](src/privacy/permissions.rs) | Verified exact-key lookup (including false versus missing), sorted listing, revoke, real profile reload and native CEF integration. Portable queue/mask tests fail closed on unknown/empty requests. Native 2f22e51 desktop run 47257517333 verified camera Allow, microphone Block, live cached-grant revoke, pending-tab close without persisting an answer, and a fresh request/Block in its replacement tab; persisted decisions also passed real restart smoke. |
| `apps/desktop/src/main/study.test.ts` | **In progress** | Dot (rust-snooze) | [`tests/original_study_session_fixtures.rs`](tests/original_study_session_fixtures.rs) | Clock-injected original session cases. |
| `apps/desktop/src/main/study.ts` | **In progress** | Dot (rust-snooze) | [`src/study_runtime.rs`](src/study_runtime.rs) · [`tests/study_runtime.rs`](tests/study_runtime.rs) | Pure clock-injected session transitions only; no live timer or profile writes. Pure timer transitions and heartbeat recovery tested; live scheduling and persistence pending. |
| `apps/desktop/src/main/sync.test.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/sync.ts` | **Pending** |  |  |  |
| `apps/desktop/src/main/tabArchive.ts` | **Done** |  | [`src/tab_tools/archive.rs`](src/tab_tools/archive.rs) · [`src/desktop/tab_utility_actions.rs`](src/desktop/tab_utility_actions.rs) · [`src/profile.rs`](src/profile.rs) | Bounded local archive replaces older entries of the same address, browser right-click archive and page restore/remove/clear wiring. |
| `apps/desktop/src/main/tabText.ts` | **In progress** | Dot (rust-paste) | [`src/tab_text.rs`](src/tab_text.rs) · [`tests/tab_text.rs`](tests/tab_text.rs) | Bounded matching over caller-provided text; no page reads or CEF hooks. Caller-supplied text matching and Unicode offsets tested; CEF extraction and native integration pending. |
| `apps/desktop/src/main/tabs/TabManager.ts` | **In progress** | arena.ai agent #3 | [`src/desktop/mod.rs`](src/desktop/mod.rs) | Native tab lifecycle, delayed restore, pinning, reorder, split pairs and workspace reassignment exist. Original saved navigation stacks, tab groups/containers, sleeping, tree-tab and media/PiP orchestration remain incomplete or unverified; core tab smoke coverage is not full parity. |
| `apps/desktop/src/main/tasks.ts` | **In progress** | Dot (rust-snooze) | [`src/task_snapshot.rs`](src/task_snapshot.rs) · [`tests/task_snapshot.rs`](tests/task_snapshot.rs) | Shared scope · Task Manager presentation from caller-supplied metrics; no process access or control. Pure metrics grouping and sorted presentation tested; live stats pending. |
| `apps/desktop/src/main/totp.ts` | **Done** |  | [`src/privacy/totp.rs`](src/privacy/totp.rs) | Compared with the original snapshot; preserves RFC 6238 generation, supported hash algorithms, countdown, SHA-1 leak hashing, and range parsing. |
| `apps/desktop/src/main/updater.test.ts` | **In progress** | Dot (rust-snooze) | [`tests/original_updater_policy_fixtures.rs`](tests/original_updater_policy_fixtures.rs) | Synthetic retry and label fixtures. |
| `apps/desktop/src/main/updater.ts` | **In progress** | Dot (rust-snooze) | [`src/update_retry_policy.rs`](src/update_retry_policy.rs) · [`tests/update_retry_policy.rs`](tests/update_retry_policy.rs) | Shared scope · Pure retry bounds and labels; no downloading or installing. |
| `apps/desktop/src/main/webApps.test.ts` | **Done** | Dot (rust-feature-integration) | [`src/web_app_launch.rs`](src/web_app_launch.rs) · [`tests/web_app_launch.rs`](tests/web_app_launch.rs) | Inert launch-metadata fixture coverage only. Verified original web-only argument, quoting, field-code and single-line title test coverage. |
| `apps/desktop/src/main/webApps.ts` | **In progress** | Dot (rust-feature-integration) | [`src/web_app_launch.rs`](src/web_app_launch.rs) · [`tests/web_app_launch.rs`](tests/web_app_launch.rs) | Pure web-app launch metadata only; no launching or filesystem writes. Standalone launch URL policy and Desktop Entry escaping tested; native lifecycle, shortcut registration and icon wiring remain. |
| `apps/desktop/src/main/window.ts` | **In progress** | arena.ai agent #3 | [`src/desktop/mod.rs`](src/desktop/mod.rs) · [`src/profile.rs`](src/profile.rs) | Shared scope · Native CEF chrome, browser commands and persistent workspace rename/removal exist. Original app/little-window modes and browser-facing auth, autofill, preview and auxiliary-panel orchestration remain incomplete or unverified; excluded VPN/Terra Code features are not completion blockers. |
| `apps/desktop/src/main/workspaceSchedule.test.ts` | **Done** |  | [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Original weekday windows, overnight, validation and human-readable label cases. |

## Preload

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `apps/desktop/src/preload/bridge.ts` | **Pending** |  |  |  |
| `apps/desktop/src/preload/extensions.ts` | **Pending** |  |  |  |
| `apps/desktop/src/preload/index.ts` | **Pending** |  |  |  |
| `apps/desktop/src/preload/internal.ts` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/preload/overlay.ts` | **Pending** |  |  |  |
| `apps/desktop/src/preload/pageExtras.ts` | **Pending** |  |  |  |
| `apps/desktop/src/preload/theme.ts` | **Pending** |  |  |  |

## Desktop interface

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `apps/desktop/src/renderer/index.html` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/internal.html` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/overlay.html` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/App.tsx` | **In progress** | arena.ai agent #3 | [`src/desktop/chrome.rs`](src/desktop/chrome.rs) | Native shell, tabs, toolbar and sidebar sites exist. Original installed-app shell, toolbar auto-hide, bookmark layout combinations, assistant/extension panel composition and study-chime integration lack full native parity verification. |
| `apps/desktop/src/renderer/src/components/AppWindowBar.tsx` | **In progress** | Dot (rust-feature-integration) | [`src/app_window_policy.rs`](src/app_window_policy.rs) · [`tests/app_window_policy.rs`](tests/app_window_policy.rs) | Pure installed-site window control metadata and dispatch policy only. Tab-scoped inert control intent and enabled-state fixtures; native browser controls remain pending. |
| `apps/desktop/src/renderer/src/components/AssistantPanel.tsx` | **In progress** | Codex (web search integration) |  | Shared scope |
| `apps/desktop/src/renderer/src/components/BookmarksBar.tsx` | **In progress** | arena.ai agent #3 | [`src/desktop/chrome.rs`](src/desktop/chrome.rs) · [`src/desktop/bookmark_actions.rs`](src/desktop/bookmark_actions.rs) | Native bar now measures actual CEF control widths, exposes overflow instead of a fixed eight-item cap, and opens nested inline folder menus using the same ordering as the library. Added width-boundary regressions awaiting execution. Native menu/resize verification and original drag reordering/drop into folders remain incomplete. |
| `apps/desktop/src/renderer/src/components/ExtensionPanel.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/components/Favicon.tsx` | **In progress** | Dot (rust-paste) | [`src/favicon_choice.rs`](src/favicon_choice.rs) · [`tests/favicon_choice.rs`](tests/favicon_choice.rs) | Shared scope · Pure favicon presentation choice; no image fetch or rendering. Original spinner, glyph and fallback order, ASCII prefix, image size and error handling tested; native tab rendering still pending. |
| `apps/desktop/src/renderer/src/components/FindBar.tsx` | **Done** | arena.ai agent #3 | [`src/page_tools/find.rs`](src/page_tools/find.rs) · [`src/desktop/find_actions.rs`](src/desktop/find_actions.rs) · [`src/desktop/chrome.rs`](src/desktop/chrome.rs) · [`tests/find_bar.rs`](tests/find_bar.rs) · [`tests/desktop_smoke.rs`](tests/desktop_smoke.rs) | Verified against the original component: window-local lifetime, pending cross-tab query handoff, focus/select on open, retained match-case, Enter/Shift+Enter navigation, live active/total feedback, empty-query clearing and disabled no-match controls. Eight portable cases and the native counts/case/focus/body-text handoff smoke passed on 6acee95 (desktop run 47254604856). CEF count-only search semantics were fixed rather than hiding zero ordinals. |
| `apps/desktop/src/renderer/src/components/NowPlaying.tsx` | **In progress** | Dot (rust-paste) | [`src/now_playing_view.rs`](src/now_playing_view.rs) · [`tests/now_playing_view.rs`](tests/now_playing_view.rs) | One selected tab's media presentation only. Reference labels, compact layout metadata and fallback status fixtures; native media wiring remains pending. |
| `apps/desktop/src/renderer/src/components/Omnibox.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/chrome.rs`](src/desktop/chrome.rs) | Shared scope · Address entry, inline completion and an anchored overlay with calculator and scoped suggestions. Remote suggestions and assistant integration are pending. |
| `apps/desktop/src/renderer/src/components/PageSlot.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/chrome.rs`](src/desktop/chrome.rs) · [`src/desktop/vertical_tabs.rs`](src/desktop/vertical_tabs.rs) · [`src/desktop/client.rs`](src/desktop/client.rs) · [`src/tab_tools/tabs.rs`](src/tab_tools/tabs.rs) | Split view as the original's `SplitCard`s, verified in desktop screenshots: bordered cards with an accent border on the active side, a 32px bar with icon and title (“New tab” for the new tab page), Link (left card: links from the left page open on the right, focus stays left), Swap sides, Show only this tab, Close tab, clicking a bar picks that side, and the divider pill drags between 20% and 80% (double-click resets to half), with the ratio remembered. **Depends on:** the drop halves for dragging a tab onto the page need tab drag pictures (`state/tabDrag.ts`, Dot), and the docked DevTools strip needs DevTools docked in the window, which the Rust browser doesn't do (DevTools opens in its own window). |
| `apps/desktop/src/renderer/src/components/SidebarSites.tsx` | **Done** | arena.ai agent #4 | [`src/desktop/sidebar_sites.rs`](src/desktop/sidebar_sites.rs) · [`src/desktop/chrome.rs`](src/desktop/chrome.rs) · [`src/desktop/tab_utility_actions.rs`](src/desktop/tab_utility_actions.rs) | Verified against the original in desktop screenshots and the smoke test: the 44px rail (hidden with no sites) with each site's bookmark icon or first letter, the accent mark by the open site and “Add this page to the sidebar” up to the limit; right-click for Open as tab, Reload, Move up/down and Remove from sidebar; the panel's header with Back (off when it can't), the name, Reload (spinning while loading), Open as tab and Close; and the left-edge handle resizing it between 300 and 720, saved on release. |
| `apps/desktop/src/renderer/src/components/SidebarTimer.tsx` | **In progress** | Dot (rust-snooze) | [`src/sidebar_timer_display.rs`](src/sidebar_timer_display.rs) · [`tests/sidebar_timer_display.rs`](tests/sidebar_timer_display.rs) | Pure timer clock and accessibility presentation only. Original timer modes, countdown rounding, progress, goal text and accessible labels tested; live controls and sidebar wiring still pending. |
| `apps/desktop/src/renderer/src/components/Tab.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/vertical_tabs.rs`](src/desktop/vertical_tabs.rs) | The vertical row uses the original controls, type, icons and active state. Horizontal layout, tab drag, site icons and groups are pending. |
| `apps/desktop/src/renderer/src/components/TabGroupHeader.tsx` | **In progress** | Dot (rust-site-font) | [`src/tab_group_header.rs`](src/tab_group_header.rs) · [`tests/tab_group_header.rs`](tests/tab_group_header.rs) | Header state and presentation metadata only. Fold/rename state and preview count tested; native callbacks/rendering pending. |
| `apps/desktop/src/renderer/src/components/TabStrip.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/chrome.rs`](src/desktop/chrome.rs) · [`src/desktop/vertical_tabs.rs`](src/desktop/vertical_tabs.rs) · [`src/desktop/vertical_tabs.css`](src/desktop/vertical_tabs.css) | Verified in desktop screenshots: the 40px strip with the workspace bar, tabs that shrink to their icon with flared active tab and dividers, scrolling sideways with the wheel and keeping the open tab in view, drag to reorder, middle-click to close, New tab and Search tabs, and the workspace editor opening under it. **Depends on:** tab groups and their headers (`TabGroupHeader.tsx`, Dot; there are no tab groups in the Rust tab manager yet) and site icons on tabs (`Favicon.tsx`, Dot). |
| `apps/desktop/src/renderer/src/components/Toolbar.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/chrome.rs`](src/desktop/chrome.rs) | Shared scope · Native navigation, address and library controls. |
| `apps/desktop/src/renderer/src/components/UpdatingScreen.tsx` | **In progress** | Dot (rust-site-font) | [`src/update_screen.rs`](src/update_screen.rs) · [`tests/update_screen.rs`](tests/update_screen.rs) | Script-free update presentation only; no updater changes. Install-only escaped view tested; native screen wiring pending. |
| `apps/desktop/src/renderer/src/components/VerticalBookmarks.tsx` | **In progress** | Dot (rust-snooze) | [`src/vertical_bookmarks_view.rs`](src/vertical_bookmarks_view.rs) · [`tests/vertical_bookmarks_view.rs`](tests/vertical_bookmarks_view.rs) | Passive bookmark rail and folder projection only. Native navigation, settings and UI integration remain unverified. |
| `apps/desktop/src/renderer/src/components/VerticalTabs.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/vertical_tabs.rs`](src/desktop/vertical_tabs.rs) · [`src/desktop/vertical_tabs.css`](src/desktop/vertical_tabs.css) · [`src/desktop/chrome.rs`](src/desktop/chrome.rs) | Verified in desktop screenshots and the smoke test: the sidebar with pinned tabs, the tab list, New tab, collapse to a 48px rail and expand, dragging tabs to reorder, middle-click to close, double-click the empty space for a new tab, the edge handle resizing it between 180 and 480 (saved on release), and the workspace bar and Search tabs along the foot. **Depends on:** Organise tabs and Clean up tabs, which ask the assistant (Codex); tab groups (`TabGroupHeader.tsx`, Dot); `NowPlaying`, `SidebarTimer` and `VerticalBookmarks` (Dot); and the window buttons for a frameless window (`AppWindowBar`, Dot). |
| `apps/desktop/src/renderer/src/components/WorkspaceBar.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/vertical_tabs.rs`](src/desktop/vertical_tabs.rs) · [`src/desktop/tab_utility_actions.rs`](src/desktop/tab_utility_actions.rs) | Verified in desktop screenshots and the smoke test: one letter per workspace with Ctrl Alt number in its tooltip, the single workspace shown by name across the foot, New workspace, switching, and right-click to rename, in both the sidebar's foot and the tab strip. **Depends on:** Focus Mode — the dot on a workspace in Focus Mode and setting it from the editor need a workspace `focus` field and Focus Mode itself (`WorkspaceEditor.tsx`, agent #5). |
| `apps/desktop/src/renderer/src/env.d.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/index.css` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/ColorPicker.tsx` | **In progress** | arena.ai agent #4 | [`src/color_picker.rs`](src/color_picker.rs) · [`tests/color_picker.rs`](tests/color_picker.rs) | Colour conversion, presets and the picker's state are ported and tested. **Depends on:** the original opens it only from the new tab page's Customise panel (Background › Colour), which isn't ported; that panel is part of NewTabPage, which waits on the assistant (Codex), so the picker has nowhere to show yet. |
| `apps/desktop/src/renderer/src/internal/ConfirmButton.tsx` | **In progress** | Dot (rust-site-font) | [`src/confirm_button.rs`](src/confirm_button.rs) · [`tests/confirm_button.rs`](tests/confirm_button.rs) | Local two-press confirmation behavior; native widget wiring separate. Four-second press/blur model tested; native widget wiring pending. |
| `apps/desktop/src/renderer/src/internal/EmptyState.tsx` | **In progress** | Dot (rust-site-font) | [`src/empty_state.rs`](src/empty_state.rs) · [`tests/empty_state.rs`](tests/empty_state.rs) | Local empty-state display and escaped markup only. Escaped markup and accessible status tested; page integration pending. |
| `apps/desktop/src/renderer/src/internal/InternalApp.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/pages.rs`](src/desktop/pages.rs) | Shared scope · Rust-rendered internal pages with shared navigation. |
| `apps/desktop/src/renderer/src/internal/api.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/internal.css` | **In progress** | Dot (rust-paste) | [`assets/ui/internal.css`](assets/ui/internal.css) · [`tests/ui_internal_style_parity.rs`](tests/ui_internal_style_parity.rs) | Existing stylesheet is read-only; test settings visibility and print selectors. |
| `apps/desktop/src/renderer/src/internal/main.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/AiPage.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/ArchivePage.tsx` | **Done** | arena.ai agent #4 | [`src/internal_pages/archive.rs`](src/internal_pages/archive.rs) · [`src/desktop/tab_utility_actions.rs`](src/desktop/tab_utility_actions.rs) · [`src/tab_tools/state.rs`](src/tab_tools/state.rs) · [`src/desktop/audible.rs`](src/desktop/audible.rs) | Verified against the original in screenshots and tests: original layout, saved tab sets with the routine editor (day toggles with Save off until a day and a time are set, time, workspace, “Stop opening it”) that open on the 30-second tick, the Archive unused tabs choice applied by `archiveIdle`'s rules (active, pinned, split, playing sound, open DevTools and internal pages kept), snoozed tabs, closed tab groups with reopen and forget, archived-tab search, clear confirmation, and refreshing when shown again. Closed groups are created by the tab strip's Close group, which arrives with tab groups (TabStrip row); popups open as their own tabs in Rust, so the original's opener pairing has nothing to keep. |
| `apps/desktop/src/renderer/src/internal/pages/ArtifactsView.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/AssistantPage.tsx` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/renderer/src/internal/pages/BlockedPage.tsx` | **In progress** | Dot (rust-feature-integration) | [`src/blocked_page_view.rs`](src/blocked_page_view.rs) · [`tests/blocked_page_view.rs`](tests/blocked_page_view.rs) | Passive blocked-page labels and countdown display only; no bypass, navigation, grace activation or settings API. |
| `apps/desktop/src/renderer/src/internal/pages/BlockerPage.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/BookmarksPage.tsx` | **Done** | arena.ai agent #4 | [`src/internal_pages/bookmarks.rs`](src/internal_pages/bookmarks.rs) · [`src/desktop/bookmark_actions.rs`](src/desktop/bookmark_actions.rs) · [`src/web_ui/mod.rs`](src/web_ui/mod.rs) · [`src/desktop/site_icons.rs`](src/desktop/site_icons.rs) | Verified against the original in screenshots and tests: original layout with folding nested folders and counts, the tools menu (import, export, tidy up), New folder, inline edit that keeps what was typed when the address is refused, Folder and More menus (move, rename, add inside, delete), multi-word search with folder paths, and the tidy-up for copies and gone pages with two-press Remove all. Site icons follow the original's `needsIcon`/`storeIcon`/`fillMissingIcons`: a visited page's icon is kept when a bookmark on its site has none, and other sites are asked for `/favicon.ico` once, within 128 KB and 8 seconds; nothing is kept in a private window. Icons are recognised by their bytes (PNG, ICO, GIF, JPEG, WebP), so SVG icons are left out, as the Rust `site_icon_validation` decides. |
| `apps/desktop/src/renderer/src/internal/pages/BriefsPage.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/ChatSidebar.tsx` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/renderer/src/internal/pages/ChatStart.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/DownloadsPage.tsx` | **In progress** | arena.ai agent #4 | [`src/internal_pages/downloads.rs`](src/internal_pages/downloads.rs) · [`src/desktop/downloads.rs`](src/desktop/downloads.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) | Compared with the original snapshot in screenshots: original layout, live progress, open-when-done, pause, resume, cancel, rename with the original's checks, show in folder, open, remove and clear finished. The AI name suggestion waits for the assistant. |
| `apps/desktop/src/renderer/src/internal/pages/FlagsPage.tsx` | **In progress** | Dot (rust-snooze) | [`src/flags_page_view.rs`](src/flags_page_view.rs) · [`tests/flags_page_view.rs`](tests/flags_page_view.rs) | Passive settings groups, checked state and restart indication; no flag changes, restart or native wiring. |
| `apps/desktop/src/renderer/src/internal/pages/FocusPage.tsx` | **In progress** | Dot (rust-feature-integration) | [`src/focus_page_view.rs`](src/focus_page_view.rs) · [`tests/focus_page_view.rs`](tests/focus_page_view.rs) | Passive study calendar view model only; runtime, chart UI and controls unverified. |
| `apps/desktop/src/renderer/src/internal/pages/HighlightsPage.tsx` | **In progress** | Dot (rust-paste) | [`src/highlights_page_view.rs`](src/highlights_page_view.rs) · [`tests/highlights_page_view.rs`](tests/highlights_page_view.rs) | Passive headings, labels and empty states only. |
| `apps/desktop/src/renderer/src/internal/pages/HistoryPage.tsx` | **In progress** | arena.ai agent #4 | [`src/internal_pages/history.rs`](src/internal_pages/history.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) | Compared with the original snapshot in screenshots: original layout, search as you type, sticky day headings, folded busy hosts, item removal and the two-press clear. Ask AI and day recaps wait for the assistant. |
| `apps/desktop/src/renderer/src/internal/pages/MarkupPage.tsx` | **In progress** | Dot (rust-paste) | [`src/markup_tool_view.rs`](src/markup_tool_view.rs) · [`tests/markup_tool_view.rs`](tests/markup_tool_view.rs) | Passive tool names, shortcuts and swatches only. |
| `apps/desktop/src/renderer/src/internal/pages/NewTabPage.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/pages.rs`](src/desktop/pages.rs) | The clock, date, centered search and most-visited shortcuts use the original styles. Customization and assistant widgets are pending. |
| `apps/desktop/src/renderer/src/internal/pages/PasswordsPage.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/PdfPage.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/PrintDialog.tsx` | **Done** | arena.ai agent #4 | [`src/desktop/print_dialog.rs`](src/desktop/print_dialog.rs) · [`src/desktop/print_dialog.css`](src/desktop/print_dialog.css) · [`src/desktop/mod.rs`](src/desktop/mod.rs) · [`src/desktop/print_dialog.js`](src/desktop/print_dialog.js) | Verified against the original in screenshots: the original box with Destination, Pages (All or Custom with the original's `parsePageRanges` and its warning), Layout, Copies, Colour and Two-sided for printers, the live page or sheet count, Save or Print with Saving…/Printing…, and a preview that redraws a moment after the pages or layout change. Pages are drawn by Poppler's `pdftoppm` where the original used pdf.js, and the box opens from Print preview for any page, as the Rust browser has no separate PDF viewer of its own. |
| `apps/desktop/src/renderer/src/internal/pages/ProjectsView.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/ReadingPage.tsx` | **In progress** | arena.ai agent #4 | [`src/desktop/reading_page.rs`](src/desktop/reading_page.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) | Compared with the original snapshot in screenshots: original layout, Unread/All, progress bars and minutes left, Read something in, saved summaries that fold open, and read and remove controls. Summarise, Summarise unread and the digest wait for the assistant. |
| `apps/desktop/src/renderer/src/internal/pages/SettingsExtras.tsx` | **In progress** | arena.ai agent #4 | [`src/internal_pages/settings.rs`](src/internal_pages/settings.rs) · [`src/desktop/clear_data.rs`](src/desktop/clear_data.rs) · [`src/desktop/mod.rs`](src/desktop/mod.rs) | `ClearDataPanel` is in Settings › Privacy in the original layout, opened by Ctrl Shift Delete at `#privacy/clear-data`. `StartupPages` (add with the original's `typedAddress` and warnings, remove, Use open tabs, at most 20) shows under “Open these pages”, and `HomePageRow` saves on Enter or leaving the box and warns when it isn't a web address. `KeyboardPage` shows every shortcut by group as key caps, only the keys this build answers to, then Fixed keys. **Depends on:** choosing your own keys (Add, Press keys…, Reset, Reset every shortcut) needs saved shortcut overrides and the window's keys built from them (`shortcuts.ts`/`settings.ts`, agent #6); `SiteList` needs the pop-up, kept-awake and muted site lists in settings (agent #6; kept awake also needs Dot's memory saver), and `GestureList` needs the mouse gestures setting and gestures on pages. |
| `apps/desktop/src/renderer/src/internal/pages/SettingsPage.tsx` | **In progress** | arena.ai agent #4 | [`src/internal_pages/settings.rs`](src/internal_pages/settings.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) · [`src/desktop/mod.rs`](src/desktop/mod.rs) · [`assets/ui/internal.js`](assets/ui/internal.js) | Framed in the original layout, verified in screenshots for each page. It has the search (with “/” and Escape), Changed only, the header for each page, sections and rows with their hints and search words, a Reset on each changed row, “Reset this page to defaults”, and jumping from a result to its page. Every setting the Rust profile has is listed in its original page and words: startup (with startup pages), home page, theme, tab layout, bookmarks bar, search engine, address autofill, HTTPS-only, clean links and GPC. Importing from another browser is under Your data, and the version is under About. Still to port: Changed lately (the profile keeps no change times), the AI page, and the many settings not yet in the Rust profile (accent, zoom, keywords, permissions, performance, sync, extensions, updates). |
| `apps/desktop/src/renderer/src/internal/pages/SiteSettings.tsx` | **In progress** | arena.ai agent #4 | [`src/internal_pages/settings.rs`](src/internal_pages/settings.rs) · [`src/desktop/site_appearance.rs`](src/desktop/site_appearance.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) · [`src/desktop/mod.rs`](src/desktop/mod.rs) | `PageTweaks` is in Settings › Appearance, verified in desktop screenshots: the original's empty text, a row per site sorted with “N hidden parts · Own CSS”, Add or Edit CSS opening the editor in place (6 rows, the original placeholder, Save and Cancel, keeping the site's font), Show all, and adding a site with “Enter a site, like example.com” when it isn't one; open tabs on the site update. Fonts and hiding by selector stay on the Site appearance page. **Depends on:** `ForgetOnClose` needs the forget-on-close site lists (`settings.ts`, agent #6), and `MiniAppsSection` (“Kept from the assistant”) needs the assistant's mini apps (Codex). |
| `apps/desktop/src/renderer/src/internal/pages/TasksPage.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/pages/WatchingPage.tsx` | **In progress** | Dot (rust-paste) | [`src/watch_chart.rs`](src/watch_chart.rs) · [`tests/watch_chart.rs`](tests/watch_chart.rs) | Pure numeric chart formatting only. History geometry verified; page and watch integration pending. |
| `apps/desktop/src/renderer/src/internal/scan.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/internal/settingsGroups.ts` | **In progress** | Dot (rust-paste) | [`src/settings_navigation.rs`](src/settings_navigation.rs) · [`tests/settings_navigation.rs`](tests/settings_navigation.rs) | Settings categories and deep-link parsing only. Category metadata and fragment parser tests pass; native settings navigation pending. |
| `apps/desktop/src/renderer/src/internal/settingsParts.tsx` | **In progress** | Dot (rust-paste) | [`src/settings_navigation.rs`](src/settings_navigation.rs) · [`tests/settings_navigation.rs`](tests/settings_navigation.rs) | Pure settings text matching only. All-word label/hint matching tested; UI dispatch pending. |
| `apps/desktop/src/renderer/src/internal/welcome/WelcomePage.tsx` | **In progress** | Dot (rust-paste) | [`src/welcome_intro_view.rs`](src/welcome_intro_view.rs) · [`tests/welcome_intro_view.rs`](tests/welcome_intro_view.rs) | Intro copy, Begin/skip and sound indicator only; no setup actions. |
| `apps/desktop/src/renderer/src/internal/welcome/globe.ts` | **In progress** | Dot (rust-paste) | [`src/welcome_globe_geometry.rs`](src/welcome_globe_geometry.rs) · [`tests/welcome_globe_geometry.rs`](tests/welcome_globe_geometry.rs) | Pure scene geometry; no WebGL or animation clock. |
| `apps/desktop/src/renderer/src/internal/welcome/land.ts` | **In progress** | Dot (rust-paste) | [`assets/welcome/land_mask.b64`](assets/welcome/land_mask.b64) · [`tests/welcome_land_mask.rs`](tests/welcome_land_mask.rs) | Inert Natural Earth mask provenance and integrity. |
| `apps/desktop/src/renderer/src/internal/welcome/sound.ts` | **In progress** | Dot (rust-paste) | [`src/welcome_sound_recipe.rs`](src/welcome_sound_recipe.rs) · [`tests/welcome_sound_recipe.rs`](tests/welcome_sound_recipe.rs) | Deterministic sound recipe; no playback. |
| `apps/desktop/src/renderer/src/internal/welcome/welcome.css` | **In progress** | Dot (rust-paste) | [`assets/welcome/welcome_presentation.css`](assets/welcome/welcome_presentation.css) · [`tests/welcome_presentation_style.rs`](tests/welcome_presentation_style.rs) | Scoped intro fallback and reduced-motion styles. |
| `apps/desktop/src/renderer/src/main.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/AnswerCard.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/AppLinkPrompt.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/AuthPopup.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/BookmarkEditor.tsx` | **In progress** | Dot (rust-paste) | [`src/bookmark_editor_view.rs`](src/bookmark_editor_view.rs) · [`tests/bookmark_editor_view.rs`](tests/bookmark_editor_view.rs) | Passive bookmark editor form projection only; saving, focus and native overlay unverified. |
| `apps/desktop/src/renderer/src/overlay/CleanupPopup.tsx` | **In progress** | Dot (rust-paste) | [`src/cleanup_popup_view.rs`](src/cleanup_popup_view.rs) · [`tests/cleanup_popup_view.rs`](tests/cleanup_popup_view.rs) | Passive candidate copy and counts; no tab commands. |
| `apps/desktop/src/renderer/src/overlay/CommandPalette.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/DownloadsPanel.tsx` | **In progress** | Dot (rust-paste) | [`src/downloads_panel_view.rs`](src/downloads_panel_view.rs) · [`tests/downloads_panel_view.rs`](tests/downloads_panel_view.rs) | Passive download rows and progress/control availability only; no file, transfer, or native actions. |
| `apps/desktop/src/renderer/src/overlay/ExtensionsPopup.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/LinkPreviewCard.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/OverlayApp.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/PasswordPrompt.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/PasswordSuggest.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/SiteControls.tsx` | **In progress** | arena.ai agent #5 | [`src/desktop/qr_actions.rs`](src/desktop/qr_actions.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) · [`src/desktop/pages.css`](src/desktop/pages.css) | Ports QR rendering and Copy link to a dedicated internal browser page reached from the native menu. The site controls popup placement and unrelated controls remain open. |
| `apps/desktop/src/renderer/src/overlay/SuggestionList.tsx` | **In progress** | arena.ai agent #5 | [`src/desktop/chrome.rs`](src/desktop/chrome.rs) | Keyboard and pointer selection of local suggestions. |
| `apps/desktop/src/renderer/src/overlay/TabSearch.tsx` | **In progress** | arena.ai agent #5 | [`src/omnibox.rs`](src/omnibox.rs) | Search open tab titles and addresses from the sidebar. The original popup and page-text search are pending. |
| `apps/desktop/src/renderer/src/overlay/WorkspaceEditor.tsx` | **In progress** | arena.ai agent #5 | [`src/desktop/vertical_tabs.rs`](src/desktop/vertical_tabs.rs) · [`src/desktop/vertical_tabs.css`](src/desktop/vertical_tabs.css) · [`src/profile.rs`](src/profile.rs) | Shared scope · Create, rename and remove workspaces from a sidebar editor. Scheduling, Focus Mode and the original popup layout are pending. |
| `apps/desktop/src/renderer/src/overlay/main.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/overlay/overlay.css` | **In progress** | Dot (rust-paste) | [`assets/ui/overlay_presentation.css`](assets/ui/overlay_presentation.css) · [`tests/overlay_presentation_style.rs`](tests/overlay_presentation_style.rs) | Isolated animation styles; no popup wiring. |
| `apps/desktop/src/renderer/src/shared/ChoiceList.tsx` | **In progress** | Dot (rust-site-font) | [`src/choice_list.rs`](src/choice_list.rs) · [`tests/choice_list.rs`](tests/choice_list.rs) | Local choice-list markup and styles only. Escaped single/multiple choice markup tested; interaction wiring pending. |
| `apps/desktop/src/renderer/src/shared/CodePane.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/shared/PresentMode.tsx` | **In progress** | Dot (rust-snooze) | [`src/presentation_view.rs`](src/presentation_view.rs) · [`tests/presentation_view.rs`](tests/presentation_view.rs) | Passive slide navigation and text presentation only; fullscreen and native controls unverified. |
| `apps/desktop/src/renderer/src/shared/PresetGallery.tsx` | **In progress** | Dot (rust-site-font) | [`src/preset_gallery_view.rs`](src/preset_gallery_view.rs) · [`tests/preset_gallery_view.rs`](tests/preset_gallery_view.rs) | Passive built-in/custom preset cards, labels and keyboard intent only; no inference, deletion or native focus. |
| `apps/desktop/src/renderer/src/shared/QuestionCard.tsx` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/renderer/src/shared/ReplyContent.tsx` | **Pending** |  |  | Shared scope |
| `apps/desktop/src/renderer/src/shared/ReportPane.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/shared/ResizeHandle.tsx` | **In progress** | arena.ai agent #5 | [`src/resize_handle.rs`](src/resize_handle.rs) · [`tests/resize_handle.rs`](tests/resize_handle.rs) | Resize model and input handling ported. Native surfaces and styling pending. |
| `apps/desktop/src/renderer/src/shared/TabPicker.tsx` | **In progress** | Dot (rust-paste) | [`src/tab_picker_view.rs`](src/tab_picker_view.rs) · [`tests/tab_picker_view.rs`](tests/tab_picker_view.rs) | Passive tab labels and picked badges; no actions. |
| `apps/desktop/src/renderer/src/shared/VoiceButton.tsx` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/shared/chime.ts` | **In progress** | arena.ai agent #5 | [`src/chime.rs`](src/chime.rs) · [`tests/chime.rs`](tests/chime.rs) | Tone timing and gain match the reference. Sound playback pending. |
| `apps/desktop/src/renderer/src/shared/funFlags.css` | **In progress** | Dot (rust-paste) | [`assets/ui/fun_flags_presentation.css`](assets/ui/fun_flags_presentation.css) · [`tests/fun_flags_presentation_style.rs`](tests/fun_flags_presentation_style.rs) | Inert decorative and reduced-motion styles. |
| `apps/desktop/src/renderer/src/shared/funFlags.ts` | **In progress** | arena.ai agent #5 | [`src/fun_flags.rs`](src/fun_flags.rs) · [`tests/fun_flags.rs`](tests/fun_flags.rs) | Daylight/disco accents and reduced-motion precedence tested; DOM, style and sound wiring pending. |
| `apps/desktop/src/renderer/src/shared/highlight.test.ts` | **In progress** | arena.ai agent #5 | [`tests/code_highlight.rs`](tests/code_highlight.rs) | Original tokenization fixtures run in Rust. Renderer parity remains separate. |
| `apps/desktop/src/renderer/src/shared/highlight.ts` | **In progress** | arena.ai agent #5 | [`src/code_highlight.rs`](src/code_highlight.rs) | Generic tokenizer ported and tested. The rendered code pane is not wired. |
| `apps/desktop/src/renderer/src/shared/markFound.ts` | **In progress** | arena.ai agent #5 | [`src/mark_found.rs`](src/mark_found.rs) · [`tests/mark_found.rs`](tests/mark_found.rs) | Result matching and safe UTF-16 text ranges ported; DOM wiring pending. |
| `apps/desktop/src/renderer/src/shared/pasteCleanly.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/shared/pastedPicture.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/shared/speak.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/shared/stopNotes.ts` | **In progress** | Dot (rust-paste) | [`src/reply_stop_labels.rs`](src/reply_stop_labels.rs) · [`tests/reply_stop_labels.rs`](tests/reply_stop_labels.rs) | Static reason-to-label lookup only. |
| `apps/desktop/src/renderer/src/shared/useAutofill.ts` | **In progress** | arena.ai agent #5 | [`src/desktop/chrome.rs`](src/desktop/chrome.rs) | Inline completion, Enter acceptance and continued typing pass the desktop smoke test. IME and edit-edge cases still need comparison. |
| `apps/desktop/src/renderer/src/state/app.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/state/assistant.ts` | **In progress** | Codex (web search integration) |  | Shared scope |
| `apps/desktop/src/renderer/src/state/files.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/state/overlay.ts` | **Pending** |  |  |  |
| `apps/desktop/src/renderer/src/state/tabDrag.ts` | **In progress** | Dot (rust-snooze) | [`src/tab_drag_state.rs`](src/tab_drag_state.rs) · [`tests/tab_drag_state.rs`](tests/tab_drag_state.rs) | Pure eligibility and preview lifecycle only. Eligibility and generation-checked capture/paint fixtures; actual drag and native capture remain pending. |
| `apps/desktop/src/renderer/src/state/tabs.ts` | **Pending** |  |  |  |

## Desktop build and packaging

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `apps/desktop/build/apparmor-profile.tpl` | **Pending** |  |  |  |
| `apps/desktop/build/icon.ico` | **Pending** |  |  |  |
| `apps/desktop/build/icon.png` | **Pending** |  |  |  |
| `apps/desktop/build/icons/128x128.png` | **Pending** |  |  |  |
| `apps/desktop/build/icons/16x16.png` | **Pending** |  |  |  |
| `apps/desktop/build/icons/24x24.png` | **Pending** |  |  |  |
| `apps/desktop/build/icons/256x256.png` | **Pending** |  |  |  |
| `apps/desktop/build/icons/32x32.png` | **Pending** |  |  |  |
| `apps/desktop/build/icons/48x48.png` | **Pending** |  |  |  |
| `apps/desktop/build/icons/512x512.png` | **Pending** |  |  |  |
| `apps/desktop/build/icons/64x64.png` | **Done** |  | [`assets/icon.png`](assets/icon.png) | The native window loads this original application icon. |
| `apps/desktop/electron-builder.yml` | **Pending** |  |  | Shared scope |
| `apps/desktop/electron.vite.config.ts` | **Pending** |  |  |  |
| `apps/desktop/package.json` | **Pending** |  |  | Shared scope |
| `apps/desktop/scripts/after-pack.cjs` | **Pending** |  |  |  |
| `apps/desktop/scripts/after-sign.cjs` | **Pending** |  |  |  |
| `apps/desktop/scripts/merge-mac-update.mjs` | **In progress** | Dot (rust-snooze) | [`src/mac_update_manifest.rs`](src/mac_update_manifest.rs) · [`tests/mac_update_manifest.rs`](tests/mac_update_manifest.rs) | Pure two-architecture metadata; no signing or writes. |
| `apps/desktop/scripts/vmp-sign.cjs` | **Pending** |  |  |  |
| `apps/desktop/tsconfig.node.json` | **Pending** |  |  |  |
| `apps/desktop/tsconfig.web.json` | **Pending** |  |  |  |

## End-to-end tests and fixtures

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `e2e/aiMock.ts` | **Pending** |  |  |  |
| `e2e/aifiles.spec.ts` | **Pending** |  |  |  |
| `e2e/app.ts` | **Pending** |  |  | Shared scope |
| `e2e/assistant.spec.ts` | **Pending** |  |  |  |
| `e2e/audit.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/autofill.spec.ts` | **Pending** |  |  |  |
| `e2e/briefs.spec.ts` | **Pending** |  |  |  |
| `e2e/browser.spec.ts` | **In progress** | arena.ai agent #5 | [`tests/desktop_smoke.rs`](tests/desktop_smoke.rs) | Linux desktop smoke covers navigation, tabs, sidebar collapse and expand, workspace creation and switching, bookmarks, private windows, session restore and internal-page isolation. It also verifies renaming and removing a workspace across two windows without losing their live tabs. |
| `e2e/fixtures/action-extension/background.js` | **Pending** |  |  |  |
| `e2e/fixtures/action-extension/manifest.json` | **Pending** |  |  |  |
| `e2e/fixtures/action-extension/page.html` | **Pending** |  |  |  |
| `e2e/fixtures/action-extension/popup.html` | **Pending** |  |  |  |
| `e2e/fixtures/action-extension/popup.js` | **Pending** |  |  |  |
| `e2e/fixtures/big-popup-extension/manifest.json` | **Pending** |  |  |  |
| `e2e/fixtures/big-popup-extension/popup.html` | **Pending** |  |  |  |
| `e2e/fixtures/big-popup-extension/popup.js` | **Pending** |  |  |  |
| `e2e/fixtures/extension/content.js` | **Pending** |  |  |  |
| `e2e/fixtures/extension/manifest.json` | **Pending** |  |  |  |
| `e2e/fixtures/newtab-extension/manifest.json` | **Pending** |  |  |  |
| `e2e/fixtures/newtab-extension/newtab.html` | **Pending** |  |  |  |
| `e2e/fixtures/side-panel-extension/background.js` | **Pending** |  |  |  |
| `e2e/fixtures/side-panel-extension/manifest.json` | **Pending** |  |  |  |
| `e2e/fixtures/side-panel-extension/panel.html` | **Pending** |  |  |  |
| `e2e/hidden.sh` | **Pending** |  |  |  |
| `e2e/menus-capture.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/newtab.spec.ts` | **Pending** |  |  |  |
| `e2e/omnibox.spec.ts` | **In progress** | arena.ai agent #5 | [`tests/desktop_smoke.rs`](tests/desktop_smoke.rs) | Linux desktop smoke covers address entry, inline completion and scoped history. Network suggestions are pending. |
| `e2e/performance.spec.ts` | **Pending** |  |  |  |
| `e2e/phase10.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/phase3.spec.ts` | **Pending** |  |  |  |
| `e2e/phase4.spec.ts` | **Pending** |  |  |  |
| `e2e/phase5.spec.ts` | **Pending** |  |  |  |
| `e2e/phase6.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/phase7.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/phase8.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/phase9.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/privacy.spec.ts` | **Pending** |  |  |  |
| `e2e/realAi.spec.ts` | **Pending** |  |  |  |
| `e2e/release0100.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release043.spec.ts` | **Pending** |  |  |  |
| `e2e/release044.spec.ts` | **In progress** | arena.ai agent #5 | [`tests/desktop_smoke.rs`](tests/desktop_smoke.rs) | The Linux smoke scenario loads a saved sidebar site and confirms that the active page and ordinary tab count stay the same. Other release scenarios remain pending. |
| `e2e/release045.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release046.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release047.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release048.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release051.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release052.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release054.spec.ts` | **Pending** |  |  |  |
| `e2e/release055.spec.ts` | **Pending** |  |  |  |
| `e2e/release060.spec.ts` | **Pending** |  |  |  |
| `e2e/release061.spec.ts` | **Pending** |  |  |  |
| `e2e/release062.spec.ts` | **Pending** |  |  |  |
| `e2e/release063.spec.ts` | **Pending** |  |  |  |
| `e2e/release064.spec.ts` | **Pending** |  |  |  |
| `e2e/release080.spec.ts` | **Pending** |  |  |  |
| `e2e/release090.spec.ts` | **Pending** |  |  |  |
| `e2e/release091.spec.ts` | **Pending** |  |  |  |
| `e2e/release092.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release093.spec.ts` | **Pending** |  |  |  |
| `e2e/release101.spec.ts` | **Pending** |  |  |  |
| `e2e/release102.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release103.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/release104.spec.ts` | **Pending** |  |  |  |
| `e2e/screens-capture.spec.ts` | **Pending** |  |  | Shared scope |
| `e2e/settings.spec.ts` | **Pending** |  |  |  |

## AI provider library

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `packages/ai/package.json` | **Pending** |  |  |  |
| `packages/ai/src/ai.test.ts` | **In progress** | arena.ai agent #5 | [`tests/assistant.rs`](tests/assistant.rs) | Shared scope · Rust loopback tests cover SSE and chat formatting/context including streamed tools. Status variants and remaining provider fixtures need coverage. |
| `packages/ai/src/anthropic.ts` | **Done** |  | [`src/assistant/anthropic.rs`](src/assistant/anthropic.rs) | Ports requests paginated model discovery streaming thinking and tool calls. |
| `packages/ai/src/context.ts` | **Done** |  | [`src/assistant/context.rs`](src/assistant/context.rs) | Ports prompts with bounded page context citations reports and attachment instructions. |
| `packages/ai/src/index.ts` | **Done** |  | [`src/assistant/mod.rs`](src/assistant/mod.rs) | Shared scope · Exports provider clients and portable assistant modules. |
| `packages/ai/src/openai.ts` | **Done** |  | [`src/assistant/openai.rs`](src/assistant/openai.rs) | Ports compatible message formatting models streaming replies tool calls and reasoning. |
| `packages/ai/src/sse.ts` | **Done** |  | [`src/assistant/sse.rs`](src/assistant/sse.rs) | Decodes incremental SSE across UTF-8 and line boundaries. |
| `packages/ai/src/tasks.test.ts` | **In progress** | arena.ai agent #5 | [`tests/assistant.rs`](tests/assistant.rs) | Tests cover tab grouping and commands, translation, date range parsing, site categories and rejected browser actions. |
| `packages/ai/src/tasks.ts` | **In progress** | arena.ai agent #5 | [`src/assistant/tasks.rs`](src/assistant/tasks.rs) | Ports assistant task prompt builders and parsers with desktop model invocation and task execution pending. |
| `packages/ai/src/thinking.test.ts` | **In progress** | arena.ai agent #5 | [`tests/assistant.rs`](tests/assistant.rs) | Loopback fixtures cover OpenAI effort and streaming plus Anthropic signed reasoning replay metadata. |
| `packages/ai/src/types.ts` | **Done** |  | [`src/assistant/types.rs`](src/assistant/types.rs) | Defines typed chat messages stream events provider options tool calls and API errors. |
| `packages/ai/tsconfig.json` | **Pending** |  |  |  |

## Shared browser logic

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `packages/shared/package.json` | **Pending** |  |  |  |
| `packages/shared/src/ai.ts` | **Done** |  | [`src/assistant/shared.rs`](src/assistant/shared.rs) | Shared scope · Ports provider and skill defaults, usage pricing, request and session types, image limits, and language, summary and endpoint helpers. The Terra Code folder field is excluded. |
| `packages/shared/src/archive.ts` | **Done** |  | [`src/archive.rs`](src/archive.rs) · [`tests/archive.rs`](tests/archive.rs) | Archive and closed-group data shapes and bounds. Retained Dots port and tests. |
| `packages/shared/src/blocker.test.ts` | **Done** |  | [`tests/privacy_ports.rs`](tests/privacy_ports.rs) | Ported exact and subdomain matching, day and overnight schedules, focus, allowlist, categories and validation cases. |
| `packages/shared/src/blocker.ts` | **Done** |  | [`src/privacy/blocker.rs`](src/privacy/blocker.rs) | Ported rule normalization, scheduling, focus, allowlisting, category candidate checks, validation, blocked URLs and messages. |
| `packages/shared/src/bookmarksHtml.ts` | **Done** |  | [`src/bookmarks_html.rs`](src/bookmarks_html.rs) · [`src/library/bookmarks_html.rs`](src/library/bookmarks_html.rs) · [`src/desktop/bookmark_actions.rs`](src/desktop/bookmark_actions.rs) | Netscape import and export follow the file size limit, preserve folder paths, and use native file dialogs. |
| `packages/shared/src/briefs.ts` | **In progress** | Dot (rust-paste) | [`src/briefs_text.rs`](src/briefs_text.rs) · [`tests/briefs_text.rs`](tests/briefs_text.rs) | Local brief text formatting only; no scheduling, requests, or model work. Bounded local formatting tests passed; scheduling and other shared behavior pending. |
| `packages/shared/src/calc.test.ts` | **Done** |  | [`tests/calc.rs`](tests/calc.rs) | All original test cases ported. |
| `packages/shared/src/calc.ts` | **Done** |  | [`src/calc.rs`](src/calc.rs) | Integrated into the address bar. All original calculator cases pass. |
| `packages/shared/src/chatExport.ts` | **Done** |  | [`src/reports/chat_export.rs`](src/reports/chat_export.rs) | Ports chat titles Markdown chat files and report or question formatting in exports. |
| `packages/shared/src/chatExtras.ts` | **Done** |  | [`src/reports/chat_extras.rs`](src/reports/chat_extras.rs) | Ports memorable-note parsing chat compaction context and token estimates plus Markdown note formatting. |
| `packages/shared/src/citations.test.ts` | **Done** |  | [`tests/citations.rs`](tests/citations.rs) | Exercises quote and timestamp citation markers URL generation and validation with the merged upstream tests. |
| `packages/shared/src/citations.ts` | **Done** |  | [`src/citations.rs`](src/citations.rs) | Ports citation markers and validation plus text-fragment and video links using the merged upstream implementation. |
| `packages/shared/src/clearData.ts` | **Done** |  | [`src/clear_data.rs`](src/clear_data.rs) · [`tests/clear_data.rs`](tests/clear_data.rs) | Original time ranges, clear targets, labels, and cutoff calculations are covered by Rust tests and used by the browser. |
| `packages/shared/src/containers.ts` | **Done** |  | [`src/privacy/containers.rs`](src/privacy/containers.rs) | Shared scope · Ported scoped container definitions, toolbar ordering, flags, extension metadata and import data types in Rust. |
| `packages/shared/src/downloadRules.ts` | **Done** |  | [`src/download_rules.rs`](src/download_rules.rs) | The shared rule matcher implements file type and origin matching and normalizes suggested names. |
| `packages/shared/src/downloadText.test.ts` | **Done** |  | [`tests/download_text.rs`](tests/download_text.rs) · [`tests/library.rs`](tests/library.rs) | The focused tests exercise compact sizes, byte rounding, rates, statuses, and ETA. |
| `packages/shared/src/downloadText.ts` | **Done** |  | [`src/download_text.rs`](src/download_text.rs) · [`src/desktop/pages.rs`](src/desktop/pages.rs) | The shared formatter supplies binary sizes, rate and ETA, and end states to the Downloads page. |
| `packages/shared/src/files.test.ts` | **Done** |  | [`tests/files.rs`](tests/files.rs) | Keeps the upstream Rust tests for fenced replies, streaming, edits, history, filename validation and previews. |
| `packages/shared/src/files.ts` | **Done** |  | [`src/files.rs`](src/files.rs) | Keeps the upstream Rust assistant-file syntax, version history, edit application, file names and preview type classifiers. |
| `packages/shared/src/gestures.ts` | **Done** |  | [`src/gestures.rs`](src/gestures.rs) · [`tests/gestures.rs`](tests/gestures.rs) | Gesture path and labels, arrow presentation, validation and page preference schema. Retained Dots port and tests. |
| `packages/shared/src/highlights.test.ts` | **Done** |  | [`tests/highlights.rs`](tests/highlights.rs) · [`tests/library.rs`](tests/library.rs) | Focused tests cover grouping, selection escaping, Markdown, and note inclusion. |
| `packages/shared/src/highlights.ts` | **Done** |  | [`src/highlights.rs`](src/highlights.rs) | Highlights preserve query, remove fragment, and build bounded prompts, note summaries, and Markdown. |
| `packages/shared/src/index.ts` | **Pending** |  |  | Shared scope |
| `packages/shared/src/ipc.ts` | **Pending** |  |  | Shared scope |
| `packages/shared/src/library.ts` | **In progress** | arena.ai agent #5 | [`src/library/bookmarks.rs`](src/library/bookmarks.rs) · [`src/library/downloads.rs`](src/library/downloads.rs) · [`src/library/storage.rs`](src/library/storage.rs) | Shared scope · Bookmark and download types and permission prompts are ported. Shared task and Web App types remain. |
| `packages/shared/src/memory.ts` | **Done** |  | [`src/memory.rs`](src/memory.rs) · [`tests/memory.rs`](tests/memory.rs) | Opt-in memory note schema and rendering, whitespace, and remember command. Retained Dots port and tests. |
| `packages/shared/src/newtab.test.ts` | **In progress** | arena.ai agent #5 | [`tests/page_tools.rs`](tests/page_tools.rs) | Ports the new-tab defaults, invalid customizations, background image signatures and contrast assertions. Combined scrubStack and settings sanitizer checks live outside this slice. |
| `packages/shared/src/newtab.ts` | **Done** |  | [`src/page_tools/newtab.rs`](src/page_tools/newtab.rs) | Ports widget settings, scheduling, defaults, input validation, image signature detection, and contrast detection. |
| `packages/shared/src/omnibox.test.ts` | **Done** |  | [`tests/omnibox.rs`](tests/omnibox.rs) | The original suggestion and autofill cases pass. |
| `packages/shared/src/omnibox.ts` | **Done** |  | [`src/omnibox.rs`](src/omnibox.rs) | Suggestion order, scopes, autofill, keywords and action types. Search provider calls and browser UI wiring have their own rows. |
| `packages/shared/src/onboarding.ts` | **Done** |  | [`src/onboarding.rs`](src/onboarding.rs) | Keeps the upstream Rust onboarding checklist, item validation, and state model with persisted transitions. |
| `packages/shared/src/overlay.test.ts` | **Done** |  | [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Original tooltip, overlay priority / empty, download panel, and link-preview dimensions and footprint cases. |
| `packages/shared/src/overlay.ts` | **In progress** | arena.ai agent #6 | [`src/tab_tools/overlay.rs`](src/tab_tools/overlay.rs) | Shared scope · Tooltip, popup, link preview, z-order footprint, hit-test geometry and site/download action validation. Renderer-specific data and native overlay wiring remain. |
| `packages/shared/src/passwords.ts` | **Pending** |  |  |  |
| `packages/shared/src/paste.test.ts` | **Done** |  | [`tests/paste.rs`](tests/paste.rs) | Keeps the upstream Rust paste tests for prose, code, whitespace, and entities. |
| `packages/shared/src/paste.ts` | **Done** |  | [`src/paste.rs`](src/paste.rs) | Keeps the upstream Rust paste cleanup and entity decoding, including preservation of code-like pasted content. |
| `packages/shared/src/phase3.test.ts` | **Pending** |  |  |  |
| `packages/shared/src/print.test.ts` | **Done** |  | [`tests/print.rs`](tests/print.rs) | Keeps the upstream Rust range and choice regression tests. |
| `packages/shared/src/print.ts` | **Done** |  | [`src/print.rs`](src/print.rs) | Keeps the upstream Rust print choices, default, validator and range parser with ascending unique page enumeration. |
| `packages/shared/src/privacy.test.ts` | **Done** |  | [`tests/privacy_ports.rs`](tests/privacy_ports.rs) | Ported local/public host, HTTPS upgrade and command matching cases. |
| `packages/shared/src/privacy.ts` | **Done** |  | [`src/privacy/mod.rs`](src/privacy/mod.rs) | Shared scope · Ported HTTPS upgrade and local-host checks, accent choices, scoped command palette metadata and search, and shortcut labels. |
| `packages/shared/src/projects.ts` | **Done** |  | [`src/reports/projects.rs`](src/reports/projects.rs) | Ports project limits summaries and prompts plus report and file artifacts folded to their newest drafts. |
| `packages/shared/src/projectsAndLinks.test.ts` | **Done** | arena.ai agent #6 | [`tests/reports.rs`](tests/reports.rs) · [`tests/privacy_ports.rs`](tests/privacy_ports.rs) · [`tests/sync_model.rs`](tests/sync_model.rs) | Shared scope · Original project prompt, artifact, notification and tab-sync fixtures ported across reports, privacy and sync tests; Terra Code fixtures excluded. Desktop and non-desktop tests pass. |
| `packages/shared/src/qr.ts` | **Done** |  | [`src/page_tools/qr.rs`](src/page_tools/qr.rs) | Uses the Rust QR engine for local UTF-8 byte mode, version and error correction selection, automatic masks, and an SVG path with a quiet zone. |
| `packages/shared/src/questions.test.ts` | **Done** | arena.ai agent #6 | [`tests/reports.rs`](tests/reports.rs) | Shared scope · Original browser question handling and answer fixtures ported; Terra Code cases excluded. Desktop and non-desktop tests pass. |
| `packages/shared/src/questions.ts` | **Done** |  | [`src/reports/questions.rs`](src/reports/questions.rs) | Shared scope · Ports browser assistant question blocks unfinished streams and answer summaries without importing Terra Code. |
| `packages/shared/src/quiz.ts` | **Done** |  | [`src/reports/quiz.rs`](src/reports/quiz.rs) | Ports Leitner scheduling and stable question IDs plus quiz worksheets and Anki CSV. |
| `packages/shared/src/reader.ts` | **Done** |  | [`src/page_tools/reader.rs`](src/page_tools/reader.rs) | Ports reader style options, validation, defaults, and choice labels. |
| `packages/shared/src/readingList.ts` | **Done** |  | [`src/reading_list.rs`](src/reading_list.rs) | The shared helpers preserve reading time estimates, selection priority, and safe digest material formatting. |
| `packages/shared/src/recap.ts` | **Done** |  | [`src/recap.rs`](src/recap.rs) | Ports bounded browsing recap text with local daily and weekly date ranges using the merged upstream implementation. |
| `packages/shared/src/release0100.test.ts` | **In progress** | arena.ai agent #6 | [`tests/privacy_ports.rs`](tests/privacy_ports.rs) | Shared scope · Ported per-site content rules, CSP preservation, DRM status and notification hold cases from this mixed release suite. |
| `packages/shared/src/release046.test.ts` | **In progress** | Dot (rust-snooze) | [`tests/original_release046_settings_backup_fixtures.rs`](tests/original_release046_settings_backup_fixtures.rs) | Shared scope · Synthetic backup defaults and validation cases. |
| `packages/shared/src/release051.test.ts` | **Pending** |  |  |  |
| `packages/shared/src/release052.test.ts` | **In progress** | Dot (rust-snooze) | [`tests/original_release052_rollback_fixtures.rs`](tests/original_release052_rollback_fixtures.rs) | Shared scope · Pure supplied-version fixture; no rollback. |
| `packages/shared/src/release064.test.ts` | **Done** | arena.ai agent #6 | [`tests/release064.rs`](tests/release064.rs) · [`src/units.rs`](src/units.rs) | Original unit, omnibox, tree-fold and tooltip fixtures ported; desktop and non-desktop tests pass. |
| `packages/shared/src/release090.test.ts` | **Pending** |  |  |  |
| `packages/shared/src/release092.test.ts` | **Pending** |  |  | Shared scope |
| `packages/shared/src/release093.test.ts` | **Pending** |  |  | Shared scope |
| `packages/shared/src/release101.test.ts` | **Pending** |  |  |  |
| `packages/shared/src/release102.test.ts` | **In progress** | arena.ai agent #6 | [`tests/privacy_ports.rs`](tests/privacy_ports.rs) · [`tests/release102.rs`](tests/release102.rs) | Shared scope · Autoplay and bookmark shortcut fixtures ported; release-note fixture remains. Terra Code cases excluded; desktop and non-desktop tests pass. |
| `packages/shared/src/release103.test.ts` | **Pending** |  |  | Shared scope |
| `packages/shared/src/release104.test.ts` | **Pending** |  |  | Shared scope |
| `packages/shared/src/report.test.ts` | **In progress** | arena.ai agent #6 | [`tests/reports.rs`](tests/reports.rs) | Exercises report normalization, nested and rich blocks, streaming, escaped HTML exports and editing; some individual original fixtures remain unported. |
| `packages/shared/src/report.ts` | **Done** |  | [`src/reports/report.rs`](src/reports/report.rs) | Ports report block normalization and stream repair HTML and Markdown rendering editing and revision history. |
| `packages/shared/src/report055.test.ts` | **Done** | arena.ai agent #6 | [`tests/reports.rs`](tests/reports.rs) | Original malformed output, live draft, preset, continuation and repair, turn metadata, version, diff, slides and quiz CSV scenarios ported; desktop and non-desktop tests pass. |
| `packages/shared/src/reportDiff.ts` | **Done** |  | [`src/reports/diff.rs`](src/reports/diff.rs) | Ports block sequence diff and change counts with original added and removed ordering. |
| `packages/shared/src/reportPresets.ts` | **Done** |  | [`src/reports/presets.rs`](src/reports/presets.rs) | Ports all 17 built-in report presets and custom templates plus browser and video prompts. |
| `packages/shared/src/reportSlides.ts` | **Done** |  | [`src/reports/slides.rs`](src/reports/slides.rs) | Ports section pagination table splitting stats and speaker-note outline text. |
| `packages/shared/src/reports.ts` | **Done** |  | [`src/reports/diagnostics.rs`](src/reports/diagnostics.rs) | Ports diagnostic payload types and filters stacks to scrub private messages and directory paths. |
| `packages/shared/src/secrets.ts` | **Done** |  | [`src/privacy/secrets.rs`](src/privacy/secrets.rs) | Compared with the original snapshot; preserves all eight secret patterns, placeholder exclusions, added-line tracking, and bounded warnings. |
| `packages/shared/src/settingCommands.ts` | **In progress** | Dot (rust-snooze) | [`src/portable_setting_commands.rs`](src/portable_setting_commands.rs) · [`tests/portable_setting_commands.rs`](tests/portable_setting_commands.rs) | Shared scope · Allowlisted offline labels and patch lookup; no actions. |
| `packages/shared/src/settings.test.ts` | **Pending** |  |  |  |
| `packages/shared/src/settings.ts` | **In progress** | arena.ai agent #6 | [`src/profile.rs`](src/profile.rs), [`src/settings.rs`](src/settings.rs) | Partial profile defaults and persistence; shared zoom choices, web-address checks, performance sleep timing, reply styles and sidebar colors are available as helpers but are not wired into all browser settings. Full settings schema, validation and effects remain. |
| `packages/shared/src/settingsFile.ts` | **In progress** | Dot (rust-snooze) | [`src/settings_backup.rs`](src/settings_backup.rs) · [`tests/settings_backup.rs`](tests/settings_backup.rs) | Versioned local envelope and explicit portable validation only; no profile I/O. First explicit portable subset tested; remaining settings and browser wiring pending. |
| `packages/shared/src/shortcuts.ts` | **In progress** | arena.ai agent #6 | [`src/tab_tools/shortcuts.rs`](src/tab_tools/shortcuts.rs) · [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Original definitions and key validation/remapping/labels, fixed bindings and palette mapping. Native menu and Settings behavior remain to be driven by this table. |
| `packages/shared/src/sidebarSites.ts` | **Done** |  | [`src/sidebar_sites.rs`](src/sidebar_sites.rs) · [`tests/sidebar_sites.rs`](tests/sidebar_sites.rs) | Rail site schema and input validation. Retained Dots port and tests. |
| `packages/shared/src/siteAiTweak.test.ts` | **Done** |  | [`tests/privacy_ports.rs`](tests/privacy_ports.rs) | Ported command matching, safe CSS rejection and stacked undo cases. |
| `packages/shared/src/siteAiTweak.ts` | **Done** |  | [`src/privacy/site_ai_tweak.rs`](src/privacy/site_ai_tweak.rs) | Ported slash command, CSS prompt, response validation and bounded history with undo. |
| `packages/shared/src/siteContent.ts` | **Done** |  | [`src/privacy/site_content.rs`](src/privacy/site_content.rs) | Ported per-site content, autoplay and dark-mode settings, CSP merging, notification quieting and DRM status text. |
| `packages/shared/src/siteFont.ts` | **Done** |  | [`src/site_font.rs`](src/site_font.rs) | Ported the font choices and CSS marker detection and replacement. |
| `packages/shared/src/siteTweaks.test.ts` | **Done** |  | [`tests/site_tweaks.rs`](tests/site_tweaks.rs) | Ported site matching, constraint validation and generated stylesheet cases. |
| `packages/shared/src/siteTweaks.ts` | **Done** |  | [`src/site_tweaks.rs`](src/site_tweaks.rs) | Ported site matching, selector validation and site stylesheet composition. |
| `packages/shared/src/snooze.test.ts` | **Done** | arena.ai agent #6 | [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) · [`tests/snooze.rs`](tests/snooze.rs) | Snooze date cases and both original Brief helper fixtures ported; desktop and non-desktop tests pass. |
| `packages/shared/src/snooze.ts` | **Done** |  | [`src/snooze.rs`](src/snooze.rs) · [`tests/snooze.rs`](tests/snooze.rs) | Snooze choice and label mapping, host normalization, local scheduling, and time-zone tests. Retained Dots port and enabled time helpers in the core build. |
| `packages/shared/src/study.ts` | **In progress** | arena.ai agent #6 | [`src/study.rs`](src/study.rs) · [`tests/study.rs`](tests/study.rs) | Session contracts, calendar splitting, statistics, streaks, labels, validation, distraction aggregation and weekly recap ported. Host tie ordering uses deterministic lexical order instead of locale collation; desktop and non-desktop tests pass. |
| `packages/shared/src/sync.test.ts` | **Done** | Dot (rust-snooze) | [`tests/sync_model.rs`](tests/sync_model.rs) | Original local merge tests only. All original dedicated in-memory sync cases ported and passing. |
| `packages/shared/src/sync.ts` | **In progress** | Dot (rust-snooze) | [`src/sync_model.rs`](src/sync_model.rs) | Shared scope · In-memory wire data and merge only; no transport, secrets, or platform integrations. Local merge verified; settings allowlist and live sync pending. |
| `packages/shared/src/tabs.test.ts` | **Done** |  | [`src/tab_tools/tests.rs`](src/tab_tools/tests.rs) | Original cleanup, result ordering, query matching, split clamp and gap cases. |
| `packages/shared/src/tabs.ts` | **In progress** | arena.ai agent #6 | [`src/tab_tools/tabs.rs`](src/tab_tools/tabs.rs) · [`src/tab_tools/schedule.rs`](src/tab_tools/schedule.rs) | Shared scope · Tab, tree, workspace and routine models plus cleanup, search, split, playback and Markdown helpers. Native desktop model and persisted split compatibility still pending. |
| `packages/shared/src/totp.test.ts` | **Done** |  | [`src/privacy/totp.rs`](src/privacy/totp.rs) | All eight original test cases are represented by Rust tests, including RFC 4226 truncation, Base32, setup/QR parsing, validation, URI round-trip, countdown, and formatting. |
| `packages/shared/src/totp.ts` | **Done** |  | [`src/privacy/totp.rs`](src/privacy/totp.rs) | Compared against the original shared implementation; parsing, normalization, otpauth URI generation, structural validation, counters, countdown, Base32, RFC truncation and formatting are covered by Rust tests. |
| `packages/shared/src/units.ts` | **Done** |  | [`src/units.rs`](src/units.rs) | Original units, aliases, conversions and six-significant-figure output. |
| `packages/shared/src/updates.ts` | **In progress** | Dot (rust-snooze) | [`src/release_selection.rs`](src/release_selection.rs) · [`tests/release_selection.rs`](tests/release_selection.rs) | Shared scope · Local release selection only; no downloads or updater changes. Pure state and release selection tests passed; release data and updater integration pending. |
| `packages/shared/src/url.test.ts` | **Done** |  | [`tests/navigation.rs`](tests/navigation.rs) | All original test cases ported. |
| `packages/shared/src/url.ts` | **Done** |  | [`src/navigation.rs`](src/navigation.rs) | URL resolution, app and script classification, keyword search, display and tracking cleanup. App link confirmation is tracked in apps/desktop/src/main/appLinks.ts. |
| `packages/shared/src/watch.test.ts` | **Done** |  | [`tests/watch.rs`](tests/watch.rs) | Keeps the upstream Rust normalization, text diffs, price targets and history tests. |
| `packages/shared/src/watch.ts` | **Done** |  | [`src/watch.rs`](src/watch.rs) | Merges the upstream shared watch model and text/price differencing with serialized persisted watch state for desktop use. |
| `packages/shared/tsconfig.json` | **Pending** |  |  |  |

## UI primitives and styles

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `packages/ui/package.json` | **Pending** |  |  |  |
| `packages/ui/src/components/Button.tsx` | **In progress** | Dot (rust-site-font) | [`src/ui_button.rs`](src/ui_button.rs) · [`tests/ui_button.rs`](tests/ui_button.rs) | Standalone button markup and style only. Original variants, sizes and escaped accessible button rendering tested; event wiring still pending. |
| `packages/ui/src/components/Chip.tsx` | **In progress** | Dot (rust-site-font) | [`src/ui_chip.rs`](src/ui_chip.rs) · [`tests/ui_chip.rs`](tests/ui_chip.rs) | Escaped local toggle presentation only. Escaped toggle presentation tested; event wiring pending. |
| `packages/ui/src/components/Field.tsx` | **In progress** | Dot (rust-paste) | [`src/ui_field.rs`](src/ui_field.rs) · [`tests/ui_field.rs`](tests/ui_field.rs) | Script-free field presentation and accessible state only. Native controls, events and styling remain unverified. |
| `packages/ui/src/components/IconButton.tsx` | **In progress** | Dot (rust-site-font) | [`src/ui_icon_button.rs`](src/ui_icon_button.rs) · [`tests/ui_icon_button.rs`](tests/ui_icon_button.rs) | Standalone accessible icon-button presentation only. Accessible labels, compact sizing and escaped markup fixtures; native events and tooltip remain separate. |
| `packages/ui/src/components/Menu.tsx` | **In progress** | Dot (rust-site-font) | [`src/ui_menu.rs`](src/ui_menu.rs) · [`tests/ui_menu.rs`](tests/ui_menu.rs) | Passive presentation and keyboard-state logic only; native focus and actions unverified. |
| `packages/ui/src/components/Notice.tsx` | **In progress** | Dot (rust-site-font) | [`src/ui_notice.rs`](src/ui_notice.rs) · [`tests/ui_notice.rs`](tests/ui_notice.rs) | Escaped local note/alert presentation only. Escaped note/alert presentation tested; native use pending. |
| `packages/ui/src/components/Segmented.tsx` | **In progress** | Dot (rust-site-font) | [`src/ui_segmented.rs`](src/ui_segmented.rs) · [`tests/ui_segmented.rs`](tests/ui_segmented.rs) | Standalone segmented control presentation only. Rendering, selected and disabled semantics, styles and escaping verified; interaction and native settings wiring remain. |
| `packages/ui/src/components/Spinner.tsx` | **In progress** | Dot (rust-site-font) | [`src/spinner.rs`](src/spinner.rs) · [`tests/spinner.rs`](tests/spinner.rs) | Local status spinner presentation only. Status and reduced-motion presentation tested; native widget adoption pending. |
| `packages/ui/src/components/Tooltip.tsx` | **In progress** | Dot (rust-site-font) | [`src/ui_tooltip.rs`](src/ui_tooltip.rs) · [`tests/ui_tooltip.rs`](tests/ui_tooltip.rs) | Pure visibility timing and escaped bubble markup only. Native focus, hover and placement remain unverified. |
| `packages/ui/src/content.css` | **In progress** | Dot (rust-paste) | [`assets/ui/content.css`](assets/ui/content.css) · [`tests/ui_content_style_parity.rs`](tests/ui_content_style_parity.rs) | Existing stylesheet is read-only; test prose, citations and tooltip tokens. |
| `packages/ui/src/cx.ts` | **In progress** | Dot (rust-feature-integration) | [`src/ui_class_names.rs`](src/ui_class_names.rs) · [`tests/ui_class_names.rs`](tests/ui_class_names.rs) | Typed class name composition used by UI callers only. General JavaScript coercion is excluded. |
| `packages/ui/src/index.ts` | **Pending** |  |  |  |
| `packages/ui/src/native-theme.ts` | **Done** |  | [`src/native_theme.rs`](src/native_theme.rs) | Exact light and dark colors feed the Rust desktop shell. |
| `packages/ui/src/theme.css` | **In progress** | Dot (rust-paste) | [`assets/ui/theme.css`](assets/ui/theme.css) · [`tests/ui_theme_style_parity.rs`](tests/ui_theme_style_parity.rs) | Existing stylesheet is read-only; test token aliases and reduced motion. |
| `packages/ui/src/tokens.css` | **In progress** | arena.ai agent #6 | [`assets/tokens.css`](assets/tokens.css) | Original design values and Fontsource Geist/Geist Mono subsets are embedded offline in Rust pages. The remaining interface ports still need visual checks. |
| `packages/ui/tsconfig.json` | **Pending** |  |  |  |

## Hosted assistant service

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `server/.gitignore` | **Pending** |  |  |  |
| `server/README.md` | **Pending** |  |  |  |
| `server/deno.json` | **Pending** |  |  |  |
| `server/deno.lock` | **Pending** |  |  |  |
| `server/main.ts` | **In progress** | arena.ai agent #6 | [`src/hosted_ai/main.rs`](src/hosted_ai/main.rs) | Provides an executable entry point and HTTP listener with in-memory accounting; Deno KV configuration remains pending. |
| `server/package-lock.json` | **Pending** |  |  |  |
| `server/package.json` | **Pending** |  |  |  |
| `server/src/app.ts` | **Done** |  | [`src/hosted_ai/app.rs`](src/hosted_ai/app.rs) | Serves hosted chat, health, discovery and opt-in diagnostics with bounded bodies and SSE streams. |
| `server/src/app_test.ts` | **Done** | arena.ai agent #6 | [`tests/hosted_ai.rs`](tests/hosted_ai.rs) | Original HTTP, streaming, validation, report, proxy and rate-limit scenarios covered by integration and limiter tests; desktop and non-desktop suites pass. Distributed storage and Worker behavior are tracked separately. |
| `server/src/config.ts` | **Done** |  | [`src/hosted_ai/config.rs`](src/hosted_ai/config.rs) | Rust environment configuration retains hosted API default limits. |
| `server/src/deno_kv.ts` | **Pending** |  |  |  |
| `server/src/limits.ts` | **In progress** | arena.ai agent #6 | [`src/hosted_ai/limits.rs`](src/hosted_ai/limits.rs) | Provides time-window and per-IP token/concurrency limits with private IPv6 prefixes and cancellation accounting. Distributed counters remain pending. |
| `server/src/routes.ts` | **Done** |  | [`src/hosted_ai/routes.rs`](src/hosted_ai/routes.rs) | Loads numbered secrets and route settings with weighted selection and fallback order. |
| `server/src/routes_test.ts` | **Done** |  | [`tests/hosted_ai.rs`](tests/hosted_ai.rs) | Tests verify numbered routes, validation and weights, failover before output, and outgoing route model, authorization and reasoning. |
| `server/src/upstream.ts` | **Done** |  | [`src/hosted_ai/upstream.rs`](src/hosted_ai/upstream.rs) | Reuses the Anthropic and OpenAI REST clients with per-route effort overrides and retries before sending output. |
| `server/test/worker.test.mjs` | **In progress** | arena.ai agent #6 | [`tests/hosted_ai.rs`](tests/hosted_ai.rs) | Rust HTTP fixtures cover shared hosted API responses; Cloudflare worker execution and the Durable Object are pending. |
| `server/tsconfig.json` | **Pending** |  |  |  |
| `server/worker.ts` | **Pending** |  |  |  |
| `server/wrangler.toml` | **Pending** |  |  |  |

## Assets

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `assets/geist-latin.woff2` | **Done** |  | [`assets/geist-latin.woff2`](assets/geist-latin.woff2) | The Rust internal pages use the original font. |

## CI, workspace and root files

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `.github/workflows/ci.yml` | **In progress** | arena.ai agent #6 | [`README.md`](README.md#rust-rewrite) | The Electron workflow lives on original. Add automatic Rust builds after the rewrite reaches parity. |
| `.github/workflows/macos.yml` | **Pending** |  |  |  |
| `.github/workflows/release.yml` | **Pending** |  |  | Shared scope |
| `.gitignore` | **Done** |  | [`.gitignore`](.gitignore) | Added Cargo build output to the ignore rules. |
| `LICENSE` | **Done** |  | [`LICENSE`](LICENSE) | Original license retained. |
| `README.md` | **In progress** | arena.ai agent #6 | [`README.md`](README.md#rust-rewrite) | Shared scope · Rust build, CI and experimental hosted service documented; the full browser and release instructions are pending. |
| `package.json` | **Pending** |  |  |  |
| `playwright.config.ts` | **Pending** |  |  |  |
| `pnpm-lock.yaml` | **Pending** |  |  |  |
| `pnpm-workspace.yaml` | **Pending** |  |  |  |
| `tsconfig.base.json` | **Pending** |  |  |  |
| `vitest.config.ts` | **Pending** |  |  |  |

## Reference-only files

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `.npmrc` | **Reference only** |  |  |
| `CONTEXT.md` | **Reference only** |  |  |
| `PLS_FIX_OR_ELSE.md` | **Reference only** |  |  |
| `Plan.md` | **Reference only** |  |  |
| `SUGGESTIONS.md` | **Reference only** |  |  |
| `TESTING.md` | **Reference only** |  |  |
| `assets/land.js` | **Reference only** |  |  |
| `assets/shots/ai.webp` | **Reference only** |  |  |
| `assets/shots/briefs.webp` | **Reference only** |  |  |
| `assets/shots/sidebar.webp` | **Reference only** |  |  |
| `assets/shots/vault.webp` | **Reference only** |  |  |
| `assets/shots/world.webp` | **Reference only** |  |  |
| `docs/auto-update.md` | **Reference only** |  |  |
| `docs/index.html` | **Reference only** |  |  |
| `index.html` | **Reference only** |  |  |

## Excluded VPN files

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `apps/desktop/scripts/fetch-xray.mjs` | **Excluded** |  |  |
| `apps/desktop/scripts/require-xray.cjs` | **Excluded** |  |  |
| `apps/desktop/src/main/systemProxy.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/tun.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/tun.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/vpn.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/vpn.ts` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/VpnInstall.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/pages/VpnPage.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/shared/AiNetworkHelp.tsx` | **Excluded** |  |  |
| `assets/shots/vpn.webp` | **Excluded** |  |  |
| `e2e/maintenance.spec.ts` | **Excluded** |  |  |
| `e2e/vpnRemove.spec.ts` | **Excluded** |  |  |
| `e2e/xray.spec.ts` | **Excluded** |  |  |
| `packages/shared/src/vpn.test.ts` | **Excluded** |  |  |
| `packages/shared/src/vpn.ts` | **Excluded** |  |  |

## Excluded Terra Code files

| Original file | Status | Claimed by | Rust destination | Notes |
| --- | --- | --- | --- | --- |
| `apps/desktop/scripts/build-cloud-runner.mjs` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coder.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coder.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderAutomations.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderBrowser.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderCloud.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderConnect.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderDirs.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderDoctor.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderGit.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderGithub.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderGithubProject.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderHelpers.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderIpc.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderJobs.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderLsp.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderMcp.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderMcpAuth.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderPlugins.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderProject.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderRound.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderRound3.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderServer.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderServer.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderSetup.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderShip.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderStages.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderStatusLine.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderStorage.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderStorage.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderTerminal.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderTools.test.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderTools.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/ai/coderTrust.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/cloud/runner.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/codeArgs.ts` | **Excluded** |  |  |
| `apps/desktop/src/main/headless.ts` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/AutomationsSettings.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/CloudCard.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/CodePalette.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/CodeParts.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/CodeSessions.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/CodeWorkspace.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/Composer.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/FilesTab.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/GitBar.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/GithubSettings.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/PanelExtras.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/PanelSettings.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/ProjectStart.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/SessionPanel.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/SessionsBoard.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/TerminalDrawer.tsx` | **Excluded** |  |  |
| `apps/desktop/src/renderer/src/internal/code/codeState.ts` | **Excluded** |  |  |
| `assets/shots/code.webp` | **Excluded** |  |  |
| `e2e/fixtures/mcp/server.mjs` | **Excluded** |  |  |
| `e2e/release049.spec.ts` | **Excluded** |  |  |
| `e2e/terraCode.spec.ts` | **Excluded** |  |  |
| `e2e/terraConnect.spec.ts` | **Excluded** |  |  |
| `e2e/terraRound3.spec.ts` | **Excluded** |  |  |
| `packages/ai/src/coder.test.ts` | **Excluded** |  |  |
| `packages/ai/src/coder.ts` | **Excluded** |  |  |
| `packages/ai/src/coderConnect.test.ts` | **Excluded** |  |  |
| `packages/shared/src/coder.ts` | **Excluded** |  |  |
| `packages/shared/src/diffHunks.test.ts` | **Excluded** |  |  |
| `packages/shared/src/diffHunks.ts` | **Excluded** |  |  |
| `packages/shared/src/githubLink.ts` | **Excluded** |  |  |
| `packages/shared/src/terminalLinks.ts` | **Excluded** |  |  |
| `packages/shared/src/testRun.test.ts` | **Excluded** |  |  |
| `packages/shared/src/testRun.ts` | **Excluded** |  |  |
| `packages/shared/src/messageSearch.test.ts` | **Excluded** |  |  |
| `packages/shared/src/messageSearch.ts` | **Excluded** |  |  |
