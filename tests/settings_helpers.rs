use scterra::settings::{
    ZOOM_CHOICES, is_web_address, reply_style_prompt, sidebar_background, sleep_minutes,
};

#[test]
fn performance_mode_never_extends_sleep_time() {
    assert_eq!(sleep_minutes(false, 30), 30);
    assert_eq!(sleep_minutes(false, 0), 0);
    assert_eq!(sleep_minutes(true, 30), 5);
    assert_eq!(sleep_minutes(true, 0), 5);
    assert_eq!(sleep_minutes(true, 2), 2);
}

#[test]
fn original_shared_settings_helpers() {
    assert_eq!(
        ZOOM_CHOICES,
        [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200]
    );
    for address in [
        "https://example.com/path",
        "HTTP://example.com",
        "https://example.com/🚀",
    ] {
        assert!(is_web_address(address));
    }
    for address in [
        "example.com",
        "ftp://example.com",
        "https://",
        "https://example.com/has space",
        "https://example.com/\u{feff}",
        "https://[bad]",
    ] {
        assert!(!is_web_address(address));
    }
    assert!(!is_web_address(&format!(
        "https://example.com/{}",
        "🚀".repeat(1015)
    )));
    assert_eq!(reply_style_prompt("normal"), "");
    assert_eq!(reply_style_prompt("unknown"), "");
    assert_eq!(
        reply_style_prompt("concise"),
        "\n\nReply style: Keep replies short: lead with the answer, skip preamble and recaps, and use a few bullets at most unless asked for more."
    );
    assert_eq!(sidebar_background("default"), None);
    assert_eq!(
        sidebar_background("#c9a27a").as_deref(),
        Some("color-mix(in oklab, #c9a27a 18%, var(--color-bg))")
    );
}

#[test]
fn ported_settings_patch_filters_known_browser_fields_independently() {
    use scterra::settings::sanitize_ported_settings_patch;
    use serde_json::json;

    let valid = json!({
        "protectedContent": false,
        "notificationQuiet": "always",
        "littleWindow": true,
        "voiceInput": false,
        "assistantHistory": false,
        "agentPlanFirst": true,
        "siteAutoplay": {"example.com":"allow", "news.test":"block"},
        "siteContent": {"example.com":["scripts", "popups"]},
        "shortcuts": {"bookmark":["Ctrl+Shift+D"]},
        "homePage":"https://example.com/",
        "startupPages":["https://example.com/"],
        "fontSize":16.0
    });
    assert_eq!(sanitize_ported_settings_patch(&valid), valid);
    assert_eq!(
        sanitize_ported_settings_patch(&json!({
            "notificationQuiet":"sometimes", "siteAutoplay":{"example.com":"sometimes"},
            "siteContent":{"example.com":["scripts","scripts"]},
            "shortcuts":{"bookmark":["A"]}, "homePage":"javascript:alert(1)",
            "fontSize":8, "theme":"neon", "unknown":true,
            "protectedContent":false
        })),
        json!({"protectedContent":false})
    );
    for non_object in [json!(null), json!([]), json!("settings")] {
        assert_eq!(sanitize_ported_settings_patch(&non_object), json!({}));
    }
}

#[test]
fn ported_settings_patch_enforces_boundaries_without_mutating_other_fields() {
    use scterra::settings::sanitize_ported_settings_patch;
    use serde_json::json;

    let valid = json!({
        "sidebarColor":"#ABC123", "defaultZoom":200,
        "fontSize":9, "minimumFontSize":24, "sleepAfterMinutes":1440,
        "sidebarWidth":160, "studyRound":12, "studyRounds":1,
        "siteDark":{"example.com":"own"}, "awakeSites":["example.com"],
        "tabGroupColours":{"Work":"blue"}, "collapsedTabGroups":["Work"],
        "spellLanguage":"en-AU", "siteWorkspaces":{"example.com":"work-1"},
        "searchEngine":"ecosia", "suggestionSources":["tabs","tabs","history"],
        "hiddenToolbarItems":["assistant","reader"], "toolbarOrder":["back","omnibox","vpn"], "accent":"rose"
    });
    assert_eq!(sanitize_ported_settings_patch(&valid), valid);
    assert_eq!(
        sanitize_ported_settings_patch(&json!({
            "sidebarColor":"#xyz123", "defaultZoom":101,
            "fontSize":32.1, "minimumFontSize":25, "sleepAfterMinutes":1441,
            "sidebarWidth":159, "studyRound":13, "studyRounds":0,
            "siteDark":{"example.com":"dark"}, "awakeSites":["not a host"],
            "tabGroupColours":{"":"blue"}, "collapsedTabGroups":["🚀".repeat(31)],
            "spellLanguage":"e", "siteWorkspaces":{"example.com":"bad id"},
            "searchEngine":"wikipedia", "suggestionSources":["tabs","web"],
            "hiddenToolbarItems":["vpn"], "toolbarOrder":["vpn","vpn"], "accent":"purple"
        })),
        json!({})
    );
    let pages = vec!["https://example.com/"; 21];
    assert_eq!(
        sanitize_ported_settings_patch(&json!({"startupPages": pages})),
        json!({})
    );
}

#[test]
fn routine_settings_follow_original_shape_and_allow_js_integer_numbers() {
    use scterra::settings::sanitize_ported_settings_patch;
    use scterra::tab_tools::schedule::is_routine_input;
    use serde_json::json;

    let routine = json!({"setId":"work", "days":[1.0, 2, 2], "time":"09:30", "workspace":null, "lastRun":"2026-99-99"});
    assert!(is_routine_input(&routine));
    assert_eq!(
        sanitize_ported_settings_patch(&json!({"routines":[routine.clone()]})),
        json!({"routines":[routine]})
    );
    for invalid in [
        json!({"setId":"work", "days":[1], "time":"09:30", "lastRun":null}),
        json!({"setId":"work", "days":[1], "time":"09:30", "workspace":null}),
        json!({"setId":"", "days":[1], "time":"09:30", "workspace":null, "lastRun":null}),
        json!({"setId":"work", "days":[], "time":"09:30", "workspace":null, "lastRun":null}),
        json!({"setId":"work", "days":[1.5], "time":"09:30", "workspace":null, "lastRun":null}),
        json!({"setId":"work", "days":[7], "time":"09:30", "workspace":null, "lastRun":null}),
        json!({"setId":"work", "days":[1], "time":"24:00", "workspace":null, "lastRun":null}),
        json!({"setId":"work", "days":[1], "time":"09:30", "workspace":true, "lastRun":null}),
        json!({"setId":"work", "days":[1], "time":"09:30", "workspace":null, "lastRun":"2026-1-01"}),
    ] {
        assert!(!is_routine_input(&invalid), "{invalid}");
        assert_eq!(
            sanitize_ported_settings_patch(&json!({"routines":[invalid]})),
            json!({})
        );
    }
}

#[test]
fn keyword_settings_use_original_text_rules_and_case_insensitive_uniqueness() {
    use scterra::settings::sanitize_ported_settings_patch;
    use serde_json::json;

    let valid = json!({"searchKeywords":[
        {"keyword":"Wiki", "name":"Wiki", "template":"HTTPS://%s", "extra":true},
        {"keyword":"a", "name":"\u{85}", "template":"http://\u{85}%s"}
    ]});
    assert_eq!(sanitize_ported_settings_patch(&valid), valid);
    for keywords in [
        json!([{"keyword":"Wiki", "name":"Wiki", "template":"https://%s"}, {"keyword":"wiki", "name":"Other", "template":"https://%s"}]),
        json!([{"keyword":"abc.com", "name":"Wiki", "template":"https://%s"}]),
        json!([{"keyword":"a", "name":"\u{feff}", "template":"https://%s"}]),
        json!([{"keyword":"a", "name":"A", "template":"https://\u{feff}%s"}]),
        json!([{"keyword":"a", "name":"A", "template":"https://example.com/"}]),
    ] {
        assert_eq!(
            sanitize_ported_settings_patch(&json!({"searchKeywords":keywords})),
            json!({})
        );
    }
}

#[test]
fn nested_browser_settings_use_the_shared_validators() {
    use scterra::settings::sanitize_ported_settings_patch;
    use serde_json::json;

    let valid = json!({
        "sidebarSites":[{"url":"https://example.com/", "title":"Mail", "extra":true}],
        "downloadRules":[{"kind":"type", "match":"pdf", "folder":"Documents", "extra":true}],
        "hiddenElements":{"example.com":[".advert", "#banner"]},
        "siteCss":{"example.com":"body { color: red; }"},
        "readerStyle":{"font":"serif", "size":"large", "width":"wide", "theme":"sepia"},
        "translateTo":"Japanese"
    });
    assert_eq!(sanitize_ported_settings_patch(&valid), valid);
    let invalid = json!({
        "sidebarSites":[{"url":"file:///etc/passwd", "title":"Local"}],
        "downloadRules":[{"kind":"unknown", "match":"pdf", "folder":"Documents"}],
        "hiddenElements":{"example.com":["div; color:red"]},
        "siteCss":{"not a host":"body{}"},
        "readerStyle":{"font":"serif", "size":"large", "width":"wide", "theme":"sepia", "other":true},
        "translateTo":"japanese"
    });
    assert_eq!(sanitize_ported_settings_patch(&invalid), json!({}));
    assert_eq!(
        sanitize_ported_settings_patch(&json!({"readerStyle":{"font":"serif"}})),
        json!({})
    );
}

#[test]
fn new_tab_settings_follow_original_untyped_patch_rules() {
    use scterra::settings::sanitize_ported_settings_patch;
    use serde_json::json;

    let valid = json!({"newTab":{
        "widgets":[{"id":"clock", "size":"full", "extra":true},{"id":"notes", "size":"half", "when":"morning"}],
        "background":"image", "color":"#Aa00Ff", "imageVersion":1.0, "dim":80.0, "blur":24,
        "clock24":true, "clockSeconds":false, "topSites":true, "name":"Student", "align":"top", "width":"wide",
        "links":[{"title":"Example", "url":"HTTPS://example.com/", "extra":true}], "hiddenSites":["unparsed"], "notes":"notes"
    }});
    assert_eq!(sanitize_ported_settings_patch(&valid), valid);
    for patch in [
        json!({}),
        json!([]),
        json!({"widgets":[]}),
        json!({"links":[{"title":"", "url":"http://"}]}),
    ] {
        assert_eq!(
            sanitize_ported_settings_patch(&json!({"newTab":patch.clone()})),
            json!({"newTab":patch})
        );
    }
    for patch in [
        json!(null),
        json!([1]),
        json!({"unknown":true}),
        json!({"dim":81}),
        json!({"blur":1.5}),
        json!({"imageVersion":9007199254740992_u64}),
        json!({"name":"🚀".repeat(21)}),
        json!({"widgets":[{"id":"clock", "size":"full"},{"id":"clock", "size":"half"}]}),
        json!({"widgets":[{"id":"clock", "size":"full", "when":null}]}),
        json!({"links":[{"title":"x", "url":"file:///x"}]}),
        json!({"hiddenSites":[1]}),
    ] {
        assert_eq!(
            sanitize_ported_settings_patch(&json!({"newTab":patch})),
            json!({})
        );
    }
}

#[test]
fn blocker_and_dns_settings_validate_reference_shapes() {
    use scterra::settings::sanitize_ported_settings_patch;
    use serde_json::json;

    let valid = json!({"blocker":{
        "enabled":true, "rules":[{"id":"", "domain":"", "when":"schedule", "days":[1.0,1,6], "start":["09:00"], "end":"18:00", "extra":true}],
        "messages":["Focus"], "categories":["Social"], "categoryMode":"focus", "allowlist":["example.com"], "extra":true
    }, "secureDns":"cloudflare"});
    assert_eq!(sanitize_ported_settings_patch(&valid), valid);
    assert_eq!(
        sanitize_ported_settings_patch(&json!({"secureDns":"toString"})),
        json!({"secureDns":"toString"})
    );
    for invalid in [
        json!({"blocker":{"enabled":true}}),
        json!({"blocker":{"enabled":true, "rules":[], "messages":[""], "categories":[], "categoryMode":"off", "allowlist":[]}}),
        json!({"blocker":{"enabled":true, "rules":[{"id":"x", "domain":"example.com", "when":"schedule", "days":[1.5], "start":"09:00", "end":"18:00"}], "messages":[], "categories":[], "categoryMode":"off", "allowlist":[]}}),
        json!({"blocker":{"enabled":true, "rules":[{"id":"x", "domain":"example.com", "when":"schedule", "days":[], "start":"24:00", "end":"18:00"}], "messages":[], "categories":[], "categoryMode":"off", "allowlist":[]}}),
        json!({"secureDns":"other"}),
    ] {
        assert_eq!(sanitize_ported_settings_patch(&invalid), json!({}));
    }
}
