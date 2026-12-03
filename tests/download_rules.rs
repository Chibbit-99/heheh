use scterra::download_rules::{
    DownloadRule, MAX_DOWNLOAD_RULES, RuleKind, clean_rule_match, download_folder_for,
    download_rules_from_value, is_download_rules, safe_suggested_name,
};
use serde_json::{json, to_value};

fn rule(kind: RuleKind, pattern: &str, folder: &str) -> DownloadRule {
    DownloadRule {
        kind,
        pattern: pattern.into(),
        folder: folder.into(),
    }
}

#[test]
fn matches_extensions_and_site_labels_from_either_address() {
    let rules = [
        rule(RuleKind::Type, "pdf", "/papers"),
        rule(RuleKind::Site, "github.com", "/code"),
    ];
    assert_eq!(
        download_folder_for(
            &rules,
            "Report.PDF",
            "https://cdn.example/x",
            "https://example.com"
        ),
        Some("/papers")
    );
    assert_eq!(
        download_folder_for(
            &rules,
            "repo.zip",
            "https://codeload.github.com/a.zip",
            "https://example.com"
        ),
        Some("/code")
    );
    assert_eq!(
        download_folder_for(
            &rules,
            "repo.zip",
            "https://cdn.example/a.zip",
            "https://gist.github.com/a"
        ),
        Some("/code")
    );
    assert_eq!(
        download_folder_for(
            &rules,
            "repo.zip",
            "https://notgithub.com/a.zip",
            "https://example.com"
        ),
        None
    );
    assert_eq!(
        download_folder_for(
            &rules,
            "repo.zip",
            "https://github.com.fakes.test/",
            "not a URL"
        ),
        None
    );
}

#[test]
fn uses_the_first_rule_without_implicitly_preferring_one_kind() {
    let site = rule(RuleKind::Site, "example.test", "/site");
    let file_type = rule(RuleKind::Type, "pdf", "/type");
    let file_url = "https://files.example.test/a.pdf";
    assert_eq!(
        download_folder_for(&[site.clone(), file_type.clone()], "a.pdf", file_url, ""),
        Some("/site")
    );
    assert_eq!(
        download_folder_for(&[file_type, site], "a.pdf", file_url, ""),
        Some("/type")
    );
}

#[test]
fn normalizes_user_typed_matches() {
    assert_eq!(
        clean_rule_match(RuleKind::Type, "*.PDF").as_deref(),
        Some("pdf")
    );
    assert_eq!(
        clean_rule_match(RuleKind::Type, " .PDF ").as_deref(),
        Some("pdf")
    );
    assert_eq!(clean_rule_match(RuleKind::Type, "p d f"), None);
    assert_eq!(clean_rule_match(RuleKind::Type, ".abcdefghijklm"), None);
    assert_eq!(
        clean_rule_match(RuleKind::Site, "https://www.GitHub.com/x").as_deref(),
        Some("github.com")
    );
    assert_eq!(clean_rule_match(RuleKind::Site, "localhost"), None);
    assert_eq!(
        clean_rule_match(RuleKind::Site, "www.BÜCHER.de/").as_deref(),
        Some("xn--bcher-kva.de")
    );
}

#[test]
fn validates_rule_wire_values_and_utf16_bounds() {
    let one = json!({"kind":"type","match":"pdf","folder":"/papers"});
    let wire = json!([one.clone(), {"kind":"site","match":"github.com","folder":"/code"}]);
    assert!(is_download_rules(&wire));
    assert_eq!(
        to_value(download_rules_from_value(&wire).unwrap()).unwrap(),
        wire
    );
    assert!(!is_download_rules(
        &json!([{"kind":"type","match":"","folder":"/x"}])
    ));
    assert!(!is_download_rules(
        &json!([{"kind":"unknown","match":"pdf","folder":"/x"}])
    ));
    assert!(!is_download_rules(&json!(vec![
        one;
        MAX_DOWNLOAD_RULES + 1
    ])));
    assert!(is_download_rules(
        &json!([{"kind":"type","match":"😀".repeat(50),"folder":"😀".repeat(2048)}])
    ));
    assert!(!is_download_rules(
        &json!([{"kind":"type","match":"😀".repeat(51),"folder":"/x"}])
    ));
    assert!(!is_download_rules(
        &json!([{"kind":"type","match":"pdf","folder":"😀".repeat(2049)}])
    ));
}

#[test]
fn cleans_suggested_labels_and_preserves_the_current_extension() {
    assert_eq!(
        safe_suggested_name("\"Bank statement March 2026.pdf\"", "stmt_0326.pdf").as_deref(),
        Some("Bank statement March 2026.pdf")
    );
    assert_eq!(
        safe_suggested_name("../../etc/passwd", "a.txt").as_deref(),
        Some("etc passwd.txt")
    );
    assert_eq!(safe_suggested_name("...", "a.txt"), None);
    assert_eq!(
        safe_suggested_name("Notes\nMore words", "a").as_deref(),
        Some("Notes")
    );
    assert_eq!(
        safe_suggested_name("'Draft<plan>|?.zip'", "original.PDF").as_deref(),
        Some("Draft plan.PDF")
    );
    assert_eq!(
        safe_suggested_name(&"😀".repeat(70), "a.txt")
            .unwrap()
            .encode_utf16()
            .count(),
        124
    );
}
