use scterra::{focus_page_view::focus_calendar, study::StudyDay};

fn day(date: &str, total: i64) -> StudyDay {
    StudyDay {
        day: date.into(),
        total,
        by_subject: Default::default(),
    }
}

#[test]
fn calendar_pads_to_monday_and_labels_the_first_column_of_a_month() {
    let days = [
        "2026-01-30",
        "2026-01-31",
        "2026-02-01",
        "2026-02-02",
        "2026-02-03",
        "2026-02-04",
        "2026-02-05",
        "2026-02-06",
        "2026-02-07",
        "2026-02-08",
        "2026-02-09",
    ]
    .map(|date| day(date, 0));
    let view = focus_calendar(&days, 0).unwrap();
    assert_eq!(view.cells.len(), 15);
    assert_eq!(&view.cells[..4], &[None; 4]);
    assert_eq!(view.cells[4].unwrap().day, "2026-01-30");
    assert_eq!(view.cells[7].unwrap().day, "2026-02-02");
    assert_eq!(view.month_headers, [Some(1), Some(2), None]);
    assert_eq!(view.met_goal, None);
}

#[test]
fn heat_uses_one_hour_floor_but_goal_count_uses_the_configured_goal() {
    let days = [
        day("2026-02-02", 0),
        day("2026-02-03", 899_999),
        day("2026-02-04", 900_000),
        day("2026-02-05", 2_159_999),
        day("2026-02-06", 2_160_000),
        day("2026-02-07", 3_599_999),
        day("2026-02-08", 3_600_000),
    ];
    let view = focus_calendar(&days, 15).unwrap();
    let levels = view
        .cells
        .iter()
        .flatten()
        .map(|day| day.level)
        .collect::<Vec<_>>();
    assert_eq!(levels, [0, 1, 2, 2, 3, 3, 4]);
    assert_eq!(view.studied_days, 6);
    assert_eq!(view.total_ms, 13_319_997);
    assert_eq!(view.met_goal, Some(5));

    let view = focus_calendar(&days, 120).unwrap();
    assert_eq!(view.cells[6].unwrap().level, 2);
    assert_eq!(view.met_goal, Some(0));
}

#[test]
fn accepts_leap_day_and_empty_input_but_not_invalid_dates_or_gaps() {
    let dates = [
        day("2024-02-28", 0),
        day("2024-02-29", 1),
        day("2024-03-01", 2),
    ];
    let view = focus_calendar(&dates, 0).unwrap();
    assert_eq!(view.cells[3].unwrap().day, "2024-02-29");
    assert_eq!(view.total_ms, 3);
    assert!(focus_calendar(&[day("2026-02-29", 0)], 60).is_none());
    assert!(focus_calendar(&[day("2024-02-28", 0), day("2024-03-01", 0)], 60).is_none());

    let empty = focus_calendar(&[], 30).unwrap();
    assert!(empty.cells.is_empty());
    assert!(empty.month_headers.is_empty());
    assert_eq!(empty.met_goal, Some(0));
}

#[test]
fn extreme_values_do_not_overflow_the_heat_or_total() {
    let days = [day("2026-02-02", i64::MAX), day("2026-02-03", i64::MAX)];
    let view = focus_calendar(&days, i64::MAX).unwrap();
    assert_eq!(view.total_ms, i64::MAX);
    assert_eq!(view.cells[0].unwrap().level, 1);
    assert_eq!(view.met_goal, Some(0));
}
