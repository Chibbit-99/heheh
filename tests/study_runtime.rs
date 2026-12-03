use scterra::study::{DEFAULT_STUDY_PREFS, StudyMode, StudyPausedReason, StudyPrefs};
use scterra::study_runtime::{StartOptions, StudyRuntime, StudyTransition};

const MIN: i64 = 60_000;

#[test]
fn same_subject_keeps_start_and_switching_finishes_the_old_activity() {
    let mut study = StudyRuntime::default();
    let prefs = &DEFAULT_STUDY_PREFS;
    let options = StartOptions::default();
    assert_eq!(
        study
            .start("focus", 0, prefs, options, false, "unused")
            .transition,
        StudyTransition::Started
    );
    let repeat = study.start("focus", 5 * MIN, prefs, options, false, "unused");
    assert_eq!(repeat.transition, StudyTransition::Unchanged);
    assert_eq!(study.running.as_ref().unwrap().started_at, 0);

    let switched = study.start("maths", 30 * MIN, prefs, options, false, "first");
    let focus = switched.session.unwrap();
    assert_eq!(
        (focus.id.as_str(), focus.subject_id.as_str()),
        ("first", "focus")
    );
    assert_eq!((focus.start, focus.end), (0, 30 * MIN));
    let maths = study
        .stop(45 * MIN, 45 * MIN, false, "second")
        .session
        .unwrap();
    assert_eq!(
        (maths.subject_id.as_str(), maths.start, maths.end),
        ("maths", 30 * MIN, 45 * MIN)
    );
    assert!(study.running.is_none());
}

#[test]
fn accidental_short_sessions_are_dropped_but_the_minimum_is_kept() {
    let mut study = StudyRuntime::default();
    let prefs = &DEFAULT_STUDY_PREFS;
    let options = StartOptions::default();
    study.start("focus", 0, prefs, options, false, "unused");
    let accidental = study.stop(4_000, 4_000, false, "short");
    assert_eq!(accidental.transition, StudyTransition::Stopped);
    assert!(accidental.session.is_none());

    study.start("focus", 100_000, prefs, options, false, "unused");
    let boundary = study
        .stop(110_000, 110_000, false, "boundary")
        .session
        .unwrap();
    assert_eq!(boundary.end - boundary.start, 10_000);
}

#[test]
fn stopping_bounds_the_end_to_now_and_caps_a_clock_jump() {
    let mut study = StudyRuntime::default();
    let prefs = &DEFAULT_STUDY_PREFS;
    let options = StartOptions::default();
    study.start("focus", 0, prefs, options, false, "unused");
    let bounded = study
        .stop(40 * MIN, 5 * MIN, false, "bounded")
        .session
        .unwrap();
    assert_eq!(bounded.end, 5 * MIN);

    study.start("focus", 0, prefs, options, false, "unused");
    let capped = study
        .stop(i64::MAX, i64::MAX, false, "capped")
        .session
        .unwrap();
    assert_eq!(capped.end, 16 * 60 * MIN);
}

#[test]
fn idle_cutoff_excludes_time_away_and_turns_off_only_timer_owned_focus() {
    let mut study = StudyRuntime::default();
    let prefs = StudyPrefs {
        focus_mode: true,
        ..DEFAULT_STUDY_PREFS
    };
    let started = study.start("focus", 0, &prefs, StartOptions::default(), false, "unused");
    assert_eq!(started.set_focus_mode, Some(true));
    let expired = study.tick(20 * MIN, 6 * 60, &prefs, true, "away");
    assert_eq!(expired.transition, StudyTransition::PausedAway);
    assert_eq!(expired.session.unwrap().end, 14 * MIN);
    assert_eq!(expired.set_focus_mode, Some(false));
    assert_eq!(study.paused_reason, Some(StudyPausedReason::Away));

    let started = study.start(
        "focus",
        30 * MIN,
        &prefs,
        StartOptions::default(),
        true,
        "unused",
    );
    assert_eq!(started.set_focus_mode, None);
    assert_eq!(study.paused_reason, None);
    assert_eq!(
        study
            .stop(31 * MIN, 31 * MIN, true, "external")
            .set_focus_mode,
        None
    );
}

#[test]
fn recovery_round_trips_the_heartbeat_and_excludes_closed_time() {
    let mut study = StudyRuntime::default();
    let prefs = StudyPrefs {
        focus_mode: true,
        ..DEFAULT_STUDY_PREFS
    };
    study.start("focus", 0, &prefs, StartOptions::default(), false, "unused");
    let tick = study.tick(10 * MIN, 0, &prefs, true, "unused");
    assert_eq!(tick.transition, StudyTransition::Unchanged);
    let serialized = serde_json::to_string(&study).unwrap();
    let mut loaded: StudyRuntime = serde_json::from_str(&serialized).unwrap();
    let recovered = loaded.recover(190 * MIN, true, "recovered");
    assert_eq!(recovered.transition, StudyTransition::Recovered);
    assert_eq!(recovered.session.unwrap().end, 10 * MIN);
    assert_eq!(recovered.set_focus_mode, Some(false));
    assert!(loaded.heartbeat.is_none());
    assert!(loaded.running.is_none());
    assert_eq!(
        loaded.recover(200 * MIN, false, "duplicate").transition,
        StudyTransition::Unchanged
    );
}

#[test]
fn late_ticks_and_recovery_stop_at_the_countdown_deadline() {
    let prefs = StudyPrefs {
        mode: StudyMode::Countdown,
        rounds: 2,
        ..DEFAULT_STUDY_PREFS
    };
    let mut study = StudyRuntime::default();
    study.start("focus", 0, &prefs, StartOptions::default(), false, "unused");
    let ended = study.tick(26 * MIN, 5 * 60, &prefs, false, "first");
    assert_eq!(
        ended.transition,
        StudyTransition::CountdownEnded {
            round: 1,
            rounds: 2
        }
    );
    assert_eq!(ended.session.unwrap().end, 25 * MIN);

    study.start("focus", 0, &prefs, StartOptions::default(), false, "unused");
    study.heartbeat = Some(26 * MIN);
    let recovered = study.recover(30 * MIN, false, "recovered");
    assert_eq!(recovered.session.unwrap().end, 25 * MIN);
}

#[test]
fn stale_heartbeat_or_backward_clock_cannot_create_a_future_session() {
    let prefs = &DEFAULT_STUDY_PREFS;
    let mut study = StudyRuntime::default();
    study.start(
        "focus",
        5 * MIN,
        prefs,
        StartOptions::default(),
        false,
        "unused",
    );
    study.heartbeat = Some(4 * MIN);
    assert!(study.recover(10 * MIN, false, "bad").session.is_none());

    study.start(
        "focus",
        5 * MIN,
        prefs,
        StartOptions::default(),
        false,
        "unused",
    );
    study.heartbeat = Some(10 * MIN);
    assert!(study.recover(4 * MIN, false, "bad").session.is_none());
}
