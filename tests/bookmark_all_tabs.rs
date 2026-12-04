//! Original Bookmark all tabs semantics through the persisted profile store.
use scterra::profile::Profile;

#[test]
fn distinct_web_tabs_get_a_unique_folder_without_moving_existing_bookmarks() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    profile.update_bookmarks(|store| {
        let existing_group = store.add_group("Keep here", None);
        store.import_many([("https://existing.test/", "Unchanged")], 1);
        store.set_group(store.list()[0].id, existing_group);
        store.add_group("Tabs, 3 Dec", None);
        store.add_group("Tabs, 3 Dec (2)", None);
        let result = store
            .bookmark_tabs(
                [
                    ("https://existing.test/", "Do not rename"),
                    ("https://new.test/", "First title"),
                    ("sc://settings/", "Internal"),
                    ("file:///tmp/local.html", "Local"),
                    ("javascript:alert(1)", "Unsafe"),
                    ("https://empty.test/", ""),
                    ("https://new.test/", "Latest title"),
                ],
                "Tabs, 3 Dec",
                500,
            )
            .unwrap();
        let saved_group = Some(result.0);
        assert_eq!(result.1, 2);
        let entries = store.list();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].group_id, existing_group);
        assert_eq!(entries[0].title, "Unchanged");
        assert_eq!(entries[0].created_at, 1);
        assert_eq!(entries[1].title, "Latest title");
        assert_eq!(entries[2].title, "https://empty.test/");
        assert!(
            entries[1..]
                .iter()
                .all(|entry| entry.group_id == saved_group && entry.created_at == 500)
        );
        assert_eq!(store.groups().last().unwrap().name, "Tabs, 3 Dec (3)");
        let group_count = store.groups().len();
        assert_eq!(
            store.bookmark_tabs([("https://new.test/", "Already saved")], "Tabs, 3 Dec", 600),
            None
        );
        assert_eq!(
            store.bookmark_tabs([("sc://newtab/", "Internal")], "Tabs, 3 Dec", 600),
            None
        );
        assert_eq!(store.groups().len(), group_count);
    });
    profile.flush().unwrap();
    let expected = profile.data.library.bookmarks.clone();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.library.bookmarks, expected);
    assert_eq!(
        profile.data.bookmarks.len(),
        3,
        "flat compatibility store stays synchronized"
    );
}
