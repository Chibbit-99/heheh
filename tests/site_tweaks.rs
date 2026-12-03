use scterra::site_tweaks::{
    MAX_HIDDEN_PER_SITE, MAX_SITE_CSS, MAX_TWEAKED_SITES, belongs_to_site, is_hidden_elements,
    is_safe_selector, is_site_css, is_site_host, site_base, site_of, site_tweak_css,
};
use serde_json::{Map, Value, json};

#[test]
fn treats_www_and_subdomains_as_the_same_site_and_nothing_else() {
    assert_eq!(site_base("WWW.Example.com."), "example.com");
    assert_eq!(site_base("\u{FEFF}WWW.Example.com.\u{00a0}"), "example.com");
    assert!(belongs_to_site("mail.example.com", "example.com"));
    assert!(belongs_to_site(".example.com", "example.com"));
    assert!(!belongs_to_site("notexample.com", "example.com"));
    assert!(!belongs_to_site("example.com.evil.net", "example.com"));
}

#[test]
fn only_gives_a_site_for_web_addresses() {
    assert_eq!(
        site_of("https://www.example.com/page#x").as_deref(),
        Some("example.com")
    );
    assert_eq!(site_of("http://[::1]:8080/path").as_deref(), Some("[::1]"));
    assert_eq!(site_of("sc://settings"), None);
    assert_eq!(site_of("file:///home/a.html"), None);
    assert_eq!(site_of("not a url"), None);
}

#[test]
fn checks_stored_hosts() {
    assert!(is_site_host("example.com"));
    assert!(is_site_host("127.0.0.1"));
    assert!(is_site_host("[2001:db8::1]"));
    assert!(!is_site_host("exa mple.com"));
    assert!(!is_site_host("-bad.com"));
    assert!(!is_site_host("bad-.com"));
    assert!(!is_site_host("Example.com"));
    assert!(!is_site_host("a..b"));
    assert!(!is_site_host("abc\n"));
    assert!(!is_site_host("[]"));
    assert!(!is_site_host(&"a".repeat(254)));
}

#[test]
fn only_takes_selectors_that_cannot_break_out_of_their_rule() {
    assert!(is_safe_selector("#sidebar > div.ad:nth-of-type(2)"));
    assert!(is_safe_selector("body > main > aside"));
    assert!(is_safe_selector("div\u{FEFF}>p"));
    assert!(!is_safe_selector("div\u{0085}>p"));
    for selector in [
        "div} body { display:none",
        "a; @import url(x)",
        "[data-x=\"1\"]",
        "div\\}",
        "div\\@",
        "",
    ] {
        assert!(!is_safe_selector(selector), "{selector}");
    }
    assert!(is_safe_selector(&"a".repeat(1000)));
    assert!(!is_safe_selector(&"a".repeat(1001)));
}

#[test]
fn validates_the_hidden_elements_map() {
    assert!(is_hidden_elements(&json!({"example.com": ["#a"]})));
    assert!(!is_hidden_elements(&json!({"example.com": ["a{}"]})));
    assert!(!is_hidden_elements(&json!({"bad host": ["#a"]})));
    assert!(!is_hidden_elements(&json!([])));
    assert!(!is_hidden_elements(&json!({"example.com": [null]})));
    assert!(!is_hidden_elements(
        &json!({"example.com": vec!["#a"; MAX_HIDDEN_PER_SITE + 1]})
    ));
    let too_many: Map<_, _> = (0..=MAX_TWEAKED_SITES)
        .map(|i| (format!("h{i}.test"), json!([])))
        .collect();
    assert!(!is_hidden_elements(&Value::Object(too_many)));
}

#[test]
fn validates_custom_css_length_in_utf16_code_units() {
    assert!(is_site_css(&json!({"example.com": "p { color: red; }"})));
    assert!(is_site_css(
        &json!({"example.com": "😀".repeat(MAX_SITE_CSS / 2)})
    ));
    assert!(!is_site_css(
        &json!({"example.com": "😀".repeat(MAX_SITE_CSS / 2 + 1)})
    ));
    assert!(!is_site_css(&json!({"bad host": "p {}"})));
    assert!(!is_site_css(&json!({"example.com": false})));
}

#[test]
fn builds_and_orders_css_for_the_site_and_its_subdomains_only() {
    let hidden: &[(&str, &[&str])] = &[
        ("example.com", &["#banner", ".promo", "div}"]),
        ("other.com", &["#x"]),
    ];
    let own = [
        ("news.example.com", "body { color: red }"),
        ("example.com", "p { color: blue }"),
        ("other.com", "x {}"),
        ("example.com", "\u{FEFF}"),
    ];
    assert_eq!(
        site_tweak_css("WWW.news.example.com.", hidden, &own),
        "#banner,\n.promo { display: none !important; }\nbody { color: red }\np { color: blue }"
    );
    assert_eq!(site_tweak_css("unrelated.org", hidden, &own), "");
    assert_eq!(
        site_tweak_css("news.example.com", &[], &own),
        "body { color: red }\np { color: blue }"
    );
}
