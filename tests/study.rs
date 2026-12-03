use scterra::study::{
    DEFAULT_STUDY_PREFS, StudyDay, StudySession, goal_label, short_duration, stopwatch,
    study_duration, study_streak,
};
use serde_json::json;

#[test]
fn stopwatch_and_duration_labels_keep_hours_only_when_needed() {
    assert_eq!(stopwatch(65_000), "1:05");
    assert_eq!(stopwatch(3_725_000), "1:02:05");
    assert_eq!(stopwatch(-50), "0:00");
    assert_eq!(study_duration(125 * 60_000), "2 h 5 min");
    assert_eq!(study_duration(45 * 60_000), "45 min");
    assert_eq!(study_duration(-1), "0 min");
    assert_eq!(short_duration(4 * 3_600_000), "4h");
    assert_eq!(short_duration(3_600_000 + 120_000), "1h 2m");
    assert_eq!(goal_label(0), "No goal");
    assert_eq!(goal_label(180), "3 h");
}

#[test]
fn streak_counts_today_or_yesterday_and_stops_at_the_first_gap() {
    let days = |totals: &[i64]| {
        totals
            .iter()
            .map(|&total| StudyDay {
                day: String::new(),
                total,
                by_subject: Default::default(),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(study_streak(&days(&[1, 0, 1, 1, 1])), 3);
    assert_eq!(study_streak(&days(&[1, 1, 0])), 2);
    assert_eq!(study_streak(&days(&[1, 0, 0])), 0);
    assert_eq!(study_streak(&[]), 0);
}

#[test]
fn shared_session_and_default_preferences_match_the_original_json() {
    let saved = json!({ "id": "session-1", "subjectId": "Focus", "start": 10, "end": 70 });
    let session: StudySession = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(session.subject_id, "Focus");
    assert_eq!(session.distraction_times, None);
    assert_eq!(serde_json::to_value(session).unwrap(), saved);
    assert_eq!(
        serde_json::to_value(DEFAULT_STUDY_PREFS).unwrap(),
        json!({
            "goalMinutes": 180, "idleMinutes": 5, "focusMode": false, "mode": "stopwatch",
            "focusMinutes": 25, "breakMinutes": 5, "rounds": 4, "sound": "chime", "volume": 60
        })
    );
}

#[cfg(feature = "desktop")]
mod calendar {
    use super::StudySession;
    use jiff::{civil::DateTime, tz::TimeZone};
    use scterra::study::{StudySlice, split_by_day_in, study_days_in};

    fn ms(zone: &TimeZone, time: &str) -> i64 {
        zone.to_zoned(time.parse::<DateTime>().unwrap())
            .unwrap()
            .timestamp()
            .as_millisecond()
    }

    fn session(subject: &str, start: i64, end: i64) -> StudySession {
        StudySession {
            id: subject.to_owned(),
            subject_id: subject.to_owned(),
            start,
            end,
            distractions: None,
            gave_in: None,
            distraction_times: None,
        }
    }

    #[test]
    fn session_crossing_midnight_counts_on_both_dates_and_subjects() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let start = ms(&zone, "2026-11-12T23:30:00");
        let end = ms(&zone, "2026-11-13T00:45:00");
        assert_eq!(
            split_by_day_in(start, end, &zone).unwrap(),
            vec![
                StudySlice {
                    day: "2026-11-12".into(),
                    ms: 30 * 60_000
                },
                StudySlice {
                    day: "2026-11-13".into(),
                    ms: 45 * 60_000
                },
            ],
        );
        let today = ms(&zone, "2026-11-13T10:00:00");
        let days = study_days_in(&[session("a", start, end)], today, 3, &zone).unwrap();
        assert_eq!(
            days.iter()
                .map(|day| day.total / 60_000)
                .collect::<Vec<_>>(),
            [0, 30, 45]
        );
        assert_eq!(days[1].by_subject["a"], 30 * 60_000);
        assert_eq!(days[2].by_subject["a"], 45 * 60_000);
        assert!(study_days_in(&[], today, 0, &zone).unwrap().is_empty());
    }

    #[test]
    fn daylight_saving_totals_use_elapsed_time_and_ignore_out_of_window_portions() {
        let zone = TimeZone::get("America/New_York").unwrap();
        let first = ms(&zone, "2026-03-08T00:00:00");
        let second = ms(&zone, "2026-03-09T00:00:00");
        let parts = split_by_day_in(first, second, &zone).unwrap();
        assert_eq!(
            parts,
            [StudySlice {
                day: "2026-03-08".into(),
                ms: 23 * 3_600_000
            }]
        );
        let window = study_days_in(
            &[session("a", 0, second), session("a", second, i64::MAX)],
            first,
            1,
            &zone,
        )
        .unwrap();
        assert_eq!(window[0].total, 23 * 3_600_000);
        assert_eq!(window[0].by_subject["a"], 23 * 3_600_000);
    }
}
