use scterra::download_text::DownloadState;
use scterra::task_snapshot::{
    DownloadSample, ProcessMetric, TabSample, TaskKind, ViewSample, task_snapshot,
};
use serde_json::json;

fn renderer(pid: u32, memory_kb: u64) -> ProcessMetric<'static> {
    ProcessMetric {
        pid,
        memory_kb,
        process_type: "Tab",
        name: "",
        service_name: "",
        cpu: 0.0,
    }
}

#[test]
fn groups_same_process_tabs_uses_title_fallback_and_counts_sleeping_tabs() {
    let metrics = [renderer(10, 100), renderer(15, 800)];
    let tabs = [
        TabSample {
            pid: 10,
            title: "First",
            url: "https://example.test/",
        },
        TabSample {
            pid: 15,
            title: "Second",
            url: "https://example.test/2",
        },
        TabSample {
            pid: 10,
            title: "",
            url: "file:///synthetic/note.txt",
        },
        TabSample {
            pid: 17,
            title: "No metric",
            url: "https://example.test/missing",
        },
    ];
    let snapshot = task_snapshot(&metrics, &tabs, &[], &[3, 2], &[]);
    assert_eq!(snapshot.sleeping, 5);
    assert_eq!(snapshot.rows.len(), 2);
    assert_eq!(snapshot.rows[0].pid, 15);
    assert_eq!(snapshot.rows[1].kind, TaskKind::Tab);
    assert_eq!(snapshot.rows[1].name, "First, file:///synthetic/note.txt");
    assert!(snapshot.rows[1].can_end);
}

#[test]
fn internal_invalid_shared_and_system_processes_are_not_endable() {
    let metrics = [
        renderer(0, 100),
        renderer(1, 100),
        renderer(2, 100),
        renderer(3, 100),
        ProcessMetric {
            process_type: "Browser",
            ..renderer(4, 100)
        },
    ];
    let tabs = [
        TabSample {
            pid: 0,
            title: "Unassigned",
            url: "https://example.test/",
        },
        TabSample {
            pid: 1,
            title: "Web",
            url: "https://example.test/",
        },
        TabSample {
            pid: 1,
            title: "Settings",
            url: "sc://settings/",
        },
        TabSample {
            pid: 2,
            title: "Shared",
            url: "https://example.test/",
        },
        TabSample {
            pid: 3,
            title: "Invalid",
            url: "http://",
        },
        TabSample {
            pid: 4,
            title: "Browser",
            url: "https://example.test/",
        },
    ];
    let views = [ViewSample {
        pid: 2,
        title: "",
        url: "file:///fixture/overlay.html#menu",
    }];
    let snapshot = task_snapshot(&metrics, &tabs, &views, &[], &[]);
    assert_eq!(
        snapshot.rows.iter().map(|row| row.pid).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
    assert!(snapshot.rows.iter().all(|row| !row.can_end));
}

#[test]
fn labels_native_ui_extensions_and_system_views_using_typed_kinds() {
    let metrics = [
        renderer(1, 0),
        renderer(2, 0),
        renderer(3, 0),
        renderer(4, 0),
        ProcessMetric {
            process_type: "GPU",
            ..renderer(5, 0)
        },
        ProcessMetric {
            process_type: "Utility",
            service_name: "Network service",
            ..renderer(6, 0)
        },
        ProcessMetric {
            process_type: "Utility",
            service_name: "Network service",
            name: "Priority",
            ..renderer(7, 0)
        },
        ProcessMetric {
            process_type: "Mystery",
            ..renderer(8, 0)
        },
    ];
    let views = [
        ViewSample {
            pid: 1,
            title: "Unused",
            url: "file:///fixture/overlay.html?theme=light",
        },
        ViewSample {
            pid: 2,
            title: "Unused",
            url: "file:///fixture/index.html",
        },
        ViewSample {
            pid: 3,
            title: "Browser interface",
            url: "chrome-extension://sample/pane.html",
        },
        ViewSample {
            pid: 4,
            title: "",
            url: "devtools://devtools/",
        },
    ];
    let snap = task_snapshot(&metrics, &[], &views, &[], &[]);
    let names: Vec<_> = snap
        .rows
        .iter()
        .map(|row| (row.kind, row.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            (TaskKind::Browser, "Popups and menus"),
            (TaskKind::Browser, "Browser interface"),
            (TaskKind::Extension, "Browser interface"),
            (TaskKind::Extension, "Extension"),
            (TaskKind::System, "Graphics"),
            (TaskKind::System, "Network service"),
            (TaskKind::System, "Priority"),
            (TaskKind::System, "Mystery")
        ]
    );
    assert!(snap.rows.iter().all(|row| !row.can_end));
}

#[test]
fn active_downloads_have_pause_unknown_size_and_rounded_progress() {
    let sample = |filename, state, received_bytes, total_bytes| DownloadSample {
        filename,
        state,
        received_bytes,
        total_bytes,
    };
    let downloads = [
        sample("known", DownloadState::Progressing, 1, 8),
        sample("unknown", DownloadState::Progressing, 0, 0),
        sample("overreported", DownloadState::Progressing, u64::MAX, 2),
        sample("paused", DownloadState::Paused, 1, 8),
        sample("complete", DownloadState::Completed, 100, 100),
        sample("interrupted", DownloadState::Interrupted, 1, 8),
    ];
    let info = task_snapshot(&[], &[], &[], &[], &downloads);
    assert_eq!(
        info.background
            .iter()
            .map(|item| item.detail.as_str())
            .collect::<Vec<_>>(),
        [
            "Downloading, 13%",
            "Downloading",
            "Downloading, 100%",
            "Paused"
        ]
    );
    assert_eq!(
        serde_json::to_value(&info.background[0]).unwrap(),
        json!({
            "kind":"download", "name":"known", "detail":"Downloading, 13%", "page":"sc://downloads/"
        })
    );
}

#[test]
fn sanitizes_nonfinite_cpu_and_keeps_camel_case_wire_fields() {
    let metrics = [
        ProcessMetric {
            cpu: f64::NAN,
            ..renderer(1, 20)
        },
        ProcessMetric {
            cpu: 114.0,
            ..renderer(2, 20)
        },
        ProcessMetric {
            cpu: -1.0,
            ..renderer(3, 10)
        },
    ];
    let snap = task_snapshot(&metrics, &[], &[], &[u64::MAX, 1], &[]);
    assert_eq!(snap.sleeping, u64::MAX);
    assert_eq!(snap.rows[0].cpu, 0.0);
    assert_eq!(snap.rows[1].cpu, 114.0);
    assert_eq!(snap.rows[2].cpu, 0.0);
    assert_eq!(
        serde_json::to_value(&snap.rows[0]).unwrap(),
        json!({
            "pid":1,"kind":"System","name":"Tab","memoryKb":20,"cpu":0.0,"canEnd":false
        })
    );
}
