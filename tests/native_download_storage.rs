//! The profile record/update path used by CEF, not just the portable repository.
use scterra::profile::{Data, Download, DownloadStatus, Profile};

fn download(id: u32, started: u64, status: DownloadStatus) -> Download {
    Download {
        id,
        repository_id: None,
        url: "https://example.test/file".into(),
        name: "file.txt".into(),
        path: "/tmp/file.txt".into(),
        received: 1,
        total: Some(10),
        status,
        changed_ms: started,
        started_ms: started,
        speed: Some(2),
        open_when_done: false,
    }
}

#[test]
fn progress_pause_resume_and_completion_keep_the_original_start_time() {
    let mut record = download(1, 100, DownloadStatus::Running);
    record.open_when_done = true;
    for (time, status) in [
        (200, DownloadStatus::Running),
        (300, DownloadStatus::Paused),
        (400, DownloadStatus::Running),
        (500, DownloadStatus::Complete),
    ] {
        assert_eq!(
            record.update(download(1, time, status)),
            status == DownloadStatus::Complete
        );
        assert_eq!(record.started_at(), 100);
        assert_eq!(record.changed_ms, time);
        assert_eq!(record.open_when_done, status.active());
    }
    assert!(!record.update(download(1, 600, DownloadStatus::Complete)));
    assert_eq!(record.started_at(), 100);
}

#[test]
fn clear_range_uses_start_not_completion_and_preserves_active_transfers() {
    let mut old = download(1, 99, DownloadStatus::Running);
    old.update(download(1, 200, DownloadStatus::Complete));
    let mut data = Data {
        downloads: vec![
            old,
            download(2, 100, DownloadStatus::Complete),
            download(3, 101, DownloadStatus::Cancelled),
            download(4, 102, DownloadStatus::Interrupted),
            download(5, 103, DownloadStatus::Paused),
            download(6, 104, DownloadStatus::Running),
        ],
        ..Default::default()
    };
    assert_eq!(data.clear_finished_downloads_since(100), 3);
    assert_eq!(
        data.downloads
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
        [1, 5, 6]
    );
    assert_eq!(data.clear_finished_downloads_since(0), 1);
    assert_eq!(data.downloads.len(), 2);
}

#[test]
fn restart_preserves_start_time_but_discards_transient_controls_and_speed() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    let mut record = download(1, 10, DownloadStatus::Running);
    record.open_when_done = true;
    record.update(download(1, 50, DownloadStatus::Running));
    profile.data.downloads.push(record);
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    let record = &profile.data.downloads[0];
    assert_eq!(record.started_at(), 10);
    assert_eq!(record.changed_ms, 50);
    assert_eq!(record.status, DownloadStatus::Interrupted);
    assert_eq!(record.speed, None);
    assert!(!record.open_when_done);
}

#[test]
fn legacy_records_use_the_last_known_time_until_updated_then_keep_it() {
    let mut legacy: Download = serde_json::from_value(serde_json::json!({
        "id": 1, "url": "https://example.test/file", "name": "file.txt",
        "path": "/tmp/file.txt", "received": 1, "total": 10,
        "status": "Running", "changed_ms": 42
    }))
    .unwrap();
    assert_eq!(legacy.started_at(), 42);
    legacy.update(download(1, 100, DownloadStatus::Complete));
    assert_eq!(legacy.started_ms, 42);
    assert_eq!(legacy.changed_ms, 100);
    let mut data = Data {
        downloads: vec![legacy],
        ..Default::default()
    };
    assert_eq!(data.clear_finished_downloads_since(43), 0);
    assert_eq!(data.clear_finished_downloads_since(42), 1);
}

#[test]
fn native_progress_repository_reload_and_clear_use_one_stable_record() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    let mut record = download(1, 10, DownloadStatus::Running);
    record.repository_id = Some("legacy-download-uuid".into());
    assert_eq!(profile.data.update_download(record), (true, false));
    assert_eq!(
        profile
            .data
            .update_download(download(1, 99, DownloadStatus::Paused)),
        (true, false)
    );
    assert_eq!(profile.data.library.downloads.list().len(), 1);
    let repo = profile.data.library.downloads.list()[0];
    assert_eq!(repo.id, "legacy-download-uuid");
    assert_eq!(repo.started_at, 10);
    assert_eq!(repo.state, scterra::library::DownloadState::Paused);
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(
        profile.data.library.downloads.list()[0].state,
        scterra::library::DownloadState::Interrupted
    );
    assert_eq!(
        profile
            .data
            .update_download(download(1, 100, DownloadStatus::Complete)),
        (true, false)
    );
    assert_eq!(profile.data.library.downloads.list()[0].started_at, 10);
    assert_eq!(profile.data.clear_finished_downloads_since(11), 0);
    assert_eq!(profile.data.library.downloads.list().len(), 1);
    assert_eq!(profile.data.clear_finished_downloads_since(10), 1);
    assert!(profile.data.library.downloads.list().is_empty());
}

#[test]
fn native_removal_never_removes_active_transfers_or_a_different_repository_id() {
    let mut data = Data::default();
    data.update_download(download(1, 10, DownloadStatus::Running));
    data.update_download(download(2, 20, DownloadStatus::Complete));
    assert!(!data.remove_download(1));
    assert!(data.remove_download(2));
    assert_eq!(data.library.downloads.list().len(), 1);
    assert_eq!(data.library.downloads.list()[0].id, "native:1");
}

#[test]
fn engine_start_times_use_unix_milliseconds_and_unset_values_fall_back() {
    assert_eq!(
        Download::start_from_chromium(11_644_473_600_123_456, 900),
        123
    );
    for unset in [0, -1, i64::MIN, 11_644_473_600_000_000] {
        assert_eq!(Download::start_from_chromium(unset, 900), 900);
    }
}

#[test]
fn clearing_repository_only_records_is_reported_so_native_callers_persist_it() {
    let mut data = Data::default();
    data.library
        .downloads
        .save(download(7, 10, DownloadStatus::Complete).repository_record());
    assert_eq!(data.clear_finished_downloads_since(0), 1);
    assert!(data.library.downloads.list().is_empty());
}

#[test]
fn native_downloads_page_shows_newest_five_hundred_without_deleting_older_records() {
    let downloads = (1..=501)
        .rev()
        .map(|id| download(id, u64::from(id), DownloadStatus::Complete))
        .collect::<Vec<_>>();
    let html = scterra::internal_pages::downloads::render(&downloads, None, "");
    assert_eq!(html.matches("aria-label=\"Rename\"").count(), 500);
    assert!(!html.contains("id=1&amp;action="));
    assert!(html.contains("id=501&amp;action="));
    assert_eq!(downloads.len(), 501);
}

#[test]
fn date_range_clear_matches_the_original_visible_bound_but_clear_finished_is_unbounded() {
    let mut data = Data::default();
    for id in 1..=502 {
        data.update_download(download(
            id,
            u64::from(id),
            if id == 502 {
                DownloadStatus::Paused
            } else {
                DownloadStatus::Complete
            },
        ));
    }
    // The newest 500 includes the active row, and never touches rows 1 and 2.
    assert_eq!(data.clear_finished_downloads_since(0), 499);
    assert_eq!(
        data.downloads
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
        [1, 2, 502]
    );
    assert_eq!(data.library.downloads.list().len(), 3);
    assert_eq!(data.clear_finished_downloads(), 2);
    assert_eq!(data.downloads[0].id, 502);
    assert_eq!(data.library.downloads.list()[0].id, "native:502");
}
