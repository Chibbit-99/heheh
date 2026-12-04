use std::fs;

use rusqlite::Connection;
use scterra::library::*;
use scterra::profile::{Profile, Visit};

#[test]
fn ranks_history_and_treats_wildcards_literally() {
    let now = 1_800_000_000_000;
    let mut history = Vec::new();
    assert!(!record_visit(&mut history, "sc://newtab/", "", now));
    assert!(!record_visit(&mut history, "file:///tmp/file", "", now));
    record_visit(&mut history, "https://blog.dev/github-tips", "Tips", now);
    for _ in 0..5 {
        record_visit(&mut history, "https://docs.dev/about-github", "Docs", now);
    }
    record_visit(&mut history, "https://docs.dev/about-github", "", now);
    record_visit(
        &mut history,
        "https://www.github.com/",
        "GitHub",
        now - 30 * 86_400_000,
    );
    let hits = search_history(&history, "GitHub", 8, now);
    assert_eq!(
        hits.iter()
            .map(|entry| entry.title.as_str())
            .collect::<Vec<_>>(),
        ["GitHub", "Docs", "Tips"]
    );
    assert_eq!(hits[1].count, 6);
    record_visit(&mut history, "https://a.dev/100%", "Percent", now);
    record_visit(&mut history, "https://b.dev/1000", "Other", now);
    assert_eq!(search_history(&history, "100%", 8, now)[0].title, "Percent");
    assert_eq!(
        search_history_terms(
            &history,
            &["other".into(), "tips".into()],
            Some(now),
            Some(now + 1),
            5
        )
        .len(),
        2
    );
    assert!(search_history_terms(&history, &["tips".into()], None, Some(now), 5).is_empty());
    assert_eq!(
        forget_site_history(&mut history, "github.com"),
        ["https://www.github.com"]
    );
    assert_eq!(clear_history_since(&mut history, now), 4);
}

#[test]
fn imports_bookmarks_without_replacing_them_and_round_trips_folder_hierarchy() {
    let mut bookmarks = Bookmarks::default();
    bookmarks.toggle("https://docs.example/", "Existing", 1);
    let [first] = bookmarks.list().try_into().unwrap();
    let folder = bookmarks.add_group("Work & Files", None).unwrap();
    let child = bookmarks.add_group("Reports", Some(folder)).unwrap();
    assert!(!bookmarks.move_group(folder, Some(child)));
    bookmarks.set_group(first.id, Some(child));
    let count = bookmarks.import_many(
        [
            ("https://docs.example/", "Duplicate"),
            ("https://new.example/", "New"),
        ],
        2,
    );
    assert_eq!(count, 1);

    let html = bookmarks_html(&bookmarks.list(), &bookmarks.groups(), 2_000);
    let parsed = parse_bookmarks_html(&html).unwrap();
    assert_eq!(parsed.len(), 2);
    let existing = parsed
        .iter()
        .find(|entry| entry.title == "Existing")
        .unwrap();
    assert_eq!(
        existing
            .folder
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>(),
        ["Work & Files", "Reports"]
    );
    assert!(
        parsed
            .iter()
            .find(|entry| entry.title == "New")
            .unwrap()
            .folder
            .is_empty()
    );
    bookmarks.remove_group(child);
    assert_eq!(
        bookmarks
            .list()
            .iter()
            .find(|entry| entry.id == first.id)
            .unwrap()
            .group_id,
        Some(folder)
    );
    assert!(!bookmarks.edit(first.id, "New title", "https://new.example/"));
}

#[test]
fn manages_downloads_and_permissions_and_accepts_existing_profiles() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("profile.json"),
        r#"{"bookmarks":[{"url":"https://example.com/","title":"Saved"}]}"#,
    )
    .unwrap();
    let mut profile = Profile::open(directory.path().to_owned()).unwrap();
    assert_eq!(profile.data.bookmarks[0].title, "Saved");
    assert!(profile.data.library.highlights.list().is_empty());

    let entry = DownloadInfo {
        id: "running".into(),
        url: "https://example.com/file".into(),
        filename: "file".into(),
        path: "/tmp/file".into(),
        received_bytes: 2,
        total_bytes: 8,
        state: DownloadState::Progressing,
        started_at: 17,
        speed: Some(35),
        open_when_done: true,
    };
    profile.data.library.downloads.save(entry.clone());
    profile.data.library.downloads.save(DownloadInfo {
        id: "finished".into(),
        state: DownloadState::Completed,
        ..entry
    });
    profile.data.library.downloads.clear_finished_since(16);
    profile
        .data
        .library
        .values
        .set("bookmark-view", serde_json::json!({"depth":1}));
    profile
        .data
        .library
        .permissions
        .set("https://example.com", "camera", false);
    profile.changed();
    profile.flush().unwrap();
    drop(profile);

    let mut profile = Profile::open(directory.path().to_owned()).unwrap();
    assert_eq!(
        profile.data.library.downloads.list()[0].state,
        DownloadState::Interrupted
    );
    assert_eq!(profile.data.library.downloads.list()[0].speed, None);
    assert_eq!(
        profile.data.library.values.get("bookmark-view"),
        Some(&serde_json::json!({"depth":1}))
    );
    assert_eq!(
        profile
            .data
            .library
            .permissions
            .get("https://example.com", "camera"),
        Some(false)
    );
    profile
        .data
        .library
        .permissions
        .revoke("https://example.com", "camera");
    assert!(profile.data.library.permissions.list().is_empty());
}

#[test]
fn imports_folders_into_existing_profiles_and_tracks_reading_visits() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_owned()).unwrap();
    let url = "https://example.com/story?id=1";
    profile.toggle_bookmark(url, "Saved title");
    let added = profile.import_bookmarks(vec![
        ImportedBookmark {
            url: url.into(),
            title: "Imported title".into(),
            folder: vec!["Work".into()],
        },
        ImportedBookmark {
            url: "https://example.com/story?id=2".into(),
            title: "Imported".into(),
            folder: vec!["Work".into()],
        },
    ]);
    assert_eq!(added, 1);
    let categories = profile.data.library.bookmarks.groups();
    let bookmarks = profile.data.library.bookmarks.list();
    assert_eq!(categories[0].name, "Work");
    assert_eq!(bookmarks[0].title, "Saved title");
    assert_eq!(bookmarks[0].group_id, None);
    assert_eq!(bookmarks[1].group_id, Some(categories[0].id));

    let id = profile
        .data
        .library
        .reading
        .add(url, "Saved story", 0, false)
        .unwrap()
        .id
        .clone();
    assert!(profile.data.library.reading.note_progress(
        "https://example.com/story?id=1&utm_source=feed#part",
        0.505,
        false,
    ));
    assert!(!profile.data.library.reading.note_progress(url, 0.1, false));
    assert_eq!(
        profile.data.library.reading.resume_fraction(&id, false),
        Some(0.51)
    );
    profile.record_visit("https://example.com/story?id=2", "Different story");
    assert!(
        profile
            .data
            .library
            .reading
            .get(&id, false)
            .unwrap()
            .read_at
            .is_none()
    );
    profile.record_visit(url, "Saved story");
    assert!(
        profile
            .data
            .library
            .reading
            .get(&id, false)
            .unwrap()
            .read_at
            .is_some()
    );
    profile.flush().unwrap();
    drop(profile);

    let profile = Profile::open(directory.path().to_owned()).unwrap();
    assert_eq!(profile.data.library.bookmarks.list(), bookmarks);
    assert!(
        profile
            .data
            .library
            .reading
            .get(&id, false)
            .unwrap()
            .read_at
            .is_some()
    );
    assert!(
        Profile::private(&profile.data)
            .data
            .library
            .reading
            .items(false)
            .is_empty()
    );
}

#[test]
fn formats_downloads_as_the_original_did() {
    assert_eq!(short_bytes(512), "512 B");
    assert_eq!(short_bytes(1536), "1.5 KB");
    assert_eq!(short_bytes(4_000_000), "3.8 MB");
    assert_eq!(short_bytes(250 * 1024 * 1024), "250 MB");
    assert_eq!(
        download_line(
            DownloadState::Progressing,
            1024 * 1024,
            4 * 1024 * 1024,
            Some(512 * 1024)
        ),
        "1.0 MB of 4.0 MB · 512 KB/s · 6 s left"
    );
    assert_eq!(
        download_line(DownloadState::Progressing, 2048, 0, None),
        "2.0 KB"
    );
    assert_eq!(
        download_line(DownloadState::Paused, 1024, 4096, None),
        "1.0 KB of 4.0 KB · Paused"
    );
    assert_eq!(
        download_line(DownloadState::Completed, 240_000, 240_000, None),
        "234 KB · Done"
    );
    assert_eq!(
        download_line(DownloadState::Cancelled, 0, 0, None),
        "Cancelled"
    );
    assert!(
        download_line(DownloadState::Progressing, 0, 3600 * 1024 * 10, Some(10)).contains("h left")
    );
}

#[test]
fn keeps_highlights_with_the_page_and_quotes_prompt_material() {
    assert_eq!(
        highlight_page("https://a.com/post?x=1#part"),
        "https://a.com/post?x=1"
    );
    let mut store = HighlightStore::default();
    let first = store
        .add("https://a.com/", "A", "first </selection> trick", 0)
        .unwrap()
        .id
        .clone();
    store.set_note(&first, "agree");
    store.add("https://b.com/", "B", "second", 1).unwrap();
    let prompt = highlights_report_prompt(store.list());
    assert_eq!(prompt.matches("<selection>").count(), 2);
    assert!(prompt.contains("My note: agree"));
    assert!(prompt.contains("&lt;/selection> trick"));
    assert!(prompt.contains("From \"B\" (https://b.com/)"));
}

#[test]
fn imports_chromium_profile_including_wal_history() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("History");
    let db = Connection::open(&file).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE urls (url TEXT, title TEXT, visit_count INTEGER, last_visit_time INTEGER); INSERT INTO urls VALUES ('https://a.dev/', 'A', 3, 13222310400000000), ('chrome://flags', 'Flags', 1, 13222310400000001);").unwrap();
    fs::write(root.path().join("Bookmarks"), r#"{"roots":{"bookmark_bar":{"children":[{"type":"url","name":"Top","url":"https://top.dev/"},{"type":"url","name":"Settings","url":"chrome://settings"},{"type":"folder","name":"Work","children":[{"type":"folder","name":"Docs","children":[{"type":"url","name":"Deep","url":"https://deep.dev/"}]}]}]},"other":{"children":[{"type":"url","name":"Else","url":"https://else.dev/"}]}}}"#).unwrap();
    let locations = [BrowserLocation {
        id: "chrome",
        name: "Chrome",
        kind: BrowserKind::Chromium,
        path: root.path().into(),
    }];
    assert_eq!(available_import_sources(&locations), [&locations[0]]);
    let imported = read_import_source("chrome", &locations).unwrap();
    assert!(imported.bookmarks[0].folder.is_empty());
    assert_eq!(
        imported.bookmarks[1]
            .folder
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>(),
        ["Work", "Docs"]
    );
    assert_eq!(
        imported.bookmarks[2]
            .folder
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>(),
        ["Other bookmarks"]
    );
    assert_eq!(
        imported.history,
        [Visit {
            url: "https://a.dev/".into(),
            title: "A".into(),
            count: 3,
            last_ms: 1_577_836_800_000
        }]
    );
}

#[test]
fn imports_firefox_default_profile_and_preserves_folders() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("abc.default-release");
    fs::create_dir(&profile).unwrap();
    fs::write(
        root.path().join("profiles.ini"),
        "[Install1]\nDefault=abc.default-release/\n[Profile0]\nPath=abc.default-release\n",
    )
    .unwrap();
    let file = profile.join("places.sqlite");
    let db = Connection::open(&file).unwrap();
    db.execute_batch("CREATE TABLE moz_places (id INTEGER, url TEXT, title TEXT, visit_count INTEGER, last_visit_date INTEGER);
        CREATE TABLE moz_bookmarks (id INTEGER, fk INTEGER, type INTEGER, title TEXT, parent INTEGER, guid TEXT);
        INSERT INTO moz_places VALUES (1, 'https://fox.dev/', 'Fox', 2, 1577836800000000), (2, 'place:sort=8', NULL, 0, NULL), (3, 'https://never.dev/', 'Never', 0, NULL);
        INSERT INTO moz_bookmarks VALUES (10, NULL, 2, '', NULL, 'root________'), (11, NULL, 2, 'toolbar', 10, 'toolbar_____'), (12, NULL, 2, 'menu', 10, 'menu________'),
          (13, NULL, 2, 'Recipes', 12, 'recipesguid1'), (14, NULL, 2, 'Bread', 13, 'breadguid123'),
          (1, 1, 1, 'Fox bookmark', 11, 'a'), (2, 2, 1, 'Query', 11, 'b'), (3, 3, 1, 'Never', 14, 'c');").unwrap();
    assert_eq!(firefox_profile(root.path()).unwrap(), Some(profile));
    let imported = read_firefox_places(&file).unwrap();
    assert_eq!(imported.bookmarks.len(), 2);
    assert!(imported.bookmarks[0].folder.is_empty());
    assert_eq!(
        imported.bookmarks[1]
            .folder
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>(),
        ["Bookmarks menu", "Recipes", "Bread"]
    );
    assert_eq!(imported.history[0].last_ms, 1_577_836_800_000);
    assert_eq!(imported.history.len(), 1);
}

#[test]
fn downloads_list_newest_first_and_clears_only_finished() {
    let mut downloads = Downloads::default();
    let entry = |id: &str, started_at: u64, state: DownloadState| DownloadInfo {
        id: id.into(),
        url: "https://a.dev/f.zip".into(),
        filename: "f.zip".into(),
        path: "/tmp/f.zip".into(),
        received_bytes: 1,
        total_bytes: 2,
        state,
        started_at,
        speed: None,
        open_when_done: false,
    };
    downloads.save(entry("old", 1, DownloadState::Progressing));
    downloads.save(entry("new", 3, DownloadState::Completed));
    downloads.save(entry("mid", 2, DownloadState::Paused));
    // Newest first, like ORDER BY started_at DESC.
    assert_eq!(
        downloads
            .list()
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["new", "mid", "old"]
    );
    // Saving the same id replaces it.
    downloads.save(entry("old", 4, DownloadState::Completed));
    assert_eq!(downloads.list().len(), 3);
    assert_eq!(downloads.list()[0].id, "old");
    downloads.clear_finished();
    assert_eq!(
        downloads
            .list()
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["mid"]
    );
    downloads.remove("mid");
    assert!(downloads.list().is_empty());
    // Unfinished downloads become interrupted on the next start.
    downloads.save(entry("x", 1, DownloadState::Progressing));
    downloads.mark_interrupted();
    assert_eq!(downloads.list()[0].state, DownloadState::Interrupted);
}

#[test]
fn permissions_list_is_sorted_by_origin_and_permission() {
    let mut store = scterra::privacy::permissions::PermissionStore::default();
    assert_eq!(store.get("https://a.dev", "camera"), None);
    store.set("https://b.dev", "microphone", true);
    store.set("https://a.dev", "camera", false);
    store.set("https://a.dev", "clipboard", true);
    assert_eq!(store.get("https://a.dev", "camera"), Some(false));
    let listed = store.list();
    assert_eq!(
        listed
            .iter()
            .map(|entry| (entry.origin.as_str(), entry.permission.as_str()))
            .collect::<Vec<_>>(),
        [
            ("https://a.dev", "camera"),
            ("https://a.dev", "clipboard"),
            ("https://b.dev", "microphone"),
        ]
    );
    store.revoke("https://a.dev", "camera");
    assert_eq!(store.get("https://a.dev", "camera"), None);
    assert_eq!(store.list().len(), 2);
}

#[test]
fn shared_library_types_labels_internal_pages_and_bookmark_helpers_match_reference() {
    use serde_json::json;

    let groups = vec![
        BookmarkGroup {
            id: 1,
            name: "Work".into(),
            position: 2,
            parent_id: None,
        },
        BookmarkGroup {
            id: 2,
            name: "Specs".into(),
            position: 0,
            parent_id: Some(1),
        },
        BookmarkGroup {
            id: 3,
            name: "Home".into(),
            position: 4,
            parent_id: None,
        },
    ];
    let tree = folder_tree(&groups);
    assert_eq!(
        tree.iter()
            .map(|(group, depth, path)| (group.id, *depth, path.as_str()))
            .collect::<Vec<_>>(),
        [(1, 0, "Work"), (2, 1, "Work / Specs"), (3, 0, "Home")]
    );

    let bookmarks = vec![
        LibraryBookmark {
            id: 10,
            url: "https://WWW.Example.com/docs/?a=1#frag".into(),
            title: "Docs".into(),
            created_at: 1,
            group_id: None,
            position: 1,
            icon: None,
        },
        LibraryBookmark {
            id: 5,
            url: "https://example.com/docs?a=1".into(),
            title: "Older duplicate".into(),
            created_at: 0,
            group_id: Some(1),
            position: 0,
            icon: None,
        },
    ];
    let on_bar = bar_items(&bookmarks, &groups);
    assert_eq!(on_bar.len(), 3);
    assert!(matches!(on_bar[0], FolderEntry::Bookmark(b) if b.id == 10));
    assert!(matches!(on_bar[1], FolderEntry::Group(g) if g.id == 1));
    assert!(matches!(on_bar[2], FolderEntry::Group(g) if g.id == 3));
    assert_eq!(folder_items(&bookmarks, &groups, Some(1)).len(), 2);

    assert_eq!(
        bookmark_key("https://WWW.Example.com/docs///?a=1#section"),
        "https://example.com/docs?a=1"
    );
    assert_eq!(
        bookmark_key("https://www.example.com/#top"),
        "https://example.com"
    );
    let dupes = duplicate_bookmarks(&bookmarks);
    assert_eq!(dupes.len(), 1);
    assert_eq!(
        dupes[0].iter().map(|entry| entry.id).collect::<Vec<_>>(),
        [5, 10]
    );

    assert_eq!(
        serde_json::to_value(BarItem::Bookmark(7)).unwrap(),
        json!({"kind": "bookmark", "id": 7})
    );
    assert_eq!(
        serde_json::from_value::<BarItem>(json!({"kind": "group", "id": 3})).unwrap(),
        BarItem::Group(3)
    );
    assert_eq!(
        serde_json::to_value(DownloadAction::OpenWhenDone).unwrap(),
        json!("open-when-done")
    );
    assert_eq!(
        serde_json::from_value::<DownloadAction>(json!("copy-image")).unwrap(),
        DownloadAction::CopyImage
    );
    assert!(is_picture_file("photo.JPEG"));
    assert!(is_picture_file("hero.avif"));
    assert!(!is_picture_file("vector.svg"));

    assert_eq!(PERMISSION_LABELS.len(), 6);
    assert_eq!(SitePermission::Camera.label(), "use your camera");
    assert_eq!(SitePermission::Midi.label(), "use MIDI devices");
    assert!(is_app_link_permission("app:mailto"));
    assert!(!is_app_link_permission("app:"));
    assert!(!is_app_link_permission("camera"));
    assert!(!quiet_notification_request(QuietMode::Never, false, 10, 0));
    assert!(quiet_notification_request(QuietMode::Always, true, 0, 10));
    assert!(quiet_notification_request(QuietMode::Auto, false, 0, 10));
    assert!(!quiet_notification_request(QuietMode::Auto, true, 2, 0));
    assert!(quiet_notification_request(QuietMode::Auto, true, 3, 1));
    assert!(!quiet_notification_request(QuietMode::Auto, true, 4, 2));

    let prompt = PermissionPrompt {
        id: 9,
        tab: None,
        origin: "https://example.com".into(),
        permissions: vec![SitePermission::Notifications],
        quiet: true,
    };
    assert_eq!(
        serde_json::to_value(&prompt).unwrap(),
        json!({
            "requestId": 9,
            "origin": "https://example.com",
            "permissions": ["notifications"],
            "quiet": true,
        })
    );

    let names: Vec<&str> = INTERNAL_PAGES
        .into_iter()
        .map(InternalPage::as_str)
        .collect();
    assert_eq!(
        names,
        [
            "settings",
            "ai",
            "assistant",
            "history",
            "bookmarks",
            "passwords",
            "downloads",
            "blocker",
            "tasks",
            "watching",
            "archive",
            "highlights",
            "reading",
            "briefs",
            "focus",
            "flags",
        ]
    );
    assert!(is_internal_page("bookmarks"));
    assert!(!is_internal_page("vpn"));

    let app: WebApp = serde_json::from_value(json!({
        "id": "docs",
        "name": "Docs",
        "url": "https://docs.example.com/",
    }))
    .unwrap();
    assert_eq!(app.name, "Docs");
    assert_eq!(
        serde_json::to_value(BackgroundTaskKind::Brief).unwrap(),
        json!("brief")
    );
    assert!(serde_json::from_value::<BackgroundTaskKind>(json!("code")).is_err());
    assert!(serde_json::from_value::<BackgroundTaskKind>(json!("cloud")).is_err());

    let row: TaskRow = serde_json::from_value(json!({
        "pid": 42,
        "kind": "Tab",
        "name": "Docs",
        "memoryKb": 1024,
        "cpu": 1.5,
        "canEnd": true,
    }))
    .unwrap();
    assert_eq!(row.kind, TaskKind::Tab);
    assert!(row.can_end);

    let check: LinkCheck = serde_json::from_value(json!({
        "url": "https://example.com/404",
        "state": "dead",
        "status": 404,
    }))
    .unwrap();
    assert_eq!(check.state, LinkState::Dead);
}
