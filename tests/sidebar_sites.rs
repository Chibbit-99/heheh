use scterra::sidebar_sites::{MAX_SIDEBAR_SITES, SidebarSite, SidebarSiteState, is_sidebar_sites};
use serde_json::json;

#[test]
fn valid_web_addresses_are_parsed_without_opening_or_rewriting_them() {
    let item = json!({ "url": "HTTPS://example.test/cal?subject=math", "title": "Calendar" });
    assert!(is_sidebar_sites(
        &json!([item.clone(), {"url":"http://localhost/", "title":""}])
    ));
    let site: SidebarSite = serde_json::from_value(item.clone()).unwrap();
    assert!(site.is_valid());
    assert_eq!(serde_json::to_value(site).unwrap(), item);

    for url in [
        "file:///tmp/page",
        "javascript:void(0)",
        "sc://settings",
        "//example.test",
        "https:example.test",
        "https://",
        "http://bad host/",
        " https://example.test/",
    ] {
        assert!(
            !is_sidebar_sites(&json!([{ "url":url, "title":"Example" }])),
            "{url}"
        );
    }
}

#[test]
fn validates_collection_and_entry_shapes_and_original_utf16_limits() {
    let entry = json!({ "url": "https://example.test/", "title": "" });
    assert!(is_sidebar_sites(&json!([])));
    assert!(is_sidebar_sites(&json!(vec![
        entry.clone();
        MAX_SIDEBAR_SITES
    ])));
    assert!(!is_sidebar_sites(&json!(vec![
        entry;
        MAX_SIDEBAR_SITES + 1
    ])));
    for wrong in [
        json!(null),
        json!({ "url": "https://example.test/", "title": "a" }),
        json!([null]),
        json!([{ "url":"https://example.test/" }]),
        json!([{ "url":"https://example.test/", "title":5 }]),
        json!([{ "url":true, "title":"Example" }]),
    ] {
        assert!(!is_sidebar_sites(&wrong));
    }
    let prefix = "https://example.test/";
    let at_limit = format!("{prefix}{}", "a".repeat(2048 - prefix.len()));
    assert!(is_sidebar_sites(
        &json!([{ "url":at_limit, "title":"👍".repeat(100) }])
    ));
    assert!(!is_sidebar_sites(
        &json!([{ "url":format!("{at_limit}x"), "title":"" }])
    ));
    assert!(!is_sidebar_sites(
        &json!([{ "url":prefix, "title":"👍".repeat(101) }])
    ));
}

#[test]
fn active_sidebar_state_preserves_the_saved_home_and_current_url_separately() {
    let state = json!({
        "url": "https://example.test/calendar/next",
        "home": "https://example.test/calendar",
        "title": "Upcoming",
        "canGoBack": true,
        "loading": false
    });
    let parsed: SidebarSiteState = serde_json::from_value(state.clone()).unwrap();
    assert_ne!(parsed.url, parsed.home);
    assert!(parsed.can_go_back);
    assert!(!parsed.loading);
    assert_eq!(serde_json::to_value(parsed).unwrap(), state);
}
