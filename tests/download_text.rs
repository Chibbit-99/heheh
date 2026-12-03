use scterra::download_text::{DownloadState, DownloadText, download_line, short_bytes};

const KB: f64 = 1024.0;
const MB: f64 = KB * KB;

fn line(state: DownloadState, received_bytes: f64, total_bytes: f64, speed: Option<f64>) -> String {
    download_line(DownloadText {
        state,
        received_bytes,
        total_bytes,
        speed,
    })
}

#[test]
fn gives_compact_sizes() {
    assert_eq!(short_bytes(512.0), "512 B");
    assert_eq!(short_bytes(1536.0), "1.5 KB");
    assert_eq!(short_bytes(4_000_000.0), "3.8 MB");
    assert_eq!(short_bytes(250.0 * MB), "250 MB");
    assert_eq!(short_bytes(0.0), "0 B");
    assert_eq!(short_bytes(2.0 * KB * KB * MB), "2.0 TB");
}

#[test]
fn formats_progress_rate_eta_and_known_totals() {
    use DownloadState::Progressing;
    assert_eq!(
        line(Progressing, MB, 4.0 * MB, Some(512.0 * KB)),
        "1.0 MB of 4.0 MB · 512 KB/s · 6 s left"
    );
    assert_eq!(line(Progressing, 2.0 * KB, 0.0, None), "2.0 KB");
    assert_eq!(
        line(Progressing, 2.0 * KB, 0.0, Some(512.5)),
        "2.0 KB · 512.5 B/s"
    );
    assert_eq!(
        line(Progressing, 1000.0, 900.0, Some(100.0)),
        "1000 B of 900 B · 100 B/s · 1 s left"
    );
    assert!(line(Progressing, 0.0, 3600.0 * KB * 10.0, Some(10.0)).contains("h left"));
}

#[test]
fn describes_terminal_states_and_pause_without_speed() {
    use DownloadState::{Cancelled, Completed, Interrupted, Paused};
    assert_eq!(
        line(Paused, KB, 4.0 * KB, Some(MB)),
        "1.0 KB of 4.0 KB · Paused"
    );
    assert_eq!(line(Completed, 240_000.0, 240_000.0, None), "234 KB · Done");
    assert_eq!(line(Completed, KB, 0.0, None), "1.0 KB · Done");
    assert_eq!(line(Cancelled, 0.0, 0.0, None), "Cancelled");
    assert_eq!(
        line(Interrupted, KB, MB, None),
        "Failed. Try again from the page."
    );
}

#[test]
fn matches_javascript_rounding_and_unit_boundaries() {
    assert_eq!(short_bytes(1.25 * KB), "1.3 KB");
    assert_eq!(short_bytes(1.15 * KB), "1.1 KB");
    assert_eq!(short_bytes(9.99 * KB), "10.0 KB");
    assert_eq!(short_bytes(10.5 * KB), "11 KB");
    let unit = |seconds| line(DownloadState::Progressing, 0.0, seconds, Some(1.0));
    assert!(unit(59.5).ends_with("60 s left"));
    assert!(unit(60.0).ends_with("1 min left"));
    assert!(unit(90.0).ends_with("2 min left"));
    assert!(unit(3600.0).ends_with("1 h left"));
}
