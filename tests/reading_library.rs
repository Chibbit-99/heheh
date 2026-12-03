use scterra::reading_library::{ReadingLibrary, eligible_reading_url};
use scterra::reading_list::MAX_READING_ITEMS;
use serde_json::{Value, json};

#[test]
fn canonical_page_identity_keeps_distinct_queries_and_preserves_first_saved_entry() {
    let mut list = ReadingLibrary::default();
    let first = list
        .add(
            "https://EXAMPLE.com:443/news/?utm_medium=mail&id=1#top",
            "First",
            123,
            false,
        )
        .unwrap()
        .clone();
    let second = list
        .add("https://example.com/news?id=2", "Second", 200, false)
        .unwrap()
        .clone();
    let duplicate = list
        .add(
            "https://example.com/news?id=1#bottom",
            "Do not replace",
            300,
            false,
        )
        .unwrap();
    assert_eq!(*duplicate, first);
    assert_eq!(list.items(false), &[second, first]);
    assert_eq!(
        list.items(false)[1].url,
        "https://example.com/news/?utm_medium=mail&id=1#top"
    );

    for distinct in [
        "https://example.com:444/news?id=1",
        "http://example.com/news?id=1",
        "https://example.com/news?id=1&lang=fr",
    ] {
        list.add(distinct, "Distinct", 400, false).unwrap();
    }
    assert_eq!(list.items(false).len(), 5);
}

#[test]
fn private_callers_get_no_saved_data_and_cannot_change_normal_state() {
    let mut list = ReadingLibrary::default();
    let item = list
        .add("https://example.com/normal", "Normal", 10, false)
        .unwrap()
        .clone();
    assert!(list.items(true).is_empty());
    assert!(list.get(&item.id, true).is_none());
    assert!(!list.remove(&item.id, true));
    assert!(!list.set_read(&item.id, true, 30, true));
    assert!(
        list.add("https://example.com/private", "Private", 40, true)
            .is_none()
    );
    assert_eq!(list.items(false), &[item]);
}

#[test]
fn mark_remove_and_reload_do_not_reuse_deleted_ids() {
    let mut list = ReadingLibrary::default();
    let id = list
        .add("https://example.com/article", "Article", 20, false)
        .unwrap()
        .id
        .clone();
    assert!(list.set_read(&id, true, 30, false));
    assert!(!list.set_read(&id, true, 40, false));
    assert_eq!(list.get(&id, false).unwrap().read_at, Some(30));
    let encoded = serde_json::to_value(&list).unwrap();
    assert_eq!(encoded["items"][0]["readAt"], 30);
    assert_eq!(encoded["items"][0]["addedAt"], 20);
    let mut restored: ReadingLibrary = serde_json::from_value(encoded).unwrap();
    assert_eq!(restored, list);
    assert!(restored.set_read(&id, false, 50, false));
    assert_eq!(restored.get(&id, false).unwrap().read_at, None);
    assert!(restored.remove(&id, false));
    assert!(!restored.remove(&id, false));
    assert!(!restored.set_read(&id, true, 60, false));
    let mut restored: ReadingLibrary =
        serde_json::from_str(&serde_json::to_string(&restored).unwrap()).unwrap();
    let new = restored
        .add("https://example.com/new", "New", 70, false)
        .unwrap();
    assert_ne!(new.id, id);
}

#[test]
fn rejects_unsavable_addresses_and_caps_display_title_without_splitting_surrogates() {
    let mut list = ReadingLibrary::default();
    for invalid in [
        "javascript:alert(1)",
        "sc://reading/",
        "file:///home/user/data.txt",
        "/relative",
        "https://user:password@example.com/",
        "https://example.com:wat/",
        "",
        &format!("https://example.com/{}", "a".repeat(8192)),
    ] {
        assert!(!eligible_reading_url(invalid), "{invalid}");
        assert!(list.add(invalid, "Invalid", 0, false).is_none());
    }
    assert!(eligible_reading_url("http://127.0.0.1:9999/fixture"));
    let title = format!("{}🦆tail", "å".repeat(299));
    let item = list
        .add("https://example.com/article", &title, 0, false)
        .unwrap();
    assert_eq!(item.title, "å".repeat(299));
}

fn stored_item(id: usize, url: String) -> Value {
    json!({"id": id.to_string(), "url": url, "title":"","addedAt": 0, "readAt": null, "summary": null})
}

#[test]
fn storage_rejects_invalid_or_duplicate_items_and_keeps_the_newest_bound() {
    let mut raw = vec![
        stored_item(900, "file:///home/user/data.txt".into()),
        stored_item(901, "https://example.com/article#first".into()),
        stored_item(902, "https://example.com/article/#duplicate".into()),
        stored_item(901, "https://example.com/do-not-accept-same-id".into()),
    ];
    raw.extend(
        (1..MAX_READING_ITEMS + 1).map(|i| stored_item(i, format!("https://example.org/{i}"))),
    );
    let mut list: ReadingLibrary =
        serde_json::from_value(json!({"items": raw, "nextId": 1})).unwrap();
    assert_eq!(list.items(false).len(), MAX_READING_ITEMS);
    assert_eq!(list.items(false).first().unwrap().id, "901");
    assert!(list.get("900", false).is_none());
    assert!(list.get("902", false).is_none());
    assert_eq!(
        list.add("https://example.org/newest", "", 10, false)
            .unwrap()
            .id,
        "903"
    );
    assert_eq!(list.items(false).len(), MAX_READING_ITEMS);
    assert!(
        list.get(&(MAX_READING_ITEMS - 1).to_string(), false)
            .is_none()
    );
    assert_eq!(
        list.items(false).last().unwrap().id,
        (MAX_READING_ITEMS - 2).to_string()
    );
}
