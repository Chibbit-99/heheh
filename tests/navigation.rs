use scterra::navigation::{
    NEW_TAB, SEARCH_ENGINES, app_scheme, display_address, error_page, is_javascript_address,
    is_new_tab, is_typed_app_address, javascript_code, resolve,
};

#[test]
fn resolves_the_original_omnibox_cases() {
    for (input, target) in [
        ("https://example.com", "https://example.com"),
        ("example.com", "https://example.com"),
        (
            "docs.example.co.uk/path?q=1",
            "https://docs.example.co.uk/path?q=1",
        ),
        ("localhost:5173", "http://localhost:5173"),
        ("127.0.0.1:8080/api", "http://127.0.0.1:8080/api"),
        ("192.168.1.10", "http://192.168.1.10"),
        ("sc://settings", "sc://settings"),
        ("  example.com  ", "https://example.com"),
        ("   ", NEW_TAB),
        (
            "how do browsers work",
            "https://www.google.com/search?q=how%20do%20browsers%20work",
        ),
        ("electron", "https://www.google.com/search?q=electron"),
        (
            "example.com is down",
            "https://www.google.com/search?q=example.com%20is%20down",
        ),
        (
            "javascript: the good parts",
            "https://www.google.com/search?q=javascript%3A%20the%20good%20parts",
        ),
        ("claude://chat", "claude://chat"),
        ("javascript:alert(1)", "javascript:alert(1)"),
    ] {
        assert_eq!(resolve(input, SEARCH_ENGINES[0].1), target, "{input}");
    }
}

#[test]
fn classifies_app_links_and_explicit_javascript() {
    for address in [
        "claude://chat",
        "karing://install?url=x",
        "mailto:a@b.example",
        "steam:run",
    ] {
        assert!(app_scheme(address).is_some(), "{address}");
    }
    for address in [
        "http://a.example",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "data:text/html,x",
        "sc://settings",
        "ms-msdt:x",
        "search-ms:x",
        "ssh://a",
        "has space://x",
    ] {
        assert!(app_scheme(address).is_none(), "{address}");
    }
    assert!(is_typed_app_address("claude://chat"));
    assert!(is_typed_app_address("mailto:a@b.example"));
    assert!(!is_typed_app_address("localhost:3000"));
    assert!(!is_typed_app_address("note:milk"));
    assert!(is_javascript_address("javascript:alert(1)"));
    assert!(is_javascript_address("  JavaScript:void(0)"));
    assert!(!is_javascript_address("javascript: the good parts"));
    assert_eq!(
        javascript_code("javascript:alert(%22hi%22)"),
        "alert(\"hi\")"
    );
    assert_eq!(javascript_code("javascript:a%zz"), "a%zz");
}

#[test]
fn displays_the_effective_address() {
    assert_eq!(display_address(NEW_TAB), "");
    assert_eq!(display_address("sc://newtab/"), "");
    assert!(is_new_tab("sc://newtab/"));
    let address = error_page("https://down.example/a?b=1", "Timed out", None);
    assert_eq!(display_address(&address), "https://down.example/a?b=1");
    assert_eq!(
        display_address("https://example.com/"),
        "https://example.com/"
    );
}
