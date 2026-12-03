use scterra::archive::{
    ARCHIVE_CHOICES, ArchivedTab, ClosedGroup, MAX_ARCHIVED, MAX_CLOSED_GROUPS,
};
use serde_json::json;

#[test]
fn archive_settings_match_the_original_choices_and_retention_limits() {
    assert_eq!(ARCHIVE_CHOICES, [0, 1, 3, 7, 14, 30]);
    assert_eq!(MAX_ARCHIVED, 500);
    assert_eq!(MAX_CLOSED_GROUPS, 30);
}

#[test]
fn archived_tabs_preserve_original_fields_and_wire_names() {
    let saved = json!({
        "id": "archive-1",
        "url": "https://example.test/page",
        "title": "Reading notes",
        "container": null,
        "archivedAt": 1_000,
        "lastActiveAt": 95,
        "byHand": true
    });
    let archived: ArchivedTab = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(archived.container, None);
    assert_eq!(archived.archived_at, 1_000);
    assert_eq!(archived.last_active_at, 95);
    assert!(archived.by_hand);
    assert_eq!(serde_json::to_value(archived).unwrap(), saved);
}

#[test]
fn closed_groups_preserve_tab_order_container_and_optional_split_state() {
    let saved = json!({
        "id": "group-1",
        "name": "Two references",
        "closedAt": 2_000,
        "tabs": [
            { "url": "https://first.example/", "title": "First", "container": null },
            { "url": "https://second.example/", "title": "Second", "container": "work" }
        ]
    });
    let group: ClosedGroup = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(group.closed_at, 2_000);
    assert_eq!(group.split, None);
    assert_eq!(group.tabs[0].title, "First");
    assert_eq!(group.tabs[1].container.as_deref(), Some("work"));
    assert_eq!(serde_json::to_value(group).unwrap(), saved);

    let mut split = saved;
    split["split"] = json!(true);
    let group: ClosedGroup = serde_json::from_value(split.clone()).unwrap();
    assert_eq!(group.split, Some(true));
    assert_eq!(serde_json::to_value(group).unwrap(), split);
}
