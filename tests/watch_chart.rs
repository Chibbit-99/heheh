use scterra::watch::{MAX_WATCH_HISTORY, TargetDirection, WatchPoint, WatchTarget};
use scterra::watch_chart::{ChartPoint, watch_chart};

fn point(at: i64, value: f64) -> WatchPoint {
    WatchPoint { at, value }
}

fn target(value: f64) -> Option<WatchTarget> {
    Some(WatchTarget {
        direction: TargetDirection::Below,
        value,
    })
}

#[test]
fn formats_original_numeric_history_and_in_range_target() {
    let chart = watch_chart(
        &[point(100, 12.0), point(200, 16.0), point(400, 20.0)],
        target(16.0),
    )
    .unwrap();
    assert_eq!(chart.path, "M0.0,36.0 L80.0,20.0 L240.0,4.0");
    assert_eq!((chart.low, chart.high), (12.0, 20.0));
    assert_eq!(
        (chart.first_at, chart.last_at, chart.readings),
        (100, 400, 3)
    );
    assert_eq!(chart.last, ChartPoint { x: 240.0, y: 4.0 });
    assert_eq!(chart.target_y, Some(20.0));
}

#[test]
fn sparse_flat_and_same_time_histories_are_finite() {
    assert!(watch_chart(&[], None).is_none());
    assert!(watch_chart(&[point(0, 10.0)], None).is_none());
    let chart = watch_chart(&[point(5, 10.0), point(5, 10.0)], target(10.0)).unwrap();
    assert_eq!(chart.path, "M0.0,36.0 L0.0,36.0");
    assert_eq!(chart.target_y, Some(36.0));
    let chart = watch_chart(&[point(0, -3.0), point(0, 5.0), point(0, 2.0)], target(6.0)).unwrap();
    assert_eq!(chart.path, "M0.0,36.0 L0.0,4.0 L0.0,16.0");
    assert_eq!(chart.target_y, None);
}

#[test]
fn matches_javascript_one_decimal_rounding_at_exact_ties() {
    let chart = watch_chart(
        &[point(0, 0.0), point(1, 1.0), point(960, 128.0)],
        target(128.0),
    )
    .unwrap();
    assert_eq!(chart.path, "M0.0,36.0 L0.3,35.8 L240.0,4.0");
    assert_eq!(chart.target_y, Some(4.0));
}

#[test]
fn omits_invalid_target_and_rejects_invalid_series() {
    let points = [point(0, 0.0), point(10, 1.0)];
    for invalid in [f64::NAN, f64::INFINITY, -1.0, 2.0] {
        assert_eq!(
            watch_chart(&points, target(invalid)).unwrap().target_y,
            None
        );
    }
    assert_eq!(
        watch_chart(&points, target(0.0)).unwrap().target_y,
        Some(36.0)
    );
    assert!(watch_chart(&[point(0, f64::NAN), point(10, 1.0)], None).is_none());
    assert!(watch_chart(&[point(0, -f64::MAX), point(10, f64::MAX)], None).is_none());
    assert!(watch_chart(&[point(10, 0.0), point(0, 1.0)], None).is_none());
}

#[test]
fn keeps_recent_samples_and_handles_full_timestamp_range() {
    let points: Vec<_> = (0..MAX_WATCH_HISTORY + 2)
        .map(|n| point(n as i64, n as f64))
        .collect();
    let chart = watch_chart(&points, None).unwrap();
    assert_eq!(chart.readings, MAX_WATCH_HISTORY);
    assert_eq!((chart.first_at, chart.low), (2, 2.0));
    assert_eq!(chart.path.split_whitespace().count(), MAX_WATCH_HISTORY);

    let chart = watch_chart(
        &[point(i64::MIN, 0.0), point(0, 1.0), point(i64::MAX, 2.0)],
        None,
    )
    .unwrap();
    assert_eq!(chart.path, "M0.0,36.0 L120.0,20.0 L240.0,4.0");
}
