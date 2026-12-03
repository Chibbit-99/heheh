//! Clock-injected presentation for the sidebar and toolbar study timer.

use crate::study::{StudySummary, stopwatch};

const DEFAULT_HUE: u16 = 200;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimerPhase {
    Idle,
    Stopwatch,
    Countdown,
    Break,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimerDisplay<'a> {
    pub phase: TimerPhase,
    pub clock: String,
    pub detail: String,
    /// Fraction of the goal or round shown by the ring/bar, in [0, 1].
    pub progress: f64,
    pub hue: u16,
    pub menu_title: &'a str,
    pub sidebar_heading: &'a str,
    pub toggle_label: String,
    pub toggle_title: &'static str,
    /// Shown by the toolbar when layout is not compact.
    pub round_badge: Option<String>,
}

fn remaining_clock(until: i64, now: i64) -> String {
    let remaining = until.saturating_sub(now).max(0);
    stopwatch(remaining.saturating_add(999))
}

/// Present a supplied study summary without running a timer or reading a clock.
pub fn timer_display(summary: &StudySummary, now: i64) -> TimerDisplay<'_> {
    let running = summary.running.as_ref();
    let activity = running
        .map(|run| (run.subject.as_str(), run.hue))
        .or_else(|| {
            summary
                .next
                .as_ref()
                .map(|next| (next.subject.as_str(), next.hue))
        });
    let (menu_title, hue) = activity.unwrap_or(("Focus timer", DEFAULT_HUE));
    let elapsed = running.map_or(0, |run| now.saturating_sub(run.started_at).max(0));
    let today = summary.today_before.saturating_add(elapsed).max(0);
    let mut round_badge = None;
    let (phase, clock, progress, detail) = if let Some(until) = summary.break_until {
        (
            TimerPhase::Break,
            remaining_clock(until, now),
            0.0,
            "Break · next round soon".into(),
        )
    } else if let Some((run, end)) = running.and_then(|run| run.ends_at.map(|end| (run, end))) {
        let length = end.saturating_sub(run.started_at);
        let remaining = end.saturating_sub(now).max(0);
        let progress = if length > 0 {
            (1.0 - remaining as f64 / length as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if run.rounds > 1 {
            round_badge = Some(format!("{}/{}", run.round, run.rounds));
        }
        (
            TimerPhase::Countdown,
            remaining_clock(end, now),
            progress,
            format!(
                "Round {} of {} · {} today",
                run.round,
                run.rounds,
                stopwatch(today)
            ),
        )
    } else {
        let goal = i64::from(summary.goal_minutes) * 60_000;
        let (progress, detail) = if goal == 0 {
            (0.0, "today".into())
        } else if today >= goal {
            (1.0, "Goal reached today".into())
        } else {
            (
                today as f64 / goal as f64,
                format!("of {} h today", f64::from(summary.goal_minutes) / 60.0),
            )
        };
        (
            if running.is_some() {
                TimerPhase::Stopwatch
            } else {
                TimerPhase::Idle
            },
            stopwatch(today),
            progress,
            detail,
        )
    };
    let toggle_label = if phase == TimerPhase::Break {
        format!("Focus timer: break, {clock} left. End the session")
    } else if let Some(run) = running {
        format!("Focus timer: {}, {clock}. Stop", run.subject)
    } else {
        let subject = activity.map_or("", |(subject, _)| subject);
        format!("Focus timer: {clock} today. Start {subject}")
            .trim_end()
            .to_owned()
    };
    TimerDisplay {
        phase,
        clock,
        detail,
        progress,
        hue,
        menu_title,
        sidebar_heading: if phase == TimerPhase::Break {
            "On a break"
        } else {
            menu_title
        },
        toggle_label,
        toggle_title: if phase == TimerPhase::Idle {
            "Start"
        } else {
            "Stop"
        },
        round_badge,
    }
}
