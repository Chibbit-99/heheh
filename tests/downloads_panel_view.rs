use scterra::downloads_panel_view::{
    DownloadControl as Control, ProgressAmount, download_row_view, downloads_panel_view,
};
use scterra::library::{DownloadInfo, DownloadState as State};

fn item(filename: &str, state: State, received_bytes: u64, total_bytes: u64) -> DownloadInfo {
    DownloadInfo {
        id: "fictional".into(),
        url: String::new(),
        filename: filename.into(),
        path: String::new(),
        received_bytes,
        total_bytes,
        state,
        started_at: 0,
        speed: None,
        open_when_done: false,
    }
}

#[test]
fn active_row_distinguishes_visual_width_from_accessible_percent() {
    for (bytes, expected, width) in [(0, 0, 2.0), (250, 25, 25.0), (2000, 100, 100.0)] {
        let entry = item("demo.bin", State::Progressing, bytes, 1000);
        let row = download_row_view(&entry);
        let progress = row.progress.unwrap();
        assert_eq!(progress.label, "demo.bin progress");
        assert_eq!(
            progress.amount,
            ProgressAmount::Determinate {
                aria_percent: expected,
                visual_percent: width,
            }
        );
        assert!(!progress.paused);
        assert_eq!(
            row.controls,
            [
                Control::OpenWhenDone { pressed: false },
                Control::Pause,
                Control::Cancel
            ]
        );
        assert_eq!(row.open_title, None);
        assert!(!row.struck_through);
    }
}

#[test]
fn paused_with_unknown_total_keeps_resume_and_pressed_open_indicator() {
    let mut entry = item("demo.zip", State::Paused, 400, 0);
    entry.open_when_done = true;
    let row = download_row_view(&entry);
    let progress = row.progress.unwrap();
    assert!(progress.paused);
    assert_eq!(progress.amount, ProgressAmount::Indeterminate);
    assert_eq!(row.caption, "400 B · Paused");
    assert_eq!(
        row.controls,
        [
            Control::OpenWhenDone { pressed: true },
            Control::Resume,
            Control::Cancel
        ]
    );
    assert_eq!(
        row.controls[0].accessible_label(row.filename),
        "Open demo.zip when it's done"
    );
}

#[test]
fn completed_picture_has_copy_and_folder_and_non_picture_omits_copy() {
    for (filename, picture) in [
        ("test.PNG", true),
        ("test.svg", false),
        ("test.webp.bak", false),
    ] {
        let entry = item(filename, State::Completed, 100, 100);
        let row = download_row_view(&entry);
        assert_eq!(row.open_title, Some(format!("Open {filename}")));
        assert_eq!(row.caption, "100 B · Done");
        assert_eq!(row.progress, None);
        if picture {
            assert_eq!(row.controls, [Control::CopyImage, Control::ShowInFolder]);
        } else {
            assert_eq!(row.controls, [Control::ShowInFolder]);
        }
    }
}

#[test]
fn cancelled_and_interrupted_rows_are_struck_through_but_differ_on_remove() {
    let entries = [
        item("cancelled.txt", State::Cancelled, 10, 100),
        item("interrupted.txt", State::Interrupted, 10, 100),
    ];
    let panel = downloads_panel_view(&entries);
    assert_eq!(panel.active_count, 0);
    assert!(panel.can_clear_finished);
    assert_eq!(panel.rows[0].caption, "Cancelled");
    assert!(panel.rows[0].controls.is_empty());
    assert_eq!(panel.rows[1].caption, "Failed. Try again from the page.");
    assert_eq!(panel.rows[1].controls, [Control::RemoveFromList]);
    for row in panel.rows {
        assert!(row.struck_through);
        assert_eq!(row.progress, None);
        assert_eq!(row.open_title, None);
    }
}

#[test]
fn panel_retains_order_and_counts_paused_as_active() {
    let empty = downloads_panel_view(&[]);
    assert_eq!(
        empty.empty_message,
        Some("Files you download show here with their progress.")
    );
    assert!(!empty.can_clear_finished);
    let entries = [
        item("<paused>", State::Paused, 20, 100),
        item("live", State::Progressing, 10, 100),
        item("done", State::Completed, 100, 100),
    ];
    assert!(!downloads_panel_view(&entries[..2]).can_clear_finished);
    let panel = downloads_panel_view(&entries);
    assert_eq!(panel.active_count, 2);
    assert!(panel.can_clear_finished);
    assert_eq!(panel.empty_message, None);
    assert_eq!(
        panel
            .rows
            .iter()
            .map(|row| row.filename)
            .collect::<Vec<_>>(),
        ["<paused>", "live", "done"]
    );
}
