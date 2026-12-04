use scterra::profile::{BookmarkTabsResult, Data, Profile, SavedTab};

fn tab(url: &str, title: &str) -> SavedTab {
    SavedTab {
        url: url.into(),
        title: title.into(),
        ..SavedTab::default()
    }
}

#[test]
fn bookmarks_distinct_web_tabs_into_a_new_folder_and_persists() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(dir.path().to_owned()).unwrap();
    profile.toggle_bookmark("https://old.example/", "Existing");
    profile.update_bookmarks(|bookmarks| {
        bookmarks.add_group("Tabs, Dec 3", None);
    });
    let tabs = [
        tab("https://one.example/", "First title"),
        tab("https://old.example/", "A different title"),
        tab("sc://newtab/", "New tab"),
        tab("https://two.example/", ""),
        tab("https://one.example/", "Latest title"),
        tab(
            "sc://reader/?url=https%3A%2F%2Fthree.example%2F",
            "Read later",
        ),
    ];
    assert_eq!(
        profile.bookmark_all_tabs(&tabs, "Dec 3"),
        BookmarkTabsResult::Added {
            folder: "Tabs, Dec 3 (2)".into(),
            added: 3,
            already: 1
        }
    );
    let folders = profile.data.library.bookmarks.groups();
    let folder = folders
        .iter()
        .find(|group| group.name == "Tabs, Dec 3 (2)")
        .unwrap()
        .id;
    let items: Vec<_> = profile
        .data
        .library
        .bookmarks
        .list()
        .into_iter()
        .filter(|item| item.group_id == Some(folder))
        .collect();
    assert_eq!(
        items
            .iter()
            .map(|item| (&*item.url, &*item.title))
            .collect::<Vec<_>>(),
        [
            ("https://one.example/", "Latest title"),
            ("https://two.example/", "https://two.example/"),
            ("https://three.example/", "Read later"),
        ]
    );
    let original = profile
        .data
        .library
        .bookmarks
        .list()
        .into_iter()
        .find(|item| item.url == "https://old.example/")
        .unwrap();
    assert_eq!(original.group_id, None);
    assert_eq!(original.title, "Existing");
    assert_eq!(
        profile.bookmark_all_tabs(&tabs, "Dec 3"),
        BookmarkTabsResult::AlreadyBookmarked
    );
    assert_eq!(
        profile.bookmark_all_tabs(&[tab("sc://settings/", "Settings")], "Dec 3"),
        BookmarkTabsResult::NoWebPages
    );
    profile.flush().unwrap();
    drop(profile);
    let restored = Profile::open(dir.path().to_owned()).unwrap();
    assert_eq!(restored.data.library.bookmarks.groups(), folders);
    assert_eq!(
        restored
            .data
            .library
            .bookmarks
            .list()
            .into_iter()
            .filter(|item| item.group_id == Some(folder))
            .count(),
        3
    );
}

#[test]
fn private_collection_does_not_write_to_the_regular_profile() {
    let dir = tempfile::tempdir().unwrap();
    let mut regular = Profile::open(dir.path().to_owned()).unwrap();
    regular.flush().unwrap();
    let before: Data = regular.data.clone();
    let mut private = Profile::private(&before);
    assert!(matches!(
        private.bookmark_all_tabs(&[tab("https://private.example/", "private")], "Dec 3"),
        BookmarkTabsResult::Added { added: 1, .. }
    ));
    private.flush().unwrap();
    assert_eq!(regular.data, before);
    drop(private);
    drop(regular);
    assert_eq!(Profile::open(dir.path().to_owned()).unwrap().data, before);
}
