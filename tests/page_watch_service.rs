use scterra::{
    profile::Profile,
    watch::{
        MAX_WATCHES, PageWatch, Reading, WatchInterval,
        service::{MAX_READING_BYTES, WatchError, WatchService},
    },
};
use serde_json::json;

const ADDRESS: &str = "https://shop.example/widget";
const WATCH_KEY: &str = "watch:pages";

#[test]
fn baseline_change_seen_and_remove_survive_real_profile_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    let mut profile = Profile::open(path.to_path_buf()).unwrap();
    profile
        .data
        .library
        .values
        .set("fixture:unrelated", json!(17));
    let mut service = WatchService::new(&mut profile).unwrap();
    let watch = service.add(ADDRESS, "Widget", Some("#stock")).unwrap();
    assert_eq!(watch.every_minutes, WatchInterval::Hourly);
    assert_eq!(
        service.due_ids(0).unwrap().as_slice(),
        std::slice::from_ref(&watch.id)
    );
    assert_eq!(
        service
            .add(ADDRESS, "Changed title", Some("#stock"))
            .unwrap(),
        watch
    );
    drop(profile);

    let mut profile = Profile::open(path.to_path_buf()).unwrap();
    let mut service = WatchService::new(&mut profile).unwrap();
    assert_eq!(
        service.list().unwrap().as_slice(),
        std::slice::from_ref(&watch)
    );
    let ticket = service.begin_check(&watch.id).unwrap().unwrap();
    assert_eq!(ticket.url(), ADDRESS);
    assert_eq!(ticket.selector(), Some("#stock"));
    assert_eq!(
        service
            .finish_check(ticket, Ok(Some("Out of stock")), 100)
            .unwrap(),
        Some(Reading::Unchanged)
    );
    assert!(service.due_ids(3_600_099).unwrap().is_empty());
    assert_eq!(
        service.due_ids(3_600_100).unwrap().as_slice(),
        std::slice::from_ref(&watch.id)
    );
    drop(profile);

    let mut profile = Profile::open(path.to_path_buf()).unwrap();
    let mut service = WatchService::new(&mut profile).unwrap();
    let ticket = service.begin_check(&watch.id).unwrap().unwrap();
    assert_eq!(
        service
            .finish_check(ticket, Ok(Some("Back in stock")), 3_600_100)
            .unwrap(),
        Some(Reading::Changed {
            notification: Some("Back in stock".into()),
        })
    );
    drop(profile);

    let mut profile = Profile::open(path.to_path_buf()).unwrap();
    let mut service = WatchService::new(&mut profile).unwrap();
    assert!(service.list().unwrap()[0].unseen);
    assert!(!service.mark_seen(Some("unknown")).unwrap());
    assert!(service.mark_seen(None).unwrap());
    drop(profile);

    let mut profile = Profile::open(path.to_path_buf()).unwrap();
    let mut service = WatchService::new(&mut profile).unwrap();
    assert!(!service.list().unwrap()[0].unseen);
    assert!(!service.mark_seen(Some(&watch.id)).unwrap());
    assert!(service.remove(&watch.id).unwrap());
    drop(profile);

    let mut profile = Profile::open(path.to_path_buf()).unwrap();
    let service = WatchService::new(&mut profile).unwrap();
    assert!(service.list().unwrap().is_empty());
    assert_eq!(
        profile.data.library.values.get("fixture:unrelated"),
        Some(&json!(17))
    );
}

#[test]
fn concurrent_receipts_cannot_replay_or_resurrect_an_older_identity() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let mut service = WatchService::new(&mut profile).unwrap();
    let first = service.add(ADDRESS, "Widget", None).unwrap();
    let older = service.begin_check(&first.id).unwrap().unwrap();
    let winner = service.begin_check(&first.id).unwrap().unwrap();
    assert_eq!(
        service
            .finish_check(winner, Ok(Some("Baseline")), 2)
            .unwrap(),
        Some(Reading::Unchanged)
    );
    assert_eq!(
        service.finish_check(older, Ok(Some("Stale")), 3).unwrap(),
        None
    );
    let old = service.begin_check(&first.id).unwrap().unwrap();
    assert!(service.remove(&first.id).unwrap());
    let replacement = service.add(ADDRESS, "Widget", None).unwrap();
    let neighbor = service.add(ADDRESS, "Selector", Some("#stock")).unwrap();
    assert_ne!(first.id, replacement.id);
    assert_eq!(
        service.finish_check(old, Ok(Some("Stale")), 4).unwrap(),
        None
    );
    assert_eq!(service.list().unwrap(), [replacement, neighbor]);
}

#[test]
fn rejects_invalid_inputs_and_bounds_receipts_before_writing() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let mut service = WatchService::new(&mut profile).unwrap();
    assert!(matches!(
        service.add("file:///not-a-page", "Widget", None),
        Err(WatchError::InvalidWatch)
    ));
    assert!(matches!(
        service.add(ADDRESS, "Widget", Some("")),
        Err(WatchError::InvalidWatch)
    ));
    assert!(matches!(service.due_ids(-1), Err(WatchError::InvalidTime)));
    let watch = service.add(ADDRESS, "Widget", None).unwrap();
    let too_big = "x".repeat(MAX_READING_BYTES + 1);
    let ticket = service.begin_check(&watch.id).unwrap().unwrap();
    assert!(matches!(
        service.finish_check(ticket, Ok(Some(too_big.as_str())), 1),
        Err(WatchError::InvalidReading)
    ));
    let ticket = service.begin_check(&watch.id).unwrap().unwrap();
    assert!(matches!(
        service.finish_check(ticket, Err(""), 1),
        Err(WatchError::InvalidReading)
    ));
    assert_eq!(
        service.list().unwrap().as_slice(),
        std::slice::from_ref(&watch)
    );

    let ticket = service.begin_check(&watch.id).unwrap().unwrap();
    assert_eq!(
        service.finish_check(ticket, Err("Unavailable"), 5).unwrap(),
        Some(Reading::Unchanged)
    );
    let ticket = service.begin_check(&watch.id).unwrap().unwrap();
    assert!(matches!(
        service.finish_check(ticket, Ok(Some("Too old")), 5),
        Err(WatchError::InvalidTime)
    ));
    let failed = &service.list().unwrap()[0];
    assert_eq!(failed.last_checked_at, Some(5));
    assert_eq!(failed.error.as_deref(), Some("Unavailable"));

    let ticket = service.begin_check(&watch.id).unwrap().unwrap();
    assert_eq!(
        service
            .finish_check(ticket, Ok(Some("Baseline")), 6)
            .unwrap(),
        Some(Reading::Unchanged)
    );
    assert_eq!(service.list().unwrap()[0].error, None);
}

#[test]
fn list_cap_and_invalid_store_preserve_prior_records() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let seeded: Vec<_> = (0..MAX_WATCHES)
        .map(|index| {
            PageWatch::new(
                format!("fixture-{index}"),
                &format!("https://shop.example/item/{index}"),
                "Fixture",
                None,
            )
            .unwrap()
        })
        .collect();
    profile.data.library.values.set(WATCH_KEY, json!(seeded));
    profile.changed();
    profile.flush().unwrap();
    let mut service = WatchService::new(&mut profile).unwrap();
    assert!(matches!(
        service.add(ADDRESS, "Widget", None),
        Err(WatchError::ListFull)
    ));
    assert_eq!(service.list().unwrap(), seeded);

    let invalid = json!([&seeded[0], &seeded[0]]);
    profile.data.library.values.set(WATCH_KEY, invalid.clone());
    let mut service = WatchService::new(&mut profile).unwrap();
    assert!(matches!(
        service.add(ADDRESS, "Widget", None),
        Err(WatchError::InvalidStore)
    ));
    assert_eq!(profile.data.library.values.get(WATCH_KEY), Some(&invalid));
}

#[test]
fn private_profiles_are_rejected_and_failed_saves_are_retryable() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    let mut private = Profile::private(&profile.data);
    assert!(matches!(
        WatchService::new(&mut private),
        Err(WatchError::PrivateProfile)
    ));
    assert!(private.data.library.values.get(WATCH_KEY).is_none());
    let file = directory.path().join("profile.json");
    std::fs::create_dir(&file).unwrap();
    let mut service = WatchService::new(&mut profile).unwrap();
    assert!(matches!(
        service.add(ADDRESS, "Widget", None),
        Err(WatchError::Save(_))
    ));
    assert!(service.list().unwrap().is_empty());
    std::fs::remove_dir(file).unwrap();
    let watch = service.add(ADDRESS, "Widget", None).unwrap();
    drop(profile);

    let mut profile = Profile::open(directory.path().to_path_buf()).unwrap();
    assert_eq!(
        WatchService::new(&mut profile).unwrap().list().unwrap(),
        [watch]
    );
}
