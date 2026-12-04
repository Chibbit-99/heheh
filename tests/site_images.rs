use scterra::{
    internal_pages::site_images,
    privacy::site_content::{MAX_SITE_CONTENT, SiteContentBlock, SiteContentRules, site_blocks},
    profile::Profile,
};
use url::Url;

#[test]
fn changes_normalize_hosts_preserve_other_rules_and_match_subdomains() {
    let mut rules = SiteContentRules::new();
    rules.insert("example.com".into(), vec![SiteContentBlock::Scripts]);
    site_images::change(&mut rules, "https://www.Example.com:443/path", "block").unwrap();
    assert_eq!(
        rules["example.com"],
        [SiteContentBlock::Scripts, SiteContentBlock::Images]
    );
    assert!(site_blocks(
        &rules,
        "https://news.example.com/a",
        SiteContentBlock::Images
    ));
    assert!(!site_blocks(
        &rules,
        "https://notexample.com/",
        SiteContentBlock::Images
    ));
    site_images::change(&mut rules, "example.com", "allow").unwrap();
    assert_eq!(rules["example.com"], [SiteContentBlock::Scripts]);
    site_images::change(&mut rules, "localhost:8080", "block").unwrap();
    assert!(site_blocks(
        &rules,
        "http://localhost:8080/",
        SiteContentBlock::Images
    ));
    let before = rules.clone();
    for (host, action) in [
        ("sc://settings/", "block"),
        ("", "block"),
        ("example.com", "delete"),
        ("bad host", "block"),
    ] {
        assert!(site_images::change(&mut rules, host, action).is_err());
        assert_eq!(rules, before);
    }
}

#[test]
fn limit_is_enforced_only_for_new_sites_and_render_escapes_untrusted_keys() {
    let mut rules: SiteContentRules = (0..MAX_SITE_CONTENT)
        .map(|n| (format!("site{n}.example"), vec![SiteContentBlock::Scripts]))
        .collect();
    assert!(site_images::change(&mut rules, "overflow.example", "block").is_err());
    site_images::change(&mut rules, "site0.example", "block").unwrap();
    assert!(rules["site0.example"].contains(&SiteContentBlock::Images));
    rules.insert("<script>".into(), vec![SiteContentBlock::Images]);
    let html = site_images::render(&Url::parse("sc://site-images/?error=1").unwrap(), &rules);
    assert!(html.contains("role=\"alert\""));
    assert!(html.contains("&lt;script&gt;"));
    assert!(!html.contains("<script>"));
}

#[test]
fn rules_survive_profile_reopen_and_private_changes_are_isolated() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_owned()).unwrap();
    site_images::change(
        &mut profile.data.settings.privacy.site_content,
        "example.com",
        "block",
    )
    .unwrap();
    profile.changed();
    profile.flush().unwrap();
    let mut private = Profile::private(&profile.data);
    site_images::change(
        &mut private.data.settings.privacy.site_content,
        "example.com",
        "allow",
    )
    .unwrap();
    private.changed();
    private.flush().unwrap();
    drop(profile);
    let reopened = Profile::open(directory.path().to_owned()).unwrap();
    assert!(site_blocks(
        &reopened.data.settings.privacy.site_content,
        "https://example.com",
        SiteContentBlock::Images
    ));
    assert!(!site_blocks(
        &private.data.settings.privacy.site_content,
        "https://example.com",
        SiteContentBlock::Images
    ));
}
