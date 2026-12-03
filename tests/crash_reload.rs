use scterra::crash_reload::{CrashReload, RendererExit};
use std::time::Duration;
fn record_crash(p: &mut CrashReload, t: u64) -> Duration {
    p.record_exit(t, RendererExit::Unexpected, false).unwrap()
}
#[test]
fn original_capped_backoff() {
    let mut p = CrashReload::default();
    for (i, ms) in [0, 0, 0, 4_000, 8_000, 16_000, 30_000, 30_000]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            record_crash(&mut p, 1_000 + i as u64 * 10),
            Duration::from_millis(ms)
        );
    }
}
#[test]
fn precise_rolling_boundary_after_large_burst() {
    let mut p = CrashReload::default();
    for i in 0..100 {
        record_crash(&mut p, i);
    }
    assert_eq!(record_crash(&mut p, 60_093), Duration::from_secs(30));
    assert_eq!(record_crash(&mut p, 60_094), Duration::from_secs(30));
    assert_eq!(record_crash(&mut p, 60_099), Duration::ZERO);
    assert_eq!(record_crash(&mut p, 120_099), Duration::ZERO);
}
#[test]
fn ignores_clean_destroyed_and_keeps_per_renderer_state() {
    let mut a = CrashReload::default();
    let mut b = CrashReload::default();
    assert_eq!(a.record_exit(0, RendererExit::Clean, false), None);
    assert_eq!(a.record_exit(1, RendererExit::Unexpected, true), None);
    for now in 2..5 {
        assert_eq!(record_crash(&mut a, now), Duration::ZERO);
    }
    assert_eq!(record_crash(&mut a, 5), Duration::from_secs(4));
    assert_eq!(record_crash(&mut b, 5), Duration::ZERO);
}
