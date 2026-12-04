//! Task Manager display data from a supplied snapshot; no process access or control.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::download_text::DownloadState;

pub struct ProcessMetric<'a> {
    pub pid: u32,
    pub process_type: &'a str,
    pub name: &'a str,
    pub service_name: &'a str,
    pub memory_kb: u64,
    pub cpu: f64,
}

pub struct TabSample<'a> {
    pub pid: u32,
    pub title: &'a str,
    pub url: &'a str,
}

pub struct ViewSample<'a> {
    pub pid: u32,
    pub title: &'a str,
    pub url: &'a str,
}

pub struct DownloadSample<'a> {
    pub filename: &'a str,
    pub state: DownloadState,
    pub received_bytes: u64,
    /// Zero when the transfer size is unknown.
    pub total_bytes: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum TaskKind {
    Tab,
    Browser,
    Extension,
    System,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRow {
    pub pid: u32,
    pub kind: TaskKind,
    pub name: String,
    pub memory_kb: u64,
    pub cpu: f64,
    /// Informational only. Not permission to act on a PID or a substitute for
    /// checking live process membership in any future controller.
    pub can_end: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BackgroundTask {
    pub kind: &'static str,
    pub name: String,
    pub detail: String,
    pub page: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TaskSnapshot {
    pub rows: Vec<TaskRow>,
    pub sleeping: u64,
    pub background: Vec<BackgroundTask>,
}

fn view_name<'a>(view: &ViewSample<'a>) -> (TaskKind, &'a str) {
    let scheme = view.url.split_once(':').map(|(scheme, _)| scheme);
    if matches!(scheme, Some("chrome-extension" | "devtools")) {
        let title = if view.title.is_empty() {
            "Extension"
        } else {
            view.title
        };
        (TaskKind::Extension, title)
    } else if view
        .url
        .split(['?', '#'])
        .next()
        .is_some_and(|address| address.ends_with("/overlay.html"))
    {
        (TaskKind::Browser, "Popups and menus")
    } else {
        (TaskKind::Browser, "Browser interface")
    }
}

fn system_name<'a>(metric: &ProcessMetric<'a>) -> &'a str {
    if !metric.name.is_empty() {
        return metric.name;
    }
    if !metric.service_name.is_empty() {
        return metric.service_name;
    }
    match metric.process_type {
        "Browser" => "scTerra",
        "GPU" => "Graphics",
        "Utility" | "Zygote" | "Sandbox" => "Helper",
        other => other,
    }
}

fn regular_tab_address(address: &str) -> bool {
    url::Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "file"))
}

/// Build a display snapshot. 'views' are non-tab views; if any share a tab's
/// PID, that row cannot represent a process containing nothing but web pages.
pub fn task_snapshot(
    metrics: &[ProcessMetric<'_>],
    tabs: &[TabSample<'_>],
    views: &[ViewSample<'_>],
    sleeping_by_window: &[u64],
    downloads: &[DownloadSample<'_>],
) -> TaskSnapshot {
    let mut by_pid: BTreeMap<u32, Vec<&TabSample<'_>>> = BTreeMap::new();
    for tab in tabs {
        by_pid.entry(tab.pid).or_default().push(tab);
    }
    let other: BTreeMap<_, _> = views
        .iter()
        .map(|view| (view.pid, view_name(view)))
        .collect();
    let mut rows: Vec<_> = metrics
        .iter()
        .map(|metric| {
            let (kind, name, can_end) = if let Some(tabs) = by_pid.get(&metric.pid) {
                let labels = tabs
                    .iter()
                    .map(|tab| {
                        if tab.title.is_empty() {
                            tab.url
                        } else {
                            tab.title
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let can_end = metric.pid > 0
                    && !other.contains_key(&metric.pid)
                    && !matches!(
                        metric.process_type,
                        "Browser" | "GPU" | "Utility" | "Zygote" | "Sandbox"
                    )
                    && tabs.iter().all(|tab| regular_tab_address(tab.url));
                (TaskKind::Tab, labels, can_end)
            } else if let Some(&(kind, name)) = other.get(&metric.pid) {
                (kind, name.into(), false)
            } else {
                (TaskKind::System, system_name(metric).into(), false)
            };
            TaskRow {
                pid: metric.pid,
                kind,
                name,
                memory_kb: metric.memory_kb,
                cpu: if metric.cpu.is_finite() {
                    metric.cpu.max(0.0)
                } else {
                    0.0
                },
                can_end,
            }
        })
        .collect();
    // Stable sort keeps original metric order when memory sizes tie.
    rows.sort_by_key(|row| std::cmp::Reverse(row.memory_kb));
    TaskSnapshot {
        rows,
        sleeping: sleeping_by_window
            .iter()
            .copied()
            .fold(0, u64::saturating_add),
        background: downloads.iter().filter_map(download_task).collect(),
    }
}

fn download_task(download: &DownloadSample<'_>) -> Option<BackgroundTask> {
    let detail = match download.state {
        DownloadState::Paused => "Paused".into(),
        DownloadState::Progressing if download.total_bytes == 0 => "Downloading".into(),
        DownloadState::Progressing => {
            let total = u128::from(download.total_bytes);
            let received = u128::from(download.received_bytes.min(download.total_bytes));
            let percent = (received * 100 + total / 2) / total;
            format!("Downloading, {percent}%")
        }
        _ => return None,
    };
    Some(BackgroundTask {
        kind: "download",
        name: download.filename.into(),
        detail,
        page: "sc://downloads/",
    })
}
