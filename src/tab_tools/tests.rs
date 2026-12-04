use super::{
    focus_timer::{FocusEvent, FocusTimer},
    memory_saver::{MemoryInfo, check, is_short_of_memory},
    schedule::WorkspaceSchedule,
    snooze::SnoozedTabs,
    tabs::{
        CleanupInput, DAY_MS, SPLIT_GAP, STALE_TAB_DAYS, TabSearchRow, clamp_split_ratio,
        match_tabs, split_left_width, suggest_cleanup,
    },
};
use crate::snooze::{SnoozeChoice, SnoozedTab, snooze_until_in};
use jiff::Zoned;

const NOW: i64 = 100 * DAY_MS;

fn zoned(day: u32, hour: u32, minute: u32) -> Zoned {
    format!("2026-11-{day:02}T{hour:02}:{minute:02}:00+11:00[Australia/Sydney]")
        .parse()
        .unwrap()
}

fn cleanup_tab(id: u64, url: &str, days_ago: i64) -> CleanupInput {
    CleanupInput {
        id,
        url: url.into(),
        title: format!("Tab {id}"),
        last_active_at: NOW - days_ago * DAY_MS,
    }
}

#[test]
fn cleanup_offers_older_copies_and_keeps_the_active_tab() {
    let tabs = [
        cleanup_tab(1, "https://a.example/", 2),
        cleanup_tab(2, "https://a.example/", 1),
        cleanup_tab(3, "https://b.example/", 0),
    ];
    let rows = suggest_cleanup(&tabs, Some(3), NOW);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, 1);
    assert_eq!(rows[0].reason, "Open twice");
    assert_eq!(suggest_cleanup(&tabs, Some(1), NOW)[0].id, 2);
}

#[test]
fn cleanup_only_offers_stale_background_tabs() {
    let tabs = [
        cleanup_tab(1, "https://a.example/", STALE_TAB_DAYS + 3),
        cleanup_tab(2, "https://b.example/", STALE_TAB_DAYS - 1),
        cleanup_tab(3, "https://c.example/", 30),
    ];
    let rows = suggest_cleanup(&tabs, Some(3), NOW);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, 1);
    assert_eq!(rows[0].reason, "Not opened for 10 days");
}

#[test]
fn search_orders_by_recency_and_checks_all_terms() {
    let row = |id, title: &str, url: &str, last_active_at, workspace: Option<&str>| TabSearchRow {
        id,
        title: title.into(),
        url: url.into(),
        workspace_name: workspace.map(str::to_owned),
        last_active_at,
        ..TabSearchRow::default()
    };
    let rows = [
        row(1, "Mail inbox", "https://mail.example/", 10, None),
        row(2, "Team notes", "https://docs.example/", 30, None),
        row(3, "Recipes", "https://food.example/", 20, Some("Home")),
    ];
    let ids = |query| {
        match_tabs(query, &rows)
            .into_iter()
            .map(|row| row.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(""), [2, 3, 1]);
    assert_eq!(ids("mail inbox"), [1]);
    assert_eq!(ids("docs.example"), [2]);
    assert_eq!(ids("home"), [3]);
    assert!(ids("mail notes").is_empty());
}

#[test]
fn tab_search_and_link_titles_use_ecmascript_whitespace() {
    use super::tabs::{PutAwayKind, PutAwayTab, links_markdown, match_put_away};

    let tab = TabSearchRow {
        id: 1,
        title: "Alpha Beta".into(),
        ..TabSearchRow::default()
    };
    assert_eq!(
        match_tabs("Alpha\u{feff}Beta", std::slice::from_ref(&tab)).len(),
        1
    );
    assert!(match_tabs("Alpha\u{85}Beta", &[tab]).is_empty());
    let away = PutAwayTab {
        key: "1".into(),
        kind: PutAwayKind::Closed,
        title: "Alpha Beta".into(),
        url: "https://example.test".into(),
    };
    assert_eq!(
        match_put_away("Alpha\u{feff}Beta", std::slice::from_ref(&away)).len(),
        1
    );
    assert!(match_put_away("\u{feff}", &[away]).is_empty());
    assert_eq!(
        links_markdown(&[
            ("\u{feff}one\u{feff}two\u{85}three", "https://example.test/"),
            ("x", "https://other.test/")
        ]),
        "- [one two\u{85}three](https://example.test/)\n- [x](https://other.test/)"
    );
}

#[test]
fn split_limits_and_gap_match_the_original() {
    assert_eq!(clamp_split_ratio(0.0), 0.2);
    assert_eq!(clamp_split_ratio(1.0), 0.8);
    assert_eq!(clamp_split_ratio(0.4), 0.4);
    assert_eq!(split_left_width(1000 + SPLIT_GAP, 0.25), 250);
}

#[test]
fn split_ratios_accept_original_objects_and_migrate_legacy_sequences() {
    use super::tabs::{SPLIT_PAIRS_KEPT, SplitRatios};

    let original = r#"{"docs.example app.example":0.3,"old.example x.example":0.4}"#;
    let mut ratios: SplitRatios = serde_json::from_str(original).unwrap();
    assert_eq!(ratios.get("docs.example", "app.example"), Some(0.3));
    assert!((ratios.get("app.example", "docs.example").unwrap() - 0.7).abs() < 1e-12);
    assert_eq!(serde_json::to_string(&ratios).unwrap(), original);
    ratios.insert("app.example", "docs.example", 0.6);
    assert_eq!(
        serde_json::to_string(&ratios).unwrap(),
        r#"{"old.example x.example":0.4,"app.example docs.example":0.6}"#
    );
    for i in 0..80 {
        ratios.insert(&format!("s{i}.example"), "x.example", 0.4);
    }
    let stored = serde_json::to_value(&ratios).unwrap();
    assert_eq!(stored.as_object().unwrap().len(), SPLIT_PAIRS_KEPT);
    assert_eq!(ratios.get("s19.example", "x.example"), None);
    assert_eq!(ratios.get("s20.example", "x.example"), Some(0.4));
    let legacy = r#"[["a b",0.1],["c d",0.9]]"#;
    let legacy: SplitRatios = serde_json::from_str(legacy).unwrap();
    assert_eq!(legacy.get("a", "b"), Some(0.2));
    assert_eq!(legacy.get("c", "d"), Some(0.8));
    assert_eq!(
        serde_json::to_string(&legacy).unwrap(),
        r#"{"a b":0.1,"c d":0.9}"#
    );
    let mut malformed: SplitRatios =
        serde_json::from_str(r#"{"a b":"bad","b a":0.3,"untouched pair":null}"#).unwrap();
    assert!((malformed.get("a", "b").unwrap() - 0.7).abs() < 1e-12);
    malformed.insert("c", "d", 0.4);
    assert_eq!(
        serde_json::to_string(&malformed).unwrap(),
        r#"{"a b":"bad","b a":0.3,"untouched pair":null,"c d":0.4}"#
    );
}

#[test]
fn raw_workspace_schedule_validation_matches_javascript_numbers_and_time_rules() {
    use super::schedule::is_workspace_schedule_input;
    use serde_json::json;

    assert!(is_workspace_schedule_input(
        &json!({"days":[], "from":"09:00", "to":"17:00"})
    ));
    assert!(is_workspace_schedule_input(
        &json!({"days":[0, 1.0, 1], "from":"22:00", "to":"02:00"})
    ));
    for invalid in [
        json!({"days":[1.5], "from":"09:00", "to":"17:00"}),
        json!({"days":[7], "from":"09:00", "to":"17:00"}),
        json!({"days":[1], "from":"9:00", "to":"17:00"}),
        json!({"days":[1], "from":"09:00", "to":"09:00"}),
        json!({"days":[1], "from":"09:00", "to":null}),
    ] {
        assert!(!is_workspace_schedule_input(&invalid), "{invalid}");
    }
}

#[test]
fn workspace_hours_apply_on_the_days_they_start() {
    let work = WorkspaceSchedule::default();
    assert!(work.covers(&zoned(13, 9, 0)));
    assert!(work.covers(&zoned(13, 16, 59)));
    assert!(!work.covers(&zoned(13, 17, 0)));
    assert!(!work.covers(&zoned(14, 10, 0)));
    let night = WorkspaceSchedule {
        days: vec![5],
        from: "22:00".into(),
        to: "02:00".into(),
    };
    assert!(night.covers(&zoned(13, 23, 0)));
    assert!(night.covers(&zoned(14, 1, 0)));
    assert!(!night.covers(&zoned(14, 3, 0)));
    assert!(!night.covers(&zoned(12, 23, 0)));
    assert!(work.is_valid());
    assert_eq!(work.label(), "Mon–Fri, 09:00–17:00");
    assert!(
        !WorkspaceSchedule {
            from: "9:00".into(),
            ..work.clone()
        }
        .is_valid()
    );
    assert!(
        !WorkspaceSchedule {
            to: "09:00".into(),
            ..work.clone()
        }
        .is_valid()
    );
    assert_eq!(
        WorkspaceSchedule {
            days: vec![6, 0],
            ..work
        }
        .label(),
        "Weekends, 09:00–17:00"
    );
}

#[test]
fn snooze_uses_local_time_and_next_monday_moves_forward() {
    let now = zoned(11, 12, 0);
    let snooze_until = |choice, time: &Zoned| {
        snooze_until_in(choice, time.timestamp().as_millisecond(), time.time_zone())
    };
    let ms = |day, hour| zoned(day, hour, 0).timestamp().as_millisecond();
    assert_eq!(snooze_until(SnoozeChoice::Hour, &now), Some(ms(11, 13)));
    assert_eq!(snooze_until(SnoozeChoice::Evening, &now), Some(ms(11, 18)));
    assert_eq!(snooze_until(SnoozeChoice::Tomorrow, &now), Some(ms(12, 9)));
    assert_eq!(snooze_until(SnoozeChoice::Week, &now), Some(ms(16, 9)));
    assert_eq!(snooze_until(SnoozeChoice::Evening, &zoned(11, 21, 0)), None);
    assert_eq!(
        snooze_until(SnoozeChoice::Week, &zoned(16, 8, 0)),
        Some(ms(23, 9))
    );
}

#[test]
fn snooze_retries_without_a_window_and_wakes_oldest_first() {
    let mut store = SnoozedTabs::default();
    for (id, wake_at) in [("later", 9000), ("soon", 2000), ("earliest", 1000)] {
        store
            .add(SnoozedTab {
                id: id.into(),
                url: format!("https://{id}.example/"),
                title: id.into(),
                container: Some("work".into()),
                snoozed_at: 0,
                wake_at,
                wake_host: None,
                group: None,
            })
            .unwrap();
    }
    assert_eq!(store.tick(2500, |_| false), 0);
    assert_eq!(store.list().len(), 3);
    let mut woken = vec![];
    assert_eq!(
        store.tick(2500, |tab| {
            woken.push(tab.id.clone());
            true
        }),
        2
    );
    assert_eq!(woken, ["earliest", "soon"]);
    assert_eq!(store.list()[0].id, "later");
}

#[test]
fn snooze_limits_titles_and_host_wake() {
    use crate::snooze::MAX_SNOOZED;
    let mut store = SnoozedTabs::default();
    // Titles are cut to 300 UTF-16 units without splitting a pair.
    let long = "a".repeat(400);
    store
        .add(SnoozedTab {
            id: "long".into(),
            url: "https://example.test/".into(),
            title: long,
            container: None,
            snoozed_at: 0,
            wake_at: 9_000,
            wake_host: Some("example.test".into()),
            group: None,
        })
        .unwrap();
    assert_eq!(store.list()[0].title.encode_utf16().count(), 300);
    // Host wake matches the site without www. and stops when wake fails.
    let mut waiting = SnoozedTabs::default();
    waiting
        .add(SnoozedTab {
            id: "a".into(),
            url: "https://example.test/a".into(),
            title: "A".into(),
            container: None,
            snoozed_at: 0,
            wake_at: 9_000,
            wake_host: Some("example.test".into()),
            group: None,
        })
        .unwrap();
    assert_eq!(waiting.visited("about:blank", |_| true), 0);
    assert_eq!(waiting.visited("sc://newtab/", |_| true), 0);
    assert_eq!(waiting.visited("https://www.example.test/b", |_| false), 0);
    assert_eq!(waiting.list().len(), 1);
    assert_eq!(waiting.visited("https://www.example.test/b", |_| true), 1);
    assert!(waiting.list().is_empty());
    // The store holds at most MAX_SNOOZED tabs.
    let mut full = SnoozedTabs::default();
    for i in 0..MAX_SNOOZED {
        full.add(SnoozedTab {
            id: format!("t{i}"),
            url: "https://example.test/".into(),
            title: "T".into(),
            container: None,
            snoozed_at: 0,
            wake_at: 9_000,
            wake_host: None,
            group: None,
        })
        .unwrap();
    }
    assert!(
        full.add(SnoozedTab {
            id: "overflow".into(),
            url: "https://example.test/".into(),
            title: "T".into(),
            container: None,
            snoozed_at: 0,
            wake_at: 9_000,
            wake_host: None,
            group: None,
        })
        .is_err()
    );
    assert_eq!(full.take("t0").unwrap().id, "t0");
    assert!(full.take("missing").is_none());
}

#[test]
fn focus_reconciles_timed_end_and_manual_stop() {
    let mut timer = FocusTimer {
        focus_mode: true,
        focus_until: 100,
        ..FocusTimer::default()
    };
    assert_eq!(timer.tick(99), None);
    assert_eq!(timer.next_delay(99), Some(1));
    assert_eq!(timer.tick(100), Some(FocusEvent::Ended));
    assert_eq!(timer.next_delay(100), None);
    assert_eq!(timer.focus_until, 0);
    let mut timer = FocusTimer {
        focus_until: 100,
        ..FocusTimer::default()
    };
    assert_eq!(timer.tick(50), None);
    assert_eq!(timer.focus_until, 0);
}

#[test]
fn focus_study_moves_through_break_and_completion() {
    let mut timer = FocusTimer::study_session(1, 2);
    assert_eq!(timer.study_round, 1);
    let first_end = timer.focus_until;
    assert_eq!(
        timer.tick(first_end),
        Some(FocusEvent::Break {
            round: 1,
            rounds: 2
        })
    );
    assert_eq!(timer.next_delay(first_end), Some(300_000));
    let break_end = timer.focus_break_until;
    assert_eq!(
        timer.tick(break_end),
        Some(FocusEvent::Round {
            round: 2,
            rounds: 2
        })
    );
    assert_eq!(
        timer.tick(timer.focus_until),
        Some(FocusEvent::Done { rounds: 2 })
    );
    assert!(!timer.focus_mode);
    assert_eq!(timer.study_round, 0);
    let mut cancelled = FocusTimer::study_session(1, 2);
    cancelled.focus_mode = false;
    assert_eq!(cancelled.tick(50), None);
    assert_eq!(cancelled.study_round, 0);
    assert_eq!(cancelled.focus_until, 0);
}

#[test]
fn memory_pressure_matches_absolute_and_relative_thresholds() {
    let mb = |total: u64, free: u64| MemoryInfo {
        total_kb: total * 1024,
        free_kb: free * 1024,
    };
    assert!(is_short_of_memory(mb(16_384, 1024)));
    assert!(is_short_of_memory(mb(4096, 600)));
    assert!(!is_short_of_memory(mb(16_384, 6144)));
    assert!(!is_short_of_memory(mb(0, 0)));
    assert_eq!(
        check(false, || panic!("disabled check read memory"), |_, _| 0),
        0
    );
    assert_eq!(
        check(
            true,
            || Some(mb(4096, 600)),
            |count, idle| {
                assert_eq!(idle, 60_000);
                count
            }
        ),
        2
    );
}

#[test]
fn tooltip_and_overlay_bounds_leave_unrelated_tab_regions_clickable() {
    use super::{
        overlay::{Layer, Tooltip, overlay_bounds, popup_region, tooltip_box},
        tabs::PageRect,
    };
    let anchor = PageRect {
        x: 100,
        y: 6,
        width: 32,
        height: 32,
    };
    let bubble = tooltip_box(&Tooltip {
        anchor,
        label: "Back",
        shortcut: None,
        detail: None,
        beside_anchor: false,
        wrap: false,
        image: false,
    });
    assert!(bubble.y >= anchor.y + anchor.height);
    assert!(bubble.height <= 28);
    assert!(bubble.width < 80);
    let toast = popup_region(
        Layer::Toast,
        PageRect {
            x: 900,
            y: 600,
            ..PageRect::default()
        },
    );
    assert_eq!(
        overlay_bounds(&[(Layer::Tooltip, bubble), (Layer::Toast, toast)]),
        Some(toast)
    );
    assert_eq!(overlay_bounds(&[]), None);
}

#[test]
fn link_preview_and_downloads_use_their_original_footprints() {
    use super::{
        overlay::{
            DOWNLOADS_FOOTER, DOWNLOADS_HEADER, DOWNLOADS_MAX_ROWS, DOWNLOADS_ROW, DOWNLOADS_WIDTH,
            LINK_PREVIEW_HEADER, LINK_PREVIEW_MAX_WIDTH, Layer, downloads_popup_height,
            link_preview_layout, popup_region,
        },
        tabs::PageRect,
    };
    let page = PageRect {
        x: 240,
        y: 80,
        width: 1200,
        height: 800,
    };
    let (card, view) = link_preview_layout(page);
    assert_eq!(card.x - page.x, page.x + page.width - (card.x + card.width));
    assert!(card.width <= LINK_PREVIEW_MAX_WIDTH);
    assert_eq!(view.y, card.y + LINK_PREVIEW_HEADER);
    assert_eq!(view.height, card.height - LINK_PREVIEW_HEADER);
    let (card, _) = link_preview_layout(PageRect {
        width: 500,
        height: 600,
        ..PageRect::default()
    });
    assert_eq!((card.x, card.width), (12, 476));
    assert_eq!(popup_region(Layer::LinkPreview, page), page);
    let fixed = DOWNLOADS_HEADER + DOWNLOADS_FOOTER;
    assert!(downloads_popup_height(0) > fixed);
    assert_eq!(downloads_popup_height(1), fixed + DOWNLOADS_ROW + 8);
    assert_eq!(
        downloads_popup_height(9),
        fixed + DOWNLOADS_MAX_ROWS * DOWNLOADS_ROW + 8
    );
    assert_eq!(
        popup_region(
            Layer::Downloads,
            PageRect {
                x: 900,
                y: 48,
                width: 0,
                height: downloads_popup_height(1)
            }
        ),
        PageRect {
            x: 888,
            y: 36,
            width: DOWNLOADS_WIDTH + 24,
            height: downloads_popup_height(1) + 24
        },
    );
}

#[test]
fn shortcut_overrides_move_key_ownership_and_preserve_fixed_combos() {
    use super::shortcuts::{
        KeyEvent, ShortcutOverrides, combo_from_key, is_fixed_combo, palette_shortcut,
        shortcut_using, valid_overrides,
    };
    let overrides = ShortcutOverrides::from([("bookmarks".into(), vec!["Ctrl+J".into()])]);
    assert!(valid_overrides(&overrides));
    assert_eq!(
        shortcut_using("Ctrl+J", &overrides, None),
        Some("bookmarks")
    );
    assert_eq!(shortcut_using("Ctrl+Shift+O", &overrides, None), None);
    assert_eq!(palette_shortcut("go-home"), Some("home"));
    assert!(is_fixed_combo("Ctrl+Alt+2"));
    assert!(!is_fixed_combo("Ctrl+Alt+0"));
    let event = KeyEvent {
        key: ">",
        code: "Period",
        ctrl: false,
        alt: false,
        shift: true,
        meta: true,
    };
    assert_eq!(
        combo_from_key(&event, true).as_deref(),
        Some("Ctrl+Shift+.")
    );
}

#[test]
fn archive_replaces_an_older_entry_with_the_same_address() {
    use super::archive::ArchivedTabs;
    use crate::archive::ArchivedTab;
    let mut archive = ArchivedTabs::default();
    for id in ["old", "new"] {
        archive.add(vec![ArchivedTab {
            id: id.into(),
            url: "https://example.com/".into(),
            title: "Example".into(),
            container: None,
            archived_at: 1,
            last_active_at: 0,
            by_hand: true,
        }]);
    }
    assert_eq!(archive.list().len(), 1);
    assert!(archive.take("old").is_none());
    assert_eq!(archive.take("new").unwrap().title, "Example");
    assert!(archive.list().is_empty());
}

#[test]
fn visiting_a_host_wakes_tabs_waiting_for_that_site() {
    let mut store = SnoozedTabs::default();
    let address = "https://news.example/story";
    store
        .add(SnoozedTab {
            id: "news".into(),
            url: address.into(),
            title: "Story".into(),
            container: None,
            snoozed_at: 0,
            wake_at: DAY_MS,
            wake_host: Some("news.example".into()),
            group: None,
        })
        .unwrap();
    assert_eq!(
        store.visited("https://other.example/", |_| panic!("wrong host")),
        0
    );
    assert_eq!(
        store.visited("https://www.news.example/front", |tab| {
            assert_eq!(tab.url, address);
            true
        }),
        1
    );
    assert!(store.list().is_empty());
}

#[test]
fn overlay_actions_validate_original_command_boundaries() {
    use super::overlay::{is_download_action, is_site_action};
    for action in [
        "tracking",
        "content:autoplay",
        "content:dark",
        "font:mono",
        "permission:media:audio",
        "workspace:",
        "workspace:work-1",
    ] {
        assert!(is_site_action(action), "{action}");
    }
    for action in [
        "content:other",
        "font:evil",
        "permission:",
        "permission:bad/slash",
        "workspace:space name",
        "workspace:é",
        "delete",
    ] {
        assert!(!is_site_action(action), "{action}");
    }
    assert!(is_site_action(&format!("permission:{}", "a".repeat(64))));
    assert!(!is_site_action(&format!("permission:{}", "a".repeat(65))));
    assert!(is_site_action(&format!("workspace:{}", "a".repeat(64))));
    assert!(!is_site_action(&format!("workspace:{}", "a".repeat(65))));
    for action in [
        "pause",
        "resume",
        "cancel",
        "open",
        "show",
        "remove",
        "open-when-done",
        "copy-image",
    ] {
        assert!(is_download_action(action));
    }
    assert!(!is_download_action("Pause"));
    let folded = super::overlay::site_controls_height(0, None, false, 0, Some((4, false)));
    let expanded = super::overlay::site_controls_height(0, None, false, 0, Some((4, true)));
    assert!(expanded > folded + 3 * 30);
}
