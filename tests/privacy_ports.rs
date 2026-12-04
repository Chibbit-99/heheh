use std::collections::BTreeMap;

use scterra::privacy::{
    PALETTE_COMMANDS,
    app_links::{AppLinkChoice, AppLinkRequest, AppLinks},
    blocker::{
        BlockRule, BlockerConfig, CategoryMode, RuleWhen, block_reason, host_to_classify,
        pick_message, rule_active, to_domain, valid_config,
    },
    https_upgrade, is_local_host, match_commands,
    permissions::{
        PermissionQueue, PermissionResult, PermissionStore, QuietMode, SitePermission,
        quiet_notification_request,
    },
    site_ai_tweak::{
        ai_tweaks_of, clean_ai_css, tweak_command, with_ai_tweak, without_last_ai_tweak,
    },
    site_content::{
        DrmState, NotificationQuiet, SCRIPTS_BLOCKED_CSP, SiteContentBlock, drm_status_text,
        hold_notification, set_site_block, site_blocks, valid_site_content, with_scripts_blocked,
    },
    site_notifications::{SiteNotifications, notification_label},
    site_tweaks::{
        belongs_to_site, is_hidden_elements, is_safe_selector, is_site_host, site_base, site_of,
        site_tweak_css,
    },
    stats::{PrivacyStats, TrackerCount},
};

#[test]
fn local_hosts_https_upgrades_and_command_search() {
    for host in [
        "localhost",
        "intranet",
        "127.0.0.1",
        "10.1.2.3",
        "192.168.0.1",
        "172.20.0.1",
        "[::1]",
        "nas.local",
        "router.lan",
    ] {
        assert!(is_local_host(host), "{host}");
    }
    for host in [
        "example.com",
        "8.8.8.8",
        "172.32.0.1",
        "11.0.0.1",
        "1.2.3.example.com",
    ] {
        assert!(!is_local_host(host), "{host}");
    }
    assert_eq!(
        https_upgrade("http://example.com/a?b=1#c").as_deref(),
        Some("https://example.com/a?b=1#c")
    );
    for url in [
        "https://example.com/",
        "http://localhost:3000/",
        "http://192.168.1.1/",
        "sc://settings/",
        "not a url",
    ] {
        assert_eq!(https_upgrade(url), None);
    }
    let matched = match_commands("bar bookmarks", PALETTE_COMMANDS);
    assert_eq!(
        matched.iter().map(|command| command.id).collect::<Vec<_>>(),
        ["bookmarks-bar"]
    );
    assert!(match_commands("", PALETTE_COMMANDS).len() > 10);
    assert!(match_commands("zzz", PALETTE_COMMANDS).is_empty());
}

fn rule(when: RuleWhen) -> BlockRule {
    BlockRule {
        id: "1".into(),
        domain: "reddit.com".into(),
        when,
        days: vec![1, 2, 3, 4, 5],
        start: "09:00".into(),
        end: "17:00".into(),
    }
}

#[test]
fn blocker_rules_match_hosts_and_local_schedules() {
    let mut config = BlockerConfig {
        rules: vec![rule(RuleWhen::Always)],
        ..Default::default()
    };
    for url in ["https://reddit.com/r/x", "https://old.reddit.com/"] {
        assert!(block_reason(&config, false, url, 1, 600).is_some());
    }
    assert!(block_reason(&config, false, "https://notreddit.com/", 1, 600).is_none());
    let schedule = rule(RuleWhen::Schedule);
    assert!(rule_active(&schedule, false, 1, 600));
    assert!(!rule_active(&schedule, false, 1, 1020));
    assert!(!rule_active(&schedule, false, 0, 600));
    let night = BlockRule {
        start: "22:00".into(),
        end: "06:00".into(),
        days: vec![1],
        ..schedule
    };
    assert!(rule_active(&night, false, 1, 1380));
    assert!(rule_active(&night, false, 2, 300));
    assert!(!rule_active(&night, false, 1, 300));
    assert!(rule_active(&rule(RuleWhen::Focus), true, 1, 600));
    assert!(!rule_active(&rule(RuleWhen::Focus), false, 1, 600));

    config.allowlist.push("old.reddit.com".into());
    config.categories.push("Social".into());
    config.category_mode = CategoryMode::Always;
    assert!(block_reason(&config, true, "https://old.reddit.com/", 1, 600).is_none());
    assert!(host_to_classify(&config, true, "https://old.reddit.com/").is_none());
    config.enabled = false;
    assert!(block_reason(&config, true, "https://reddit.com/", 1, 600).is_none());
    config.enabled = true;
    config.rules[0].domain = "settings".into();
    assert!(block_reason(&config, false, "sc://settings/", 1, 600).is_none());
}

#[test]
fn blocker_categories_and_configuration() {
    let mut config = BlockerConfig {
        categories: vec!["Social".into()],
        category_mode: CategoryMode::Focus,
        ..Default::default()
    };
    assert_eq!(
        host_to_classify(&config, false, "https://a.example/x"),
        None
    );
    assert_eq!(
        host_to_classify(&config, true, "https://a.example/x?y=1").as_deref(),
        Some("a.example")
    );
    for url in ["http://192.168.1.1/", "http://localhost:3000/"] {
        assert_eq!(host_to_classify(&config, true, url), None);
    }
    config.category_mode = CategoryMode::Always;
    assert_eq!(
        host_to_classify(&config, false, "https://a.example/").as_deref(),
        Some("a.example")
    );
    config.category_mode = CategoryMode::Off;
    assert_eq!(host_to_classify(&config, true, "https://a.example/"), None);
    assert_eq!(
        to_domain("https://www.Reddit.com/r/all").as_deref(),
        Some("reddit.com")
    );
    assert_eq!(
        to_domain("  news.example ").as_deref(),
        Some("news.example")
    );
    assert_eq!(to_domain("nonsense"), None);
    assert_eq!(pick_message(&["a".into(), "b".into()], 0.9), "b");
    assert!(!pick_message(&[], 0.9).is_empty());
    assert!(valid_config(&BlockerConfig::default()));
    config.rules.push(BlockRule {
        start: "25:00".into(),
        ..rule(RuleWhen::Always)
    });
    assert!(!valid_config(&config));
}

#[test]
fn page_tweaks_validate_sites_selectors_and_css_mappings() {
    assert_eq!(site_base("WWW.Example.com."), "example.com");
    for host in ["mail.example.com", ".example.com"] {
        assert!(belongs_to_site(host, "example.com"));
    }
    for host in ["notexample.com", "example.com.evil.net"] {
        assert!(!belongs_to_site(host, "example.com"));
    }
    assert_eq!(
        site_of("https://www.example.com/page#x").as_deref(),
        Some("example.com")
    );
    for url in ["sc://settings", "file:///home/a.html", "not a url"] {
        assert_eq!(site_of(url), None);
    }
    assert!(is_site_host("example.com"));
    assert!(is_site_host("127.0.0.1"));
    assert!(!is_site_host("exa mple.com"));
    assert!(!is_site_host("-bad.com"));
    for selector in ["#sidebar > div.ad:nth-of-type(2)", "body > main > aside"] {
        assert!(is_safe_selector(selector));
    }
    for selector in [
        "div} body { display:none",
        "a; @import url(x)",
        "[data-x=\"1\"]",
        "",
    ] {
        assert!(!is_safe_selector(selector));
    }
    assert!(is_hidden_elements(
        &serde_json::json!({"example.com": ["#a"]})
    ));
    assert!(!is_hidden_elements(
        &serde_json::json!({"example.com": ["a{}"]})
    ));
    assert!(!is_hidden_elements(
        &serde_json::json!({"bad host": ["#a"]})
    ));
    assert!(!is_hidden_elements(&serde_json::json!([])));
    let hidden: &[(&str, &[&str])] = &[
        ("example.com", &["#banner", ".promo"]),
        ("other.com", &["#x"]),
    ];
    let css = site_tweak_css(
        "news.example.com",
        hidden,
        &[("example.com", "body { color: red }")],
    );
    assert!(css.contains("#banner,\n.promo { display: none !important; }"));
    assert!(css.contains("body { color: red }"));
    assert!(!css.contains("#x"));
    assert!(site_tweak_css("unrelated.org", hidden, &[]).is_empty());
}

#[test]
fn ai_site_tweaks_apply_validate_and_undo() {
    assert_eq!(
        tweak_command("/tweak hide the sidebar"),
        Some("hide the sidebar")
    );
    assert_eq!(tweak_command("/tweak"), Some(""));
    assert_eq!(tweak_command("tweak this"), None);
    assert_eq!(
        clean_ai_css("```css\n#side { display: none !important; }\n```").as_deref(),
        Some("#side { display: none !important; }")
    );
    for reply in [
        "body { background: url(https://example.test/image) }",
        "@import \"https://example.test/a.css\"; p { color: red }",
        "p { color: red } } body { display: none }",
        "CANNOT",
        "Sure, here you go!",
        "p { background: image-set(\"https://example.test/image\" 1x) }",
    ] {
        assert_eq!(clean_ai_css(reply), None, "{reply}");
    }
    let one = with_ai_tweak(
        "p { margin: 0 }",
        "hide the */ sidebar",
        "#side { display: none !important; }",
    )
    .unwrap();
    assert_eq!(ai_tweaks_of(&one), ["hide the sidebar"]);
    let two = with_ai_tweak(&one, "bigger text", "p { font-size: 20px !important; }").unwrap();
    assert_eq!(ai_tweaks_of(&two), ["hide the sidebar", "bigger text"]);
    assert_eq!(without_last_ai_tweak(&two), one);
    assert_eq!(without_last_ai_tweak(&one).trim(), "p { margin: 0 }");
}

#[test]
fn site_content_settings_and_policies_preserve_existing_headers() {
    use SiteContentBlock::*;
    let mut rules = BTreeMap::new();
    set_site_block(&mut rules, "example.com", Scripts, true);
    set_site_block(&mut rules, "example.com", Images, true);
    assert_eq!(rules["example.com"], [Scripts, Images]);
    set_site_block(&mut rules, "example.com", Scripts, false);
    assert_eq!(rules["example.com"], [Images]);
    set_site_block(&mut rules, "example.com", Images, false);
    assert!(rules.is_empty());
    let mut rules = BTreeMap::from([
        ("example.com".into(), vec![Scripts]),
        ("video.test".into(), vec![Drm]),
    ]);
    for url in ["https://www.example.com/a", "https://mail.example.com/"] {
        assert!(site_blocks(&rules, url, Scripts));
    }
    assert!(!site_blocks(&rules, "https://notexample.com/", Scripts));
    assert!(!site_blocks(&rules, "https://example.com/", Images));
    assert!(site_blocks(&rules, "https://video.test/watch", Drm));
    assert!(!site_blocks(&rules, "sc://settings", Scripts));
    assert!(valid_site_content(&rules));
    rules.get_mut("example.com").unwrap().push(Scripts);
    assert!(!valid_site_content(&rules));
    assert!(!valid_site_content(&BTreeMap::from([(
        "not a host".into(),
        vec![Images]
    )])));
    assert!(
        serde_json::from_value::<scterra::privacy::site_content::SiteContentRules>(
            serde_json::json!({"example.com":["everything"]})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<scterra::privacy::site_content::SiteContentRules>(
            serde_json::json!(["scripts"])
        )
        .is_err()
    );
    let mut headers = BTreeMap::new();
    with_scripts_blocked(&mut headers);
    assert_eq!(headers["Content-Security-Policy"], [SCRIPTS_BLOCKED_CSP]);
    let mut headers = BTreeMap::from([
        (
            "content-security-policy".into(),
            vec!["default-src 'self'".into()],
        ),
        ("x-other".into(), vec!["1".into()]),
    ]);
    with_scripts_blocked(&mut headers);
    assert_eq!(
        headers["content-security-policy"],
        ["default-src 'self'", SCRIPTS_BLOCKED_CSP]
    );
    assert_eq!(headers["x-other"], ["1"]);
    assert_eq!(headers.len(), 2);

    assert_eq!(
        drm_status_text(DrmState::Ready, true, Some("4.10.2891.0"), None),
        "Widevine 4.10.2891.0 is ready."
    );
    assert!(
        drm_status_text(DrmState::Starting, true, None, None).starts_with("Downloading Widevine")
    );
    assert_eq!(
        drm_status_text(
            DrmState::Failed,
            true,
            None,
            Some("Couldn’t download Widevine.")
        ),
        "Couldn’t download Widevine."
    );
    assert!(drm_status_text(DrmState::Ready, false, Some("4"), None).starts_with("Off"));
    assert!(!hold_notification(NotificationQuiet::Never, true));
    assert!(!hold_notification(NotificationQuiet::Focus, false));
    assert!(hold_notification(NotificationQuiet::Focus, true));
    assert!(hold_notification(NotificationQuiet::Always, false));
}

#[test]
fn permissions_distinguish_quiet_prompts_and_remember_choices_per_origin() {
    assert!(quiet_notification_request(QuietMode::Auto, false, 0, 0));
    assert!(!quiet_notification_request(QuietMode::Auto, true, 0, 0));
    assert!(quiet_notification_request(QuietMode::Auto, true, 4, 1));
    assert!(!quiet_notification_request(QuietMode::Auto, true, 4, 3));
    assert!(!quiet_notification_request(QuietMode::Never, false, 9, 0));
    assert!(quiet_notification_request(QuietMode::Always, true, 0, 0));

    let mut queue = PermissionQueue::default();
    let mut store = PermissionStore::default();
    let origin = "https://example.test";
    let wanted = vec![SitePermission::Notifications];
    let request = queue.request(
        &store,
        origin,
        Some(3),
        wanted.clone(),
        QuietMode::Auto,
        false,
    );
    let PermissionResult::Prompt(id) = request else {
        panic!("expected permission prompt");
    };
    assert!(queue.for_active_tab(Some(3)).unwrap().quiet);
    assert_eq!(queue.for_active_tab(Some(4)), None);
    queue.unquiet(id);
    assert!(!queue.for_active_tab(Some(3)).unwrap().quiet);
    assert!(queue.decide(&mut store, id, false).is_some());
    assert_eq!(
        queue.request(&store, origin, Some(3), wanted, QuietMode::Auto, true),
        PermissionResult::Deny
    );
    assert_eq!(
        store.get("https://example.test:8443", "notifications"),
        None
    );
}

#[test]
fn app_links_require_an_active_tab_and_keep_choice_scoped_to_origin() {
    let mut links = AppLinks::default();
    let mut store = PermissionStore::default();
    let address = "calendarapp://meeting";
    let source = "https://example.test:8443/path";
    let installed = |_: &str| Some("Calendar".into());
    assert_eq!(
        links.request(&store, address, Some(source), Some(3), Some(4), installed),
        AppLinkRequest::Ignored
    );
    assert!(matches!(
        links.request(&store, address, Some(source), Some(3), Some(3), installed),
        AppLinkRequest::Prompt(_)
    ));
    links.navigated(3, "https://other.test");
    assert_eq!(links.answer(&mut store, AppLinkChoice::Always), None);
    assert!(matches!(
        links.request(&store, address, Some(source), Some(3), Some(3), installed),
        AppLinkRequest::Prompt(_)
    ));
    assert_eq!(
        links.answer(&mut store, AppLinkChoice::Always).as_deref(),
        Some(address)
    );
    assert_eq!(
        links.request(&store, address, Some(source), Some(3), Some(3), installed),
        AppLinkRequest::Open(address.into())
    );
    assert!(matches!(
        links.request(
            &store,
            address,
            Some("https://example.test"),
            Some(3),
            Some(3),
            installed
        ),
        AppLinkRequest::Prompt(_)
    ));
    assert_eq!(links.answer(&mut store, AppLinkChoice::Cancel), None);
}

#[test]
fn privacy_stats_count_last_seven_days_and_persist_only_fourteen() {
    let mut stats = PrivacyStats::default();
    stats.note_blocked("2026-11-01".parse().unwrap(), Some("https://old.test/x"));
    let next = "2026-11-09".parse().unwrap();
    stats.note_blocked(next, Some("https://www.tracker.test/a.js"));
    stats.note_blocked(next, Some("https://tracker.test/b.js"));
    stats.note_blocked(next, Some("https://ads.test/c.js"));
    stats.note_banner(next);
    let today = "2026-11-10".parse().unwrap();
    stats.note_blocked(today, None);
    let week = stats.week(today);
    assert_eq!(week.blocked, 4);
    assert_eq!(week.banners, 1);
    assert_eq!(week.daily.len(), 7);
    assert_eq!(week.daily.last().unwrap().blocked, 1);
    assert_eq!(
        week.top_hosts,
        [
            TrackerCount {
                host: "tracker.test".into(),
                count: 2
            },
            TrackerCount {
                host: "ads.test".into(),
                count: 1
            }
        ]
    );
    assert!(stats.prepare_flush(today));
    let reloaded: PrivacyStats =
        serde_json::from_value(serde_json::to_value(&stats).unwrap()).unwrap();
    assert_eq!(reloaded.week(today).blocked, 4);
    assert!(stats.prepare_flush("2026-11-23".parse().unwrap()));
    assert_eq!(
        serde_json::to_value(&stats)
            .unwrap()
            .as_object()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn notification_list_limits_repeated_messages_and_retains_closed_tabs_history() {
    let mut notifications = SiteNotifications::default();
    for _ in 0..12 {
        assert!(notifications.record(
            "https://www.example.test/somewhere",
            " hello  there ",
            "more",
            Some(1),
            true,
            60_000
        ));
    }
    assert_eq!(notifications.unread(), 10);
    let one = notifications.all().next().unwrap();
    assert_eq!(
        notification_label(one, 120_000),
        "example.test · hello there: more (1 min, held)"
    );
    notifications.mark_read();
    notifications.forget_tab(1);
    assert_eq!(notifications.unread(), 0);
    assert!(notifications.all().all(|one| one.tab_id.is_none()));
}

#[test]
fn notification_list_falls_back_to_site_and_rejects_non_web() {
    let mut notifications = SiteNotifications::default();
    // Empty title falls back to the site; non-web addresses are ignored.
    assert!(!notifications.record("sc://newtab/", "Hi", "Body", None, false, 0));
    assert!(notifications.all().next().is_none());
    assert!(!notifications.record("https://example.test/", "   ", "Body", None, false, 1_000));
    let one = notifications.all().next().unwrap();
    assert_eq!(one.title, "example.test");
    assert_eq!(one.body, "Body");
    assert_eq!(one.origin, "https://example.test");
    // Rate limit is per origin: ten tries in the same minute keep nine plus the first.
    for _ in 0..10 {
        notifications.record("https://example.test/", "T", "B", None, false, 2_000);
    }
    assert_eq!(notifications.unread(), 10);
    // record() returns the hold flag, not success; the notification still lands.
    let before = notifications.unread();
    assert!(!notifications.record("https://other.test/", "T", "B", None, false, 2_000));
    assert_eq!(notifications.unread(), before + 1);
    // Label buckets: now, minutes, hours, days, held and long text.
    let mut labelled = SiteNotifications::default();
    labelled.record("https://example.test/", "Title", "", None, false, 0);
    let item = labelled.all().next().unwrap();
    assert_eq!(
        notification_label(item, 20_000),
        "example.test · Title (now)"
    );
    assert!(notification_label(item, 90 * 60_000).contains("(2 h)"));
    assert!(notification_label(item, 3 * 86_400_000).contains("(3 d)"));
    let long = "x".repeat(100);
    let mut long_list = SiteNotifications::default();
    long_list.record("https://example.test/", &long, "", None, true, 0);
    let long_item = long_list.all().next().unwrap();
    let label = notification_label(long_item, 0);
    assert!(label.contains('…'));
    assert!(label.contains(", held"));
    long_list.clear();
    assert!(long_list.all().next().is_none());
}

#[test]
fn cookie_banner_labels_and_reload_limit() {
    use scterra::privacy::cookie_banners::{
        ConsentPressBudget, is_consent_frame, is_consent_page, is_reject_label,
    };

    for label in [
        "Reject all",
        "Decline",
        "Reject non-essential cookies",
        "Only necessary",
        "Necessary cookies only",
        "Use necessary cookies only",
        "Continue without accepting",
        "Alle ablehnen",
        "Nur notwendige Cookies",
        "Tout refuser",
        "Rechazar todo",
        "Rifiuta tutto",
        "Alles weigeren",
        "I don't agree",
    ] {
        assert!(is_reject_label(label), "{label}");
    }
    for label in [
        "Accept all",
        "Accept",
        "Agree",
        "Allow all cookies",
        "OK",
        "Manage options",
        "You can reject all cookies in settings",
        "Rejected items",
    ] {
        assert!(!is_reject_label(label), "{label}");
    }

    assert!(is_consent_page("consent.google.co.uk"));
    assert!(is_consent_frame("site.privacy-mgmt.com"));
    assert!(!is_consent_frame("fakeprivacy-mgmt.com"));
    let mut budget = ConsentPressBudget::default();
    assert!(budget.may_press("example.test", 0));
    budget.note_press("example.test", 0);
    assert!(budget.may_press("example.test", 1_000));
    budget.note_press("example.test", 1_000);
    assert!(!budget.may_press("example.test", 179_999));
    assert!(budget.may_press("example.test", 180_000));
}

#[test]
fn per_site_autoplay_prefers_the_closest_exception() {
    use scterra::privacy::site_content::{
        SiteAutoplay, autoplay_blocked, set_site_autoplay, valid_site_choices,
    };

    use SiteAutoplay::{Allow, Block};
    let address = "https://news.example.com/";
    let mut rules = BTreeMap::new();
    assert!(autoplay_blocked(&rules, address, true));
    assert!(!autoplay_blocked(&rules, address, false));
    set_site_autoplay(&mut rules, "example.com", false, true);
    assert_eq!(rules["example.com"], Allow);
    assert!(!autoplay_blocked(&rules, address, true));
    assert!(autoplay_blocked(&rules, "file:///home/me/a.html", true));
    set_site_autoplay(&mut rules, "example.com", true, false);
    assert_eq!(rules["example.com"], Block);
    assert!(autoplay_blocked(&rules, "https://example.com/watch", false));
    set_site_autoplay(&mut rules, "music.example.com", false, true);
    assert!(!autoplay_blocked(
        &rules,
        "https://music.example.com/",
        false
    ));
    assert!(!autoplay_blocked(&rules, "https://other.test/", false));
    set_site_autoplay(&mut rules, "example.com", false, false);
    assert!(!rules.contains_key("example.com"));
    assert_eq!(rules["music.example.com"], Allow);
    assert!(!valid_site_choices(&BTreeMap::from([(
        "not a host".into(),
        Allow
    )])));
    assert!(
        serde_json::from_str::<BTreeMap<String, SiteAutoplay>>(r#"{"example.com":"sometimes"}"#)
            .is_err()
    );
}
