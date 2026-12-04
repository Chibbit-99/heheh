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
