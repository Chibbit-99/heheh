use jiff::{ToSpan, civil::Date};
use scterra::{
    privacy::stats::{FLUSH_MS, PRIVACY_STATS_KEY, store::PrivacyStatsStore},
    profile::Profile,
};
use serde_json::json;
use std::{
    fs, io,
    time::{Duration, Instant},
};

fn today() -> Date {
    Date::new(2026, 4, 2).unwrap()
}

#[test]
fn first_tick_writes_only_hosts_and_last_fourteen_calendar_days() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    let file = path.join("profile.json");
    let mut profile = Profile::open(path.to_path_buf()).unwrap();
    profile.data.library.values.set("fixture:other", json!(17));
    let started = Instant::now();
    let mut store = PrivacyStatsStore::open(&mut profile, started).unwrap();
    for offset in 0..16 {
        store
            .note_banner(today().saturating_sub(offset.days()))
            .unwrap();
    }
    store.note_banner(today().saturating_add(1.days())).unwrap();
    store
        .note_blocked(today(), Some("www.TRACKER.example"))
        .unwrap();
    for non_host in [
        "chrome://settings",
        "https://secret.example/path?q=private",
        "tracker.example:8443",
        "tracker.example/account",
        "tracker.example#part",
        "tracker.example?query",
        "name@tracker.example",
    ] {
        store.note_blocked(today(), Some(non_host)).unwrap();
    }
    assert_eq!(store.week(today()).blocked, 8);
    assert_eq!(store.week(today()).banners, 7);
    assert!(!file.exists());
    assert!(
        !store
            .on_tick(started + Duration::from_millis(FLUSH_MS - 1), today())
            .unwrap()
    );
    assert!(!file.exists());
    assert!(
        store
            .on_tick(started + Duration::from_millis(FLUSH_MS), today())
            .unwrap()
    );
    drop(profile);

    let serialized = fs::read_to_string(&file).unwrap();
    for fixture in [
        "secret.example",
        "q=private",
        ":8443",
        "tracker.example/account",
        "tracker.example#part",
        "tracker.example?query",
        "name@tracker.example",
    ] {
        assert!(!serialized.contains(fixture));
    }
    let mut profile = Profile::open(path.to_path_buf()).unwrap();
    assert_eq!(
        profile.data.library.values.get("fixture:other"),
        Some(&json!(17))
    );
    let saved = profile.data.library.values.get(PRIVACY_STATS_KEY).unwrap();
    assert_eq!(saved.as_object().unwrap().len(), 14);
    assert_eq!(
        saved["2026-04-02"],
        json!({"blocked":8,"banners":1,"hosts":{"tracker.example":1}})
    );
    assert!(saved.get("2026-03-20").is_some());
    assert!(saved.get("2026-03-19").is_none());
    assert!(saved.get("2026-04-03").is_none());
    let store = PrivacyStatsStore::open(&mut profile, started).unwrap();
    assert_eq!(store.week(today()).top_hosts[0].host, "tracker.example");
    assert_eq!(store.week(today()).blocked, 8);
}

#[test]
fn late_tick_keeps_the_original_phase_and_shutdown_flushes_dirty_counts() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let start = Instant::now();
    let mut store = PrivacyStatsStore::open(&mut profile, start).unwrap();
    store.note_blocked(today(), None).unwrap();
    let late = start + Duration::from_millis(3 * FLUSH_MS + 25_500);
    assert!(store.on_tick(late, today()).unwrap());
    assert_eq!(
        store.next_flush_in(late),
        Some(Duration::from_millis(4_500))
    );
    assert!(!store.on_tick(late, today()).unwrap());
    assert!(
        !store
            .on_tick(start + Duration::from_millis(4 * FLUSH_MS), today())
            .unwrap()
    );

    store.note_banner(today()).unwrap();
    assert!(store.flush_on_shutdown(today()).unwrap());
    assert!(!store.flush_on_shutdown(today()).unwrap());
    drop(profile);

    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let store = PrivacyStatsStore::open(&mut profile, start).unwrap();
    assert_eq!(store.week(today()).blocked, 1);
    assert_eq!(store.week(today()).banners, 1);
    assert!(store.week(today()).top_hosts.is_empty());
}

#[test]
fn failed_atomic_write_retains_pending_counts_until_next_tick() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let file = directory.path().join("profile.json");
    fs::create_dir(&file).unwrap();
    let start = Instant::now();
    let mut store = PrivacyStatsStore::open(&mut profile, start).unwrap();
    store.note_blocked(today(), Some("retry.example")).unwrap();
    assert!(
        store
            .on_tick(start + Duration::from_millis(FLUSH_MS), today())
            .is_err()
    );
    assert_eq!(store.week(today()).blocked, 1);
    fs::remove_dir(file).unwrap();
    assert!(
        !store
            .on_tick(start + Duration::from_millis(FLUSH_MS), today())
            .unwrap()
    );
    assert!(
        store
            .on_tick(start + Duration::from_millis(2 * FLUSH_MS), today())
            .unwrap()
    );
    drop(profile);

    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let store = PrivacyStatsStore::open(&mut profile, start).unwrap();
    assert_eq!(store.week(today()).blocked, 1);
    assert_eq!(store.week(today()).top_hosts[0].count, 1);
}

#[test]
fn private_profiles_are_rejected_without_reading_their_store() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let start = Instant::now();
    let mut store = PrivacyStatsStore::open(&mut profile, start).unwrap();
    store.note_blocked(today(), Some("normal.example")).unwrap();
    store.flush_on_shutdown(today()).unwrap();
    let file = directory.path().join("profile.json");
    let before = fs::read(&file).unwrap();

    let mut private = Profile::private(&profile.data);
    assert!(private.data.library.values.get(PRIVACY_STATS_KEY).is_none());
    private
        .data
        .library
        .values
        .set(PRIVACY_STATS_KEY, json!("fixture malformed"));
    assert_eq!(
        PrivacyStatsStore::open(&mut private, start)
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(fs::read(file).unwrap(), before);
}

#[test]
fn caps_hosts_but_keeps_counting_already_known_hosts() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let mut store = PrivacyStatsStore::open(&mut profile, Instant::now()).unwrap();
    for index in 0..45 {
        store
            .note_blocked(today(), Some(&format!("host-{index}.example")))
            .unwrap();
    }
    store
        .note_blocked(today(), Some("www.host-0.example"))
        .unwrap();
    assert_eq!(store.week(today()).blocked, 46);
    assert_eq!(store.week(today()).top_hosts[0].count, 2);
    store.flush_on_shutdown(today()).unwrap();
    let counts = profile.data.library.values.get(PRIVACY_STATS_KEY).unwrap();
    assert_eq!(counts["2026-04-02"]["hosts"].as_object().unwrap().len(), 40);
    assert_eq!(counts["2026-04-02"]["hosts"]["host-0.example"], 2);
    assert!(
        counts["2026-04-02"]["hosts"]
            .get("host-44.example")
            .is_none()
    );
}

#[test]
fn rejects_malformed_or_non_host_snapshots_without_rewriting_them() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    for invalid in [
        json!({"2026-04-02":{"blocked":1,"banners":0,"hosts":{"tracker.example/path":1}}}),
        json!({"2026-04-02":{"blocked":1,"banners":0,"hosts":{"tracker.example":2}}}),
        json!({"2026-04-02":{"blocked":1,"banners":0,"hosts":{},"extra":"fixture"}}),
        json!({"not-a-date":{"blocked":1,"banners":0,"hosts":{}}}),
        json!({"2026-04-02":{"blocked":u64::MAX,"banners":0,"hosts":{}}}),
    ] {
        profile
            .data
            .library
            .values
            .set(PRIVACY_STATS_KEY, invalid.clone());
        assert_eq!(
            PrivacyStatsStore::open(&mut profile, Instant::now())
                .err()
                .unwrap()
                .kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            profile.data.library.values.get(PRIVACY_STATS_KEY),
            Some(&invalid)
        );
    }
    assert!(!directory.path().join("profile.json").exists());
}
