use rusqlite::Connection;
use scterra::{
    library::database::{self, SCHEMA_VERSION},
    profile::{DownloadStatus, Profile},
};

fn version(db: &Connection) -> usize {
    db.query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn creates_the_original_schema_and_reopening_is_idempotent() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("browser.db");
    let db = database::open_database(&path).unwrap();
    assert_eq!(version(&db), SCHEMA_VERSION);
    assert_eq!(
        db.query_row("PRAGMA foreign_keys", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    db.execute(
        "INSERT INTO bookmark_groups(name,position) VALUES ('Parent',0)",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO bookmark_groups(name,position,parent_id) VALUES ('Child',1,1)",
        [],
    )
    .unwrap();
    drop(db);
    let db = database::open_database(&path).unwrap();
    assert_eq!(version(&db), SCHEMA_VERSION);
    assert_eq!(
        db.query_row("SELECT name FROM bookmark_groups WHERE id=2", [], |row| row
            .get::<_, String>(0))
            .unwrap(),
        "Child"
    );
}

#[test]
fn failed_migration_rolls_back_and_future_versions_are_not_touched() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE history(url TEXT); PRAGMA user_version=1; CREATE TABLE bookmarks(conflict TEXT);").unwrap();
    assert!(database::migrate(&mut db).is_err());
    assert_eq!(version(&db), 1);
    let kv_tables: i64 = db
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='kv'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        kv_tables, 0,
        "the kv CREATE before the conflict must roll back"
    );
    db.pragma_update(None, "user_version", 100).unwrap();
    assert!(database::migrate(&mut db).is_err());
    assert_eq!(version(&db), 100);
}

#[test]
fn corrupt_json_kv_rows_do_not_hide_valid_values_or_mutate_the_source() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("browser.db");
    let db = database::open_database(&path).unwrap();
    db.execute("INSERT INTO kv VALUES ('bad','{not json')", [])
        .unwrap();
    db.execute(
        "INSERT INTO kv VALUES ('good','{\"deep\":[1,true,null]}')",
        [],
    )
    .unwrap();
    assert_eq!(database::get_value(&db, "bad").unwrap(), None);
    assert_eq!(database::get_value(&db, "missing").unwrap(), None);
    assert_eq!(
        database::get_value(&db, "good").unwrap(),
        Some(serde_json::json!({"deep":[1,true,null]}))
    );
    drop(db);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert!(profile.data.library.values.get("bad").is_none());
    assert_eq!(
        profile.data.library.values.get("good"),
        Some(&serde_json::json!({"deep":[1,true,null]}))
    );
    let source = Connection::open(path).unwrap();
    assert_eq!(
        source
            .query_row("SELECT value FROM kv WHERE key='bad'", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "{not json"
    );
}

#[test]
fn startup_imports_original_records_once_preserving_hierarchy_icons_and_ids() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("browser.db");
    let db = database::open_database(&path).unwrap();
    db.execute_batch(r#"
        INSERT INTO history VALUES ('https://example.test/','Original visit',7,123);
        INSERT INTO bookmark_groups VALUES (9,'Parent',0,NULL);
        INSERT INTO bookmark_groups VALUES (10,'Child',1,9);
        INSERT INTO bookmarks VALUES (11,'https://example.test/','Original bookmark',100,10,2);
        INSERT INTO site_icons VALUES ('example.test','data:image/png;base64,icon');
        INSERT INTO permissions VALUES ('https://example.test','camera',1);
        INSERT INTO permissions VALUES ('https://example.test','microphone',0);
        INSERT INTO downloads VALUES ('original-string-id','https://example.test/file','file.txt','/tmp/file.txt',3,10,'progressing',99);
        INSERT INTO chats VALUES ('conversation','Original title','[{"role":"user","content":"Shown question"}]',101);
        INSERT INTO chats VALUES ('corrupt','Ignored invalid chat','{not-json',102);
    "#).unwrap();
    drop(db);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(directory.path().join("profile.json").is_file());
    assert_eq!(profile.data.history[0].count, 7);
    assert_eq!(profile.data.history[0].last_ms, 123);
    let bookmark = &profile.data.library.bookmarks.list()[0];
    assert_eq!(bookmark.id, 11);
    assert_eq!(bookmark.group_id, Some(10));
    assert_eq!(bookmark.icon.as_deref(), Some("data:image/png;base64,icon"));
    assert_eq!(
        profile.data.library.bookmarks.groups()[1].parent_id,
        Some(9)
    );
    assert_eq!(profile.data.bookmarks[0].title, "Original bookmark");
    assert_eq!(
        profile
            .data
            .library
            .permissions
            .get("https://example.test", "camera"),
        Some(true)
    );
    assert_eq!(
        profile
            .data
            .library
            .permissions
            .get("https://example.test", "microphone"),
        Some(false)
    );
    assert_eq!(profile.data.downloads[0].started_at(), 99);
    assert_eq!(
        profile.data.downloads[0].status,
        DownloadStatus::Interrupted
    );
    assert_eq!(
        profile.data.library.downloads.list()[0].id,
        "original-string-id"
    );
    let chat = profile.data.library.chats.get("conversation").unwrap();
    assert_eq!(chat.summary.title, "Original title");
    assert_eq!(chat.turns[0].message.content, "Shown question");
    assert!(profile.data.library.chats.get("corrupt").is_none());
    profile.data.history.clear();
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert!(
        profile.data.history.is_empty(),
        "do not resurrect deleted imported records"
    );
    let source = Connection::open(path).unwrap();
    assert_eq!(
        source
            .query_row("SELECT count(*) FROM history", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn old_schema_is_upgraded_only_in_the_import_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("browser.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE history(url TEXT PRIMARY KEY,title TEXT NOT NULL,visit_count INTEGER NOT NULL,last_visit INTEGER NOT NULL); PRAGMA user_version=1; INSERT INTO history VALUES ('https://old.test/','Old',2,10);").unwrap();
    drop(db);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.history[0].title, "Old");
    assert_eq!(version(&Connection::open(path).unwrap()), 1);
}

#[test]
fn failed_import_does_not_write_an_empty_profile_over_existing_data() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("browser.db");
    std::fs::write(&path, b"not a sqlite database").unwrap();
    assert!(Profile::open(directory.path().into()).is_err());
    assert!(!directory.path().join("profile.json").exists());
    assert_eq!(std::fs::read(path).unwrap(), b"not a sqlite database");
}

#[test]
fn imports_supported_settings_sessions_and_window_placement_without_dropping_raw_state() {
    let directory = tempfile::tempdir().unwrap();
    let db = database::open_database(&directory.path().join("browser.db")).unwrap();
    let settings = serde_json::json!({
        "theme":"dark", "tabLayout":"horizontal", "addressAutofill":false,
        "startup":"pages", "startupPages":["https://start.test/", "javascript:bad"],
        "homePage":"https://home.test/", "searchEngine":"duckduckgo",
        "crashReports":false, "usageStats":false,
        "sidebarSites":[{"url":"https://side.test/","title":"Saved side site"}],
        "sidebarWidth": 320, "sidebarSiteWidth": 580,
        "siteCss":{"example.test":"p { color: red; }"},
        "hiddenElements":{"example.test":[".ad"]},
        "futurePreference":{"keep":"without interpreting"}
    });
    db.execute(
        "INSERT INTO kv VALUES ('settings',?)",
        [settings.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO kv VALUES ('settings:vertical-default-applied','true')",
        [],
    )
    .unwrap();
    let session = serde_json::json!({
        "tabs":[
            {"url":"https://one.test/","title":"One","entries":[],"entryIndex":0,"pinned":true},
            {"url":"https://two.test/","title":"Two","entries":[],"entryIndex":0}
        ], "activeIndex":1, "split":[0,1], "splitRatio":0.7,
        "bounds":{"x":40,"y":60,"width":900,"height":700}
    });
    db.execute("INSERT INTO kv VALUES ('session',?)", [session.to_string()])
        .unwrap();
    db.execute(
        "INSERT INTO kv VALUES ('session:extra-windows',?)",
        [serde_json::json!([session, {"tabs":"corrupt"}]).to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO kv VALUES ('window','{\"maximized\":true}')",
        [],
    )
    .unwrap();
    drop(db);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(
        profile.data.settings.theme,
        scterra::native_theme::Theme::Dark
    );
    assert!(!profile.data.settings.vertical_tabs);
    assert!(!profile.data.settings.address_autofill);
    assert_eq!(profile.data.settings.sidebar_width, 320);
    assert_eq!(profile.data.settings.sidebar_site_width, 580);
    assert!(!profile.data.settings.restore_session);
    assert!(profile.data.settings.open_startup_pages);
    assert_eq!(profile.data.settings.startup_pages, ["https://start.test/"]);
    assert_eq!(profile.data.settings.home_page, "https://home.test/");
    assert_eq!(
        profile.data.settings.search_template,
        "https://duckduckgo.com/?q=%s"
    );
    assert_eq!(
        profile.data.settings.sidebar_sites[0].title,
        "Saved side site"
    );
    assert_eq!(
        profile.data.settings.site_appearance.css("example.test"),
        "p { color: red; }"
    );
    assert_eq!(
        profile
            .data
            .settings
            .site_appearance
            .hidden_count("example.test"),
        1
    );
    assert_eq!(profile.data.windows.len(), 2);
    assert_eq!(profile.data.windows[0].active, 1);
    assert_eq!(profile.data.windows[0].split, Some([0, 1]));
    assert_eq!(profile.data.windows[0].split_ratio, Some(0.7));
    assert!(profile.data.windows[0].maximized);
    assert!(profile.data.windows[0].tabs[0].pinned);
    assert_eq!(profile.data.windows[0].bounds.unwrap().x, 40);
    assert_eq!(
        profile.data.library.values.get("settings").unwrap()["futurePreference"],
        settings["futurePreference"]
    );
}

#[test]
fn legacy_vertical_migration_runs_once_and_invalid_settings_do_not_replace_defaults() {
    let directory = tempfile::tempdir().unwrap();
    let db = database::open_database(&directory.path().join("browser.db")).unwrap();
    db.execute("INSERT INTO kv VALUES ('settings','{\"tabLayout\":\"horizontal\",\"theme\":5,\"usageStats\":\"true\"}')", []).unwrap();
    drop(db);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(profile.data.settings.vertical_tabs);
    assert_eq!(
        profile.data.settings.theme,
        scterra::native_theme::Theme::System
    );
    assert!(!profile.data.settings.usage_stats);
    assert_eq!(
        profile
            .data
            .library
            .values
            .get("settings:vertical-default-applied"),
        Some(&serde_json::json!(true))
    );
    profile.data.settings.vertical_tabs = false;
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    assert!(
        !Profile::open(directory.path().into())
            .unwrap()
            .data
            .settings
            .vertical_tabs
    );
}

#[test]
fn filtering_invalid_legacy_tabs_remaps_active_and_split_indices() {
    let directory = tempfile::tempdir().unwrap();
    let db = database::open_database(&directory.path().join("browser.db")).unwrap();
    let tab =
        |url| serde_json::json!({"url": url, "title": "Saved", "entries": [], "entryIndex": 0});
    let session = serde_json::json!({
        "tabs": [tab("javascript:bad"), tab("https://one.test/"), tab("https://two.test/")],
        "activeIndex": 1, "split": [1, 2]
    });
    db.execute("INSERT INTO kv VALUES ('session',?)", [session.to_string()])
        .unwrap();
    drop(db);
    let profile = Profile::open(directory.path().into()).unwrap();
    let restored = &profile.data.windows[0];
    assert_eq!(restored.tabs.len(), 2);
    assert_eq!(restored.active, 0);
    assert_eq!(restored.tabs[restored.active].url, "https://one.test/");
    assert_eq!(restored.split, Some([0, 1]));
    assert_eq!(profile.data.library.values.get("session"), Some(&session));
}

#[test]
fn imports_supported_notification_quiet_modes_and_retains_unmapped_focus_policy() {
    for (mode, expected) in [("always", true), ("never", false), ("focus", false)] {
        let directory = tempfile::tempdir().unwrap();
        let db = database::open_database(&directory.path().join("browser.db")).unwrap();
        let raw = serde_json::json!({"notificationQuiet":mode});
        db.execute("INSERT INTO kv VALUES ('settings',?)", [raw.to_string()])
            .unwrap();
        drop(db);
        let mut profile = Profile::open(directory.path().into()).unwrap();
        assert_eq!(profile.data.settings.hold_notifications, expected);
        assert_eq!(profile.data.library.values.get("settings"), Some(&raw));
        profile.changed();
        profile.flush().unwrap();
        drop(profile);
        assert_eq!(
            Profile::open(directory.path().into())
                .unwrap()
                .data
                .settings
                .hold_notifications,
            expected
        );
    }
}
