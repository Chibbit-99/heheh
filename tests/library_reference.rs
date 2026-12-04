//! Direct counterparts of the original storage/library.test.ts repository cases.
//! Chat cases live in chat_storage.rs; corrupt legacy KV persistence cases
//! live in legacy_database.rs and run through the real profile import path.
use scterra::{library::*, profile::Visit};

#[test]
fn bookmarks_toggle_a_url_on_and_off() {
    let mut repo = Bookmarks::default();
    repo.toggle("https://a.dev/", "A", 1);
    assert_eq!(
        repo.list()
            .iter()
            .map(|b| b.title.as_str())
            .collect::<Vec<_>>(),
        ["A"]
    );
    repo.toggle("https://a.dev/", "A", 2);
    assert!(repo.list().is_empty());
}

#[test]
fn key_values_round_trip_json_missing_values_and_delete() {
    let mut repo = KeyValue::default();
    repo.set("a", serde_json::json!({"n":1}));
    let mut repo: KeyValue = serde_json::from_str(&serde_json::to_string(&repo).unwrap()).unwrap();
    assert_eq!(repo.get("a"), Some(&serde_json::json!({"n":1})));
    assert!(repo.get("missing").is_none());
    repo.delete("a");
    assert!(repo.get("a").is_none());
}

#[test]
fn history_search_matches_any_term_with_inclusive_after_and_exclusive_before() {
    let mut repo = Vec::new();
    record_visit(&mut repo, "https://a.dev/gpu", "Graphics cards", 100);
    record_visit(&mut repo, "https://b.dev/", "GPU news", 200);
    record_visit(&mut repo, "https://c.dev/", "Cooking", 300);
    let gpu = vec!["gpu".into()];
    let titles = |items: Vec<&Visit>| {
        items
            .into_iter()
            .map(|e| e.title.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        titles(search_history_terms(&repo, &gpu, None, None, 100)),
        ["GPU news", "Graphics cards"]
    );
    assert_eq!(
        titles(search_history_terms(
            &repo,
            &["gpu".into(), "cooking".into()],
            Some(150),
            Some(250),
            100
        )),
        ["GPU news"]
    );
    assert!(search_history_terms(&repo, &["100%".into()], None, None, 100).is_empty());
    assert_eq!(
        titles(search_history_terms(&repo, &gpu, Some(100), Some(200), 100)),
        ["Graphics cards"]
    );
    assert_eq!(
        titles(search_history_terms(&repo, &gpu, None, None, 1)),
        ["GPU news"]
    );
    assert!(search_history_terms(&repo, &[], None, None, 100).is_empty());
}

#[test]
fn history_terms_treat_sql_wildcards_and_escape_characters_literally() {
    let mut repo = Vec::new();
    record_visit(&mut repo, "https://a.dev/", "100% of a_b \\ c", 1);
    record_visit(&mut repo, "https://b.dev/", "1000 of axb c", 2);
    for term in ["100%", "a_b", "\\"] {
        let results = search_history_terms(&repo, &[term.into()], None, None, 100);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].url, "https://a.dev/");
    }
}

#[test]
fn imports_keep_existing_data_and_count_only_new_records() {
    let mut history = Vec::new();
    record_visit(&mut history, "https://a.dev/", "Mine", 5);
    let added = import_history(
        &mut history,
        [
            Visit {
                url: "https://a.dev/".into(),
                title: "Theirs".into(),
                count: 9,
                last_ms: 1,
            },
            Visit {
                url: "https://b.dev/".into(),
                title: "B".into(),
                count: 2,
                last_ms: 1,
            },
        ],
    );
    assert_eq!(added, 1);
    assert_eq!(list_history(&history, "a.dev", 10, 0)[0].title, "Mine");
    assert_eq!(history[0].count, 1);
    let mut bookmarks = Bookmarks::default();
    bookmarks.toggle("https://a.dev/", "Mine", 1);
    assert_eq!(
        bookmarks.import_many(
            [
                ("https://a.dev/", "X"),
                ("https://c.dev/", "C"),
                ("https://c.dev/", "C")
            ],
            2
        ),
        1
    );
    assert_eq!(
        bookmarks
            .list()
            .iter()
            .find(|b| b.url == "https://a.dev/")
            .unwrap()
            .title,
        "Mine"
    );
}

#[test]
fn history_lists_newest_first_deletes_and_clears() {
    let mut repo = Vec::new();
    record_visit(&mut repo, "https://a.dev/", "A", 1);
    record_visit(&mut repo, "https://b.dev/", "B", 2);
    assert_eq!(
        list_history(&repo, "", 10, 0)
            .iter()
            .map(|e| e.title.as_str())
            .collect::<Vec<_>>(),
        ["B", "A"]
    );
    assert!(delete_history(&mut repo, "https://b.dev/"));
    assert_eq!(list_history(&repo, "", 10, 0)[0].title, "A");
    clear_history_since(&mut repo, 0);
    assert!(repo.is_empty());
}

#[test]
fn groups_order_the_bar_and_release_bookmarks_when_removed() {
    let mut repo = Bookmarks::default();
    repo.toggle("https://a.example/", "A", 1);
    repo.toggle("https://b.example/", "B", 2);
    let bookmarks = repo.list();
    let (a, b) = (bookmarks[0].id, bookmarks[1].id);
    let group = repo.add_group("Work", None).unwrap();
    repo.set_group(a, Some(group));
    assert_eq!(
        repo.list()
            .iter()
            .find(|item| item.id == a)
            .unwrap()
            .group_id,
        Some(group)
    );
    repo.arrange(&[BarItem::Bookmark(b), BarItem::Group(group)]);
    assert_eq!(repo.groups()[0].position, 1);
    assert_eq!(
        repo.list()
            .iter()
            .find(|item| item.id == b)
            .unwrap()
            .position,
        0
    );
    repo.remove_group(group);
    assert!(repo.groups().is_empty());
    assert_eq!(
        repo.list()
            .iter()
            .find(|item| item.id == a)
            .unwrap()
            .group_id,
        None
    );
}

#[test]
fn bookmark_edits_change_name_and_address_without_creating_duplicates() {
    let mut repo = Bookmarks::default();
    repo.toggle("https://a.example/", "A", 1);
    repo.toggle("https://b.example/", "B", 2);
    let a = repo.list()[0].id;
    assert!(repo.edit(a, "New", "https://c.example/"));
    let entries = repo.list();
    let edited = entries.iter().find(|entry| entry.id == a).unwrap();
    assert_eq!(edited.title, "New");
    assert_eq!(edited.url, "https://c.example/");
    assert!(!repo.edit(a, "Duplicate", "https://b.example/"));
    let entries = repo.list();
    assert_eq!(
        entries.iter().find(|entry| entry.id == a).unwrap().title,
        "New"
    );
}

#[test]
fn permissions_keep_false_distinct_from_missing_and_revoke_only_one_pair() {
    use scterra::library::Permissions;
    let mut permissions = Permissions::default();
    assert_eq!(permissions.get("https://a.dev", "camera"), None);
    permissions.set("https://b.dev", "camera", true);
    permissions.set("https://a.dev", "microphone", true);
    permissions.set("https://a.dev", "camera", false);
    assert_eq!(permissions.get("https://a.dev", "camera"), Some(false));
    permissions.set("https://a.dev", "camera", true);
    assert_eq!(permissions.list().len(), 3);
    assert_eq!(permissions.get("https://a.dev", "camera"), Some(true));
    assert_eq!(
        permissions
            .list()
            .iter()
            .map(|decision| (decision.origin.as_str(), decision.permission.as_str()))
            .collect::<Vec<_>>(),
        [
            ("https://a.dev", "camera"),
            ("https://a.dev", "microphone"),
            ("https://b.dev", "camera")
        ]
    );
    permissions.revoke("https://a.dev", "camera");
    permissions.revoke("https://missing.dev", "camera");
    assert_eq!(permissions.get("https://a.dev", "camera"), None);
    assert_eq!(permissions.get("https://a.dev", "microphone"), Some(true));
    assert_eq!(permissions.get("https://b.dev", "camera"), Some(true));
}

#[test]
fn measured_bookmark_overflow_uses_real_widths_and_keeps_every_item_reachable() {
    use scterra::library::visible_bar_items;
    assert_eq!(visible_bar_items(&[], 0, 4, 30), 0);
    assert_eq!(visible_bar_items(&[50, 50], 104, 4, 30), 2);
    assert_eq!(visible_bar_items(&[50, 50], 103, 4, 30), 1);
    assert_eq!(visible_bar_items(&[1000, 50], 400, 4, 30), 0);
    assert_eq!(
        visible_bar_items(&[20; 20], 500, 4, 30),
        20,
        "no fixed eight-item cap"
    );
    assert_eq!(visible_bar_items(&[usize::MAX, 20], 400, 4, 30), 0);
}

#[test]
fn permission_repository_preserves_exact_keys_but_requests_still_validate_origins() {
    use scterra::privacy::permissions::{
        PermissionQueue, PermissionResult, QuietMode, SitePermission,
    };
    let mut permissions = scterra::library::Permissions::default();
    for origin in ["file://", "https://EXAMPLE.test/", "not an origin"] {
        permissions.set(origin, "camera", true);
        assert_eq!(permissions.get(origin, "camera"), Some(true));
        let mut queue = PermissionQueue::default();
        assert_eq!(
            queue.request(
                &permissions,
                origin,
                Some(1),
                vec![SitePermission::Camera],
                QuietMode::Never,
                true
            ),
            PermissionResult::Deny
        );
        permissions.revoke(origin, "camera");
        assert_eq!(permissions.get(origin, "camera"), None);
    }
}
