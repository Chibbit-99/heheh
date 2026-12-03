use scterra::settings_navigation::{
    SETTINGS_GROUPS, SettingSearchRow, holds, search_words, settings_group,
};

#[test]
fn preserves_all_original_group_ids_and_navigation_order() {
    assert_eq!(
        SETTINGS_GROUPS.map(|group| group.id),
        [
            "browsing",
            "appearance",
            "tabs",
            "search",
            "privacy",
            "sites",
            "performance",
            "ai",
            "extensions",
            "data",
            "keyboard",
            "about",
        ]
    );
    assert_eq!(SETTINGS_GROUPS[0].title, "General");
    assert_eq!(settings_group("#tabs").title, "Tabs and bookmarks");
    assert_eq!(settings_group("#privacy").icon, "Shield");
    assert_eq!(
        settings_group("#about").description,
        "Version, updates and what’s new."
    );
    for group in &SETTINGS_GROUPS {
        assert_eq!(settings_group(group.id), group);
        assert!(!group.description.is_empty());
    }
}

#[test]
fn accepts_existing_deep_links_and_decodes_before_splitting() {
    for fragment in [
        "#privacy",
        "#PRIVACY/clear-data",
        "%70rivacy%2Fclear-data",
        "#pri%76acy/%E2%9C%93",
    ] {
        assert_eq!(settings_group(fragment).id, "privacy", "{fragment}");
    }
    assert_eq!(settings_group("#Keyboard/edit").id, "keyboard");
    assert_eq!(settings_group("#KEYBOARD/edit").id, "keyboard");
    assert_eq!(settings_group("#extensions/").id, "extensions");
}

#[test]
fn falls_back_for_empty_unknown_and_malformed_fragments() {
    for fragment in [
        "",
        "#",
        "#/appearance",
        "#unknown",
        "#privacy%0",
        "#privacy%GG",
        "#privacy/%FF",
        "#%2570rivacy",
        "#priv+acy",
    ] {
        assert_eq!(settings_group(fragment).id, "browsing", "{fragment}");
    }
}

#[test]
fn tokenizes_the_original_javascript_whitespace_and_lowercase() {
    assert_eq!(
        search_words("\u{FEFF} UPDATE\tSite\u{00a0}Permissions\u{2028}ÉTÉ "),
        ["update", "site", "permissions", "été"]
    );
    assert_eq!(search_words("one\u{0085}two"), ["one\u{0085}two"]);
    assert!(search_words("\n \t\u{FEFF}").is_empty());
}

#[test]
fn searches_all_words_across_the_same_row_and_context() {
    let row = SettingSearchRow {
        group_title: "Privacy and security",
        section_title: "Site data",
        section_keywords: "storage",
        label: "Clear browsing data",
        hint: Some("Remove cookies and cache."),
        keywords: "history",
    };
    assert!(row.matches(&search_words("history storage privacy CACHE clear")));
    assert!(row.matches(&search_words("Clea brow")));
    assert!(row.matches(&search_words("")));
    assert!(!row.matches(&search_words("privacy extensions")));
    assert!(!SettingSearchRow { hint: None, ..row }.matches(&search_words("cookies")));
    assert!(holds(&search_words("Été TAB"), "Tabs for the été"));
}
