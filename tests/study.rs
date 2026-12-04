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

#[test]
fn subject_inputs_follow_javascript_trim_utf16_and_hue_rules() {
    use scterra::study::is_study_subject_input;
    assert!(is_study_subject_input(&json!({"name":" Focus ","hue":200})));
    assert!(is_study_subject_input(
        &json!({"name":"😀".repeat(20),"hue":155})
    ));
    assert!(!is_study_subject_input(
        &json!({"name":"😀".repeat(21),"hue":155})
    ));
    assert!(!is_study_subject_input(
        &json!({"name":"\u{feff}\t","hue":200})
    ));
    assert!(is_study_subject_input(&json!({"name":"\u{85}","hue":200})));
    for bad in [
        json!(null),
        json!({"name":"Focus"}),
        json!({"name":"Focus","hue":201}),
        json!({"name":"Focus","hue":"200"}),
    ] {
        assert!(!is_study_subject_input(&bad));
    }
}

#[test]
fn study_preference_patch_validates_each_field_independently() {
    use scterra::study::{StudyMode, StudySound, sanitize_study_prefs};
    let updated = sanitize_study_prefs(
        &json!({
            "goalMinutes":1440, "idleMinutes":0, "focusMode":true, "mode":"countdown",
            "focusMinutes":90, "breakMinutes":15, "rounds":8, "sound":"none", "volume":0
        }),
        &DEFAULT_STUDY_PREFS,
    );
    assert_eq!(updated.goal_minutes, 1440);
    assert_eq!(updated.idle_minutes, 0);
    assert!(updated.focus_mode);
    assert_eq!(updated.mode, StudyMode::Countdown);
    assert_eq!(
        (updated.focus_minutes, updated.break_minutes, updated.rounds),
        (90, 15, 8)
    );
    assert_eq!(updated.sound, StudySound::None);
    assert_eq!(updated.volume, 0);
    let invalid = json!({"goalMinutes":1441, "idleMinutes":3, "focusMode":1,
        "mode":"STOPWATCH", "focusMinutes":26, "breakMinutes":4, "rounds":5,
        "sound":"silence", "volume":50.5});
    assert_eq!(sanitize_study_prefs(&invalid, &updated), updated);
    assert_eq!(sanitize_study_prefs(&json!(null), &updated), updated);
    assert_eq!(
        sanitize_study_prefs(&json!({"goalMinutes": -1, "volume": 101}), &updated),
        updated
    );
    let partial = sanitize_study_prefs(&json!({"goalMinutes": 1, "volume": 100}), &updated);
    assert_eq!((partial.goal_minutes, partial.volume), (1, 100));
    assert_eq!(partial.focus_minutes, updated.focus_minutes);
}

#[test]
fn distraction_counts_are_copied_and_cap_distinct_hosts() {
    use scterra::study::{DistractionCounts, add_distraction};
    let original: DistractionCounts = (0..50).map(|i| (format!("site{i}"), 1)).collect();
    let blocked = add_distraction(Some(&original), "another");
    assert_eq!(blocked, original);
    let incremented = add_distraction(Some(&original), "site0");
    assert_eq!(incremented["site0"], 2);
    assert_eq!(original["site0"], 1);
    assert_eq!(add_distraction(None, "example.com")["example.com"], 1);
}

#[test]
fn distraction_totals_merge_sessions_and_order_by_count() {
    use scterra::study::{DistractionCount, DistractionCounts, sum_distractions};
    let first = DistractionCounts::from([("a.test".into(), 1), ("b.test".into(), 3)]);
    let second = DistractionCounts::from([("a.test".into(), 2), ("c.test".into(), 4)]);
    assert_eq!(
        sum_distractions([Some(&first), None, Some(&second)]),
        [
            DistractionCount {
                host: "c.test".into(),
                count: 4
            },
            DistractionCount {
                host: "a.test".into(),
                count: 3
            },
            DistractionCount {
                host: "b.test".into(),
                count: 3
            },
        ]
    );
}

#[cfg(feature = "desktop")]
#[test]
fn weekly_focus_recap_groups_activities_and_filters_sessions() {
    use jiff::{civil::DateTime, tz::TimeZone};
    use scterra::study::{StudyState, StudySubject, focus_week_text_in};
    let zone = TimeZone::UTC;
    let at = |time: &str| {
        zone.to_zoned(time.parse::<DateTime>().unwrap())
            .unwrap()
            .timestamp()
            .as_millisecond()
    };
    let mut days = (1..=14)
        .map(|day| StudyDay {
            day: format!("2026-11-{day:02}"),
            total: 0,
            by_subject: Default::default(),
        })
        .collect::<Vec<_>>();
    days[0].total = 60 * 60_000;
    days[7].total = 180 * 60_000;
    days[7].by_subject.insert("work".into(), 180 * 60_000);
    days[8].total = 30 * 60_000;
    days[8].by_subject.insert("deleted".into(), 30 * 60_000);
    let state = StudyState {
        subjects: vec![StudySubject {
            id: "work".into(),
            name: "Writing".into(),
            hue: 200,
        }],
        running: None,
        on_break: None,
        prefs: DEFAULT_STUDY_PREFS.clone(),
        today: vec![],
        days,
        streak: 2,
        paused_reason: None,
        distractions: vec![],
        gave_in: 0,
        now: 0,
    };
    let session = |start, end, host: &str, count| StudySession {
        id: host.into(),
        subject_id: "work".into(),
        start,
        end,
        distractions: Some([(host.into(), count)].into_iter().collect()),
        gave_in: None,
        distraction_times: None,
    };
    let sessions = [
        session(
            at("2026-11-08T01:00:00"),
            at("2026-11-08T02:00:00"),
            "news.test",
            2,
        ),
        session(
            at("2026-11-01T01:00:00"),
            at("2026-11-01T02:00:00"),
            "old.test",
            9,
        ),
        session(
            at("2026-11-15T01:00:00"),
            at("2026-11-15T02:00:00"),
            "future.test",
            9,
        ),
    ];
    let text = focus_week_text_in(&state, &sessions, at("2026-11-14T12:00:00"), &zone).unwrap();
    assert!(text.starts_with("Total this week: 3 h 30 min. The week before: 1 h.\nDays with any focused time: 2 of 7. Current streak: 2 days.\nDaily goal: 3 h, reached on 1 of 7 days."));
    assert!(text.contains("- Sunday, Nov 8: 3 h\n- Monday, Nov 9: 30 min"));
    assert!(text.contains("By activity:\n- Writing: 3 h\n- Removed activity: 30 min"));
    assert!(text.ends_with("Blocked sites tried while the timer ran: news.test (2)."));
    let mut no_days = state.clone();
    no_days.days.clear();
    assert_eq!(focus_week_text_in(&no_days, &sessions, 0, &zone), None);
}

#[test]
fn older_saved_preferences_get_default_sound_and_volume() {
    use scterra::study::{StudyPrefs, StudySound, sanitize_study_prefs};
    let saved = json!({"goalMinutes": 180, "idleMinutes": 5, "focusMode": false,
        "mode": "stopwatch", "focusMinutes": 25, "breakMinutes": 5, "rounds": 4});
    let prefs: StudyPrefs = serde_json::from_value(saved).unwrap();
    let updated = sanitize_study_prefs(&json!({}), &prefs);
    assert_eq!(updated.sound, StudySound::Chime);
    assert_eq!(updated.volume, 60);
    let custom = sanitize_study_prefs(&json!({"sound":"soft", "volume":0}), &prefs);
    assert_eq!(custom.sound, StudySound::Soft);
    assert_eq!(custom.volume, 0);
}

#[cfg(feature = "desktop")]
#[test]
fn weekly_recap_preserves_javascript_object_order_for_tied_activities() {
    use jiff::{civil::DateTime, tz::TimeZone};
    use scterra::study::{StudyState, StudySubject, focus_week_text_in};

    let mut day = StudyDay {
        day: "2026-11-08".into(),
        total: 5 * 60_000,
        by_subject: Default::default(),
    };
    for id in ["z", "a", "10", "2", "01"] {
        day.by_subject.insert(id.into(), 60_000);
    }
    let saved = serde_json::to_string(&day).unwrap();
    let roundtrip: StudyDay = serde_json::from_str(&saved).unwrap();
    assert_eq!(roundtrip, day);
    let state = StudyState {
        subjects: ["z", "a", "10", "2", "01"]
            .into_iter()
            .map(|id| StudySubject {
                id: id.into(),
                name: id.into(),
                hue: 200,
            })
            .collect(),
        running: None,
        on_break: None,
        prefs: DEFAULT_STUDY_PREFS.clone(),
        today: vec![],
        days: vec![roundtrip],
        streak: 1,
        paused_reason: None,
        distractions: vec![],
        gave_in: 0,
        now: 0,
    };
    let now = TimeZone::UTC
        .to_zoned("2026-11-08T12:00:00".parse::<DateTime>().unwrap())
        .unwrap()
        .timestamp()
        .as_millisecond();
    let text = focus_week_text_in(&state, &[], now, &TimeZone::UTC).unwrap();
    assert!(
        text.contains("By activity:\n- 2: 1 min\n- 10: 1 min\n- z: 1 min\n- a: 1 min\n- 01: 1 min")
    );
}
