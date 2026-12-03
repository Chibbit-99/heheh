use scterra::sync_model::{
    DEVICE_STALE_DAYS, MAX_SENT_TABS, MAX_SYNCED_HISTORY, OrderEntry, SENT_TAB_DAYS, SentTab,
    SyncData, SyncDevice, SyncMap, SyncedVisit, in_synced_order, merge_entries, merge_sync,
    order_key, send_targets,
};
use serde_json::json;

fn map<T, const N: usize>(items: [(&str, T); N]) -> SyncMap<T> {
    items.into_iter().map(|(k, v)| (k.into(), v)).collect()
}
fn local<T: Clone>(a: &T, _: &T) -> T {
    a.clone()
}

#[test]
fn combines_additions_from_both_sides() {
    assert_eq!(
        merge_entries(&map([]), &map([("a", 1)]), &map([("b", 2)]), local),
        map([("a", 1), ("b", 2)])
    );
}

#[test]
fn deletion_wins_against_unchanged_or_edited_entries_from_either_side() {
    let base = map([("a", 1), ("b", 2)]);
    let deleted = map([("b", 2)]);
    let edited = map([("a", 3), ("b", 2)]);
    for kept in [&base, &edited] {
        assert_eq!(merge_entries(&base, &deleted, kept, local), deleted);
        assert_eq!(merge_entries(&base, kept, &deleted, local), deleted);
    }
}

#[test]
fn takes_the_changed_side_and_only_resolves_true_conflicts() {
    let base = map([("a", 1)]);
    let two = map([("a", 2)]);
    let three = map([("a", 3)]);
    assert_eq!(merge_entries(&base, &base, &two, local), two);
    assert_eq!(merge_entries(&base, &two, &base, local), two);
    assert_eq!(merge_entries(&base, &two, &three, |a, b| *a.max(b)), three);
    assert_eq!(merge_entries(&base, &two, &three, local), two);
}

#[test]
fn preserves_false_empty_values_and_literal_keys() {
    let values = map([("a", json!(false)), ("b", json!("")), ("c", json!(null))]);
    assert_eq!(merge_entries(&map([]), &values, &map([]), local), values);
    let keys: SyncMap<u64> =
        serde_json::from_str(r#"{"__proto__x":1,"constructor":2,"__proto__":3}"#).unwrap();
    assert_eq!(merge_entries(&map([]), &keys, &map([]), local), keys);
}

fn visit(title: &str, visit_count: u64, last_visit: i64) -> SyncedVisit {
    SyncedVisit {
        title: title.into(),
        visit_count,
        last_visit,
    }
}

#[test]
fn keeps_highest_visit_count_and_newest_nonempty_title() {
    let empty = SyncData::default();
    let local = SyncData {
        history: map([("u", visit("Old", 3, 10))]),
        ..empty.clone()
    };
    for (title, expected) in [("New", "New"), ("", "Old")] {
        let remote = SyncData {
            history: map([("u", visit(title, 2, 20))]),
            ..empty.clone()
        };
        let merged = merge_sync(&empty, &local, &remote, 30);
        assert_eq!(merged.history["u"], visit(expected, 3, 20));
    }
}

#[test]
fn caps_history_by_dropping_the_oldest_visits() {
    let empty = SyncData::default();
    let history = (0..MAX_SYNCED_HISTORY + 2)
        .map(|i| (format!("u{i}"), visit("", 1, i as i64)))
        .collect();
    let local = SyncData {
        history,
        ..empty.clone()
    };
    let merged = merge_sync(&empty, &local, &empty, 30);
    assert_eq!(merged.history.len(), MAX_SYNCED_HISTORY);
    assert!(!merged.history.contains_key("u0"));
    assert!(!merged.history.contains_key("u1"));
    assert!(merged.history.contains_key("u2"));
}

#[test]
fn accepts_other_bookmark_groups_and_placements() {
    let empty = SyncData::default();
    let local = SyncData {
        groups: Some(map([("Work", true)])),
        ..empty.clone()
    };
    let remote = SyncData {
        groups: Some(map([("Reading", true)])),
        placements: Some(map([("https://a.example/", "Reading".into())])),
        ..empty.clone()
    };
    let merged = merge_sync(&empty, &local, &remote, 0);
    assert_eq!(
        merged.groups.unwrap(),
        map([("Reading", true), ("Work", true)])
    );
    assert_eq!(merged.placements, remote.placements);
}

#[test]
fn old_peers_omitting_folder_data_are_not_the_same_as_explicit_deletions() {
    let old = SyncData::default();
    let base = SyncData {
        groups: Some(map([("Work", true)])),
        placements: Some(map([("https://a.example/", "Work".into())])),
        folders: Some(map([("Work", "School".into())])),
        order: Some(map([("School", vec!["f:Work".into()])])),
        ..old.clone()
    };
    let kept = merge_sync(&base, &base, &old, 0);
    assert_eq!(kept.groups, base.groups);
    assert_eq!(kept.placements, base.placements);
    assert_eq!(kept.folders, base.folders);
    assert_eq!(kept.order, base.order);

    let remote = SyncData {
        groups: Some(map([])),
        ..old.clone()
    };
    let deleted = merge_sync(&base, &base, &remote, 0);
    assert_eq!(deleted.groups, Some(map([])));

    let old_json = serde_json::to_value(&old).unwrap();
    assert_eq!(old_json, json!({"bookmarks":{},"history":{},"settings":{}}));
    assert_eq!(serde_json::from_value::<SyncData>(old_json).unwrap(), old);
    assert_eq!(serde_json::to_value(&remote).unwrap()["groups"], json!({}));
}

#[test]
fn keeps_local_folder_reordering_and_preserves_relative_order_for_unlisted_items() {
    let empty = SyncData::default();
    let base = SyncData {
        order: Some(map([("", vec!["b:1".into(), "f:Work".into()])])),
        ..empty.clone()
    };
    let local = SyncData {
        order: Some(map([("", vec!["f:Work".into(), "b:1".into()])])),
        ..empty.clone()
    };
    let remote = SyncData {
        order: Some(map([("", vec!["b:2".into(), "b:1".into()])])),
        ..empty
    };
    let merged = merge_sync(&base, &local, &remote, 0);
    assert_eq!(merged.order, local.order);
    assert_eq!(order_key(OrderEntry::Folder("Work")), "f:Work");
    assert_eq!(
        order_key(OrderEntry::Bookmark("https://example.test/")),
        "b:https://example.test/"
    );
    let items = ["b:3", "b:1", "b:2", "f:Work", "b:4", "b:1"];
    let wanted = merged.order.unwrap().remove("").unwrap();
    assert_eq!(
        in_synced_order(&items, |&item| item.into(), &wanted),
        ["f:Work", "b:1", "b:1", "b:3", "b:2", "b:4"]
    );
}

#[test]
fn selects_active_devices_and_prunes_expired_and_excess_sent_records() {
    let empty = SyncData::default();
    let now = 100 * 86_400_000;
    let devices = map([
        (
            "self",
            SyncDevice {
                name: "This".into(),
                seen: now,
            },
        ),
        (
            "expired",
            SyncDevice {
                name: "Old".into(),
                seen: now - DEVICE_STALE_DAYS * 86_400_000,
            },
        ),
        (
            "a",
            SyncDevice {
                name: "Laptop".into(),
                seen: now - 10,
            },
        ),
        (
            "b",
            SyncDevice {
                name: "Desktop".into(),
                seen: now - 1,
            },
        ),
    ]);
    let targets = send_targets(Some(&devices), "self", now);
    assert_eq!(
        serde_json::to_value(targets).unwrap(),
        json!([
            {"id":"b","name":"Desktop"},{"id":"a","name":"Laptop"}
        ])
    );
    assert!(send_targets(None, "self", now).is_empty());

    let tab = |at| SentTab {
        to: "synthetic receiver".into(),
        from: "synthetic sender".into(),
        url: "https://example.test/".into(),
        title: "".into(),
        at,
    };
    let expired = now - SENT_TAB_DAYS * 86_400_000;
    let mut sent: SyncMap<SentTab> = (0..MAX_SENT_TABS + 2)
        .map(|i| (format!("tab{i}"), tab(now - i as i64)))
        .collect();
    sent.insert("expired".into(), tab(expired));
    let local = SyncData {
        devices: Some(devices),
        sent: Some(sent),
        ..empty.clone()
    };
    let remote = SyncData {
        devices: Some(map([(
            "a",
            SyncDevice {
                name: "Laptop updated".into(),
                seen: now,
            },
        )])),
        ..empty.clone()
    };
    let merged = merge_sync(&empty, &local, &remote, now);
    let sent = merged.sent.unwrap();
    assert_eq!(sent.len(), MAX_SENT_TABS);
    assert!(!sent.contains_key("expired"));
    assert!(!sent.contains_key(&format!("tab{MAX_SENT_TABS}")));
    assert_eq!(sent["tab0"].at, now);
    assert_eq!(merged.devices.unwrap()["a"].name, "Laptop updated");

    // Expiry is applied even when the count would otherwise be below the cap.
    let local = SyncData {
        sent: Some(map([
            ("boundary", tab(expired)),
            ("fresh", tab(expired + 1)),
        ])),
        ..empty.clone()
    };
    assert_eq!(
        merge_sync(&empty, &local, &empty, now).sent.unwrap(),
        map([("fresh", tab(expired + 1))])
    );
}

#[test]
fn original_projects_and_links_send_targets_fixture() {
    let now = 1_000 * 86_400_000;
    let devices = map([
        (
            "me",
            SyncDevice {
                name: "Laptop".into(),
                seen: now,
            },
        ),
        (
            "a",
            SyncDevice {
                name: "Desktop".into(),
                seen: now - 1_000,
            },
        ),
        (
            "b",
            SyncDevice {
                name: "Old PC".into(),
                seen: now - 200 * 86_400_000,
            },
        ),
        (
            "c",
            SyncDevice {
                name: "Work".into(),
                seen: now - 10,
            },
        ),
    ]);
    let result = send_targets(Some(&devices), "me", now);
    assert_eq!(
        result
            .iter()
            .map(|device| device.name.as_str())
            .collect::<Vec<_>>(),
        ["Work", "Desktop"]
    );
    assert!(send_targets(None, "me", now).is_empty());
}
