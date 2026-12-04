# Exact-head desktop result — d4a618c

Source: `d4a618c1106aa97cef342aaa2a63a66d5b2c0ba6` (not the later handoff/documentation commit).

- Run: https://github.com/Chibbit-99/scBrowser-in-rust/actions/runs/47283852037
- Job: https://github.com/Chibbit-99/scBrowser-in-rust/actions/runs/47283852037/job/144875651314
- Final job conclusion: **failure** (scenario assertions, not a dynamic-loader failure).
- Lint and non-desktop tests at this same head: **passed**; receipts are in README.md.

## Did the runtime-path fix work?

**Yes, for the tested environment.** The `Run desktop-enabled tests` step completed successfully after building with `--no-run`, locating `libcef.so`, and exporting `LD_LIBRARY_PATH`. This includes the native binary unit-test executable that had failed to load the library at `1e5c7fc`. The job then launched Xvfb smoke and completed all 22 selected native tests. There was no recurrence of that loader error.

This is not evidence for a separately exercised cold-cache configuration, another OS, or the adapted standalone workflow patch. The adapted patch retains the same build/discovery/export behavior and was application-checked, not independently run.

Commands in the successful desktop-enabled step:

```sh
cargo test --locked --features desktop --no-run
# Discover libcef.so under CEF_PATH; export its directory in LD_LIBRARY_PATH.
cargo test --locked --features desktop
```

## Exactly which native scenarios ran?

The smoke command was:

```sh
xvfb-run -a -s '-screen 0 1280x1024x24 -nolisten tcp' \
  cargo test --locked --features desktop --test desktop_smoke -- \
  --ignored --test-threads=1 --nocapture
```

Completed result:

```text
FAILED. 20 passed; 2 failed; 0 ignored; 0 measured; 1 filtered out;
finished in 114.32s
```

The table is the exact 22-test ignored-test inventory at the pinned source, reconciled with the completed test count and failure list in the job annotations. It is not a claim to possess separate success-log excerpts for each passing test. Listed alphabetically:

| Scenario (exact Rust test name) | Result |
|---|---|
| `diagnostic_state_tracks_native_crash_and_clean_shutdown` | Passed |
| `find_bar_matches_counts_case_focus_and_cross_tab_page_text` | Passed |
| `native_bookmark_all_tabs_groups_only_new_distinct_web_pages_and_survives_restart` | Passed |
| `native_complete_html_save_writes_captured_stylesheet_beside_rendered_html` | **Failed** |
| `native_download_persists_matches_the_repository_and_clear_keeps_the_file` | Passed |
| `native_element_picker_is_isolated_cancelable_and_persists_the_selected_part` | Passed |
| `native_media_callbacks_use_persisted_profile_decisions` | Passed |
| `native_mhtml_save_contains_the_rendered_page_and_its_subresources` | Passed |
| `native_normal_window_geometry_is_saved_and_restored` | Passed |
| `native_notifications_hold_report_update_policy_and_detach_closed_tabs` | **Failed** |
| `native_permission_prompts_can_be_answered_revoked_live_and_cancelled_on_close` | Passed |
| `native_screenshot_shortcut_cancels_or_saves_a_rendered_png` | Passed |
| `native_shortcut_overrides_disable_old_bindings_and_cycle_in_frozen_recent_order` | Passed |
| `native_shortcut_recorder_suppresses_actions_and_persists_a_new_binding` | Passed |
| `native_sidebar_blocked_navigation_retires_the_panel_and_opens_an_explanation_tab` | Passed |
| `native_sidebar_resize_and_fullscreen_keep_the_cached_panel_without_reloading` | Passed |
| `native_site_css_imports_and_updates_preserve_the_page_inline_style_policy` | Passed |
| `native_snooze_wakes_overdue_tabs_on_startup_and_site_tabs_after_restart` | Passed |
| `native_startup_imports_a_legacy_database_and_uses_its_settings_and_session` | Passed |
| `native_watch_picker_cancels_and_persists_a_selection_without_hiding_it` | Passed |
| `navigates_tabs_bookmarks_private_windows_and_session_restore` | Passed |
| `reader_mode_and_file_preview_disposable_fixtures` | Passed |

The one test filtered out **from the `--ignored` smoke invocation** was `mhtml_assertions_decode_stylesheet_and_html_transfer_encodings`. It is a normal, non-ignored portable MIME assertion and ran in the preceding successful desktop-enabled suite; it was not an omitted native scenario.

## Failure boundaries — do not overstate coverage

### Complete HTML

`native_complete_html_save_writes_captured_stylesheet_beside_rendered_html` reached and passed:

- Native Save chooser and `.html` selection.
- Capture/write-success trace.
- Rendered HTML text in the destination.
- Sibling local resources directory and captured CSS bytes containing `rgb(12, 34, 56)`.
- HTML link to the local stylesheet and removal of the original remote stylesheet URL.

It then attempted to open the saved `file:` URL and failed the expected offline computed-style title assertion:

```text
browser window did not show Complete HTML offline;
actual title: Archive snapshot fixture — scTerra
```

The evidence does not isolate whether navigation, script execution, or the offline style check caused this. Offline rendering and the later clean-shutdown assertion are **not verified**. The portable bundle writer's seven tests passed independently of this native scenario in the aggregate portable suite; do not promote full save-page parity from that fact.

### Notifications

`native_notifications_hold_report_update_policy_and_detach_closed_tabs` reached and passed these sequential assertions before its first Settings assertion:

- Initial held policy applied.
- Held constructor stand-in and inbox entry (`count=1 held=true`).
- Menu/read state (`count=1 unread=0 detached=0`).
- Do not disturb disabled and persisted while the existing page remained open.
- Shown constructor behavior and second report (`count=2 held=false`).
- A second window saw the shared inbox (`count=2 unread=0 detached=0`).

It then attempted to open a Settings tab and failed:

```text
browser window did not show Settings;
actual title: Notification shown — scTerra
```

The first Settings assertion failed: source-tab closure, `detached=2`, inbox clear, and clean shutdown assertions **were not reached**. The cause of the Settings transition failure is not isolated by this run. Worker-global interception, focus-dependent policy and eager pre-page-script interception also remain unverified/incomplete.

## Migration and PR disposition

- PR #26 remains **draft**; it is not to be merged as an aggregate migration unit.
- No parity row is promoted by this handoff. Unverified rows remain **In progress**.
- Symul does not need to wait for the two native failures. The workflow-only runtime patch and portable filename/core patches in this directory are independently selectable, with target dependencies and retest commands in README.md.
- This receipt and the handoff packaging change documentation/artifacts only, not feature or workflow behavior.
