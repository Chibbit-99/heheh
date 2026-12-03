use scterra::sidebar_timer_display::{TimerPhase, timer_display};
use scterra::study::{NextStudySummary, RunningStudySummary, StudyMode, StudySummary};

const MIN: i64 = 60_000;

fn idle() -> StudySummary {
    StudySummary {
        running: None,
        break_until: None,
        next: None,
        mode: StudyMode::Stopwatch,
        today_before: 0,
        goal_minutes: 0,
    }
}

fn countdown() -> RunningStudySummary {
    RunningStudySummary {
        subject: "Maths".into(),
        hue: 38,
        started_at: 1_000,
        ends_at: Some(11_000),
        round: 2,
        rounds: 4,
    }
}

#[test]
fn idle_with_no_subject_has_default_hue_and_accessible_start_label() {
    let summary = idle();
    let model = timer_display(&summary, 1_000);
    assert_eq!(model.phase, TimerPhase::Idle);
    assert_eq!(model.clock, "0:00");
    assert_eq!(model.detail, "today");
    assert_eq!(model.progress, 0.0);
    assert_eq!(model.toggle_label, "Focus timer: 0:00 today. Start");
    assert_eq!(model.menu_title, "Focus timer");
    assert_eq!(model.sidebar_heading, "Focus timer");
    assert_eq!(model.hue, 200);
    assert_eq!(model.toggle_title, "Start");
    assert_eq!(model.round_badge, None);
}

#[test]
fn idle_goal_uses_next_activity_and_caps_the_painted_progress_at_one() {
    let mut summary = StudySummary {
        next: Some(NextStudySummary {
            subject: "Chemistry".into(),
            hue: 155,
        }),
        today_before: 30 * MIN,
        goal_minutes: 90,
        ..idle()
    };
    let model = timer_display(&summary, 0);
    assert_eq!(model.clock, "30:00");
    assert_eq!(model.detail, "of 1.5 h today");
    assert_eq!(model.progress, 1.0 / 3.0);
    assert_eq!(model.hue, 155);
    assert_eq!(model.menu_title, "Chemistry");
    assert_eq!(
        model.toggle_label,
        "Focus timer: 30:00 today. Start Chemistry"
    );

    summary.today_before = 90 * MIN;
    assert_eq!(timer_display(&summary, 0).detail, "Goal reached today");
    summary.today_before = 100 * MIN;
    let reached = timer_display(&summary, 0);
    assert_eq!(reached.clock, "1:40:00");
    assert_eq!(reached.progress, 1.0);
    assert_eq!(reached.detail, "Goal reached today");
}

#[test]
fn stopwatch_uses_prior_study_and_nonnegative_elapsed_time() {
    let summary = StudySummary {
        today_before: 30 * MIN,
        running: Some(RunningStudySummary {
            ends_at: None,
            ..countdown()
        }),
        ..idle()
    };
    let model = timer_display(&summary, 31 * MIN + 1_000);
    assert_eq!(model.phase, TimerPhase::Stopwatch);
    assert_eq!(model.clock, "1:01:00");
    assert_eq!(model.hue, 38);
    assert_eq!(model.toggle_label, "Focus timer: Maths, 1:01:00. Stop");
    assert_eq!(model.toggle_title, "Stop");
    assert_eq!(timer_display(&summary, 0).clock, "30:00");
}

#[test]
fn break_takes_precedence_rounds_up_and_uses_stop_accessibility() {
    let summary = StudySummary {
        running: Some(countdown()),
        break_until: Some(12_001),
        ..idle()
    };
    let model = timer_display(&summary, 11_000);
    assert_eq!(model.phase, TimerPhase::Break);
    assert_eq!(model.clock, "0:02");
    assert_eq!(model.detail, "Break · next round soon");
    assert_eq!(model.progress, 0.0);
    assert_eq!(model.sidebar_heading, "On a break");
    assert_eq!(
        model.toggle_label,
        "Focus timer: break, 0:02 left. End the session"
    );
    assert_eq!(model.toggle_title, "Stop");
    assert_eq!(timer_display(&summary, 12_002).clock, "0:00");
}

#[test]
fn countdown_matches_reference_round_clock_details_and_badge() {
    let mut summary = StudySummary {
        running: Some(countdown()),
        today_before: MIN,
        ..idle()
    };
    let model = timer_display(&summary, 6_000);
    assert_eq!(model.phase, TimerPhase::Countdown);
    assert_eq!(model.clock, "0:05");
    assert_eq!(model.progress, 0.5);
    assert_eq!(model.detail, "Round 2 of 4 · 1:05 today");
    assert_eq!(model.round_badge.as_deref(), Some("2/4"));
    assert_eq!(timer_display(&summary, 10_999).clock, "0:01");
    let expired = timer_display(&summary, 13_000);
    assert_eq!(expired.clock, "0:00");
    assert_eq!(expired.progress, 1.0);
    assert_eq!(expired.detail, "Round 2 of 4 · 1:12 today");

    summary.running.as_mut().unwrap().rounds = 1;
    assert_eq!(timer_display(&summary, 6_000).round_badge, None);
}

#[test]
fn invalid_countdown_duration_and_backward_clock_cannot_overflow_progress() {
    let mut summary = StudySummary {
        running: Some(countdown()),
        ..idle()
    };
    let before = timer_display(&summary, 0);
    assert_eq!(before.clock, "0:11");
    assert_eq!(before.progress, 0.0);

    summary.running.as_mut().unwrap().ends_at = Some(1_000);
    let zero = timer_display(&summary, 1_000);
    assert_eq!(zero.progress, 0.0);
    assert_eq!(zero.clock, "0:00");

    let far = timer_display(&summary, i64::MIN);
    assert_eq!(far.progress, 0.0);
    assert!(!far.clock.is_empty());
}
