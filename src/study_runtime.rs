//! Clock-injected study-session transitions. The caller owns timers, storage,
//! subject validation, generated IDs and any Focus Mode side effects.

use serde::{Deserialize, Serialize};

use crate::study::{
    MIN_STUDY_SESSION_MS, StudyMode, StudyPausedReason, StudyPrefs, StudyRunning, StudySession,
};

const MS_PER_MINUTE: i64 = 60_000;
const MAX_SESSION_MS: i64 = 16 * 60 * MS_PER_MINUTE;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StudyRuntime {
    pub running: Option<StudyRunning>,
    pub heartbeat: Option<i64>,
    pub paused_reason: Option<StudyPausedReason>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StartOptions {
    pub mode: Option<StudyMode>,
    pub focus_mode: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StudyTransition {
    #[default]
    Unchanged,
    Started,
    Stopped,
    PausedAway,
    CountdownEnded {
        round: u16,
        rounds: u16,
    },
    Recovered,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StudyStep {
    pub transition: StudyTransition,
    pub session: Option<StudySession>,
    pub set_focus_mode: Option<bool>,
}

impl StudyRuntime {
    /// Start or switch subjects. Re-selecting the same subject and timer mode
    /// without stopping does not restart it.
    pub fn start(
        &mut self,
        subject_id: &str,
        now: i64,
        prefs: &StudyPrefs,
        options: StartOptions,
        focus_on: bool,
        finished_session_id: &str,
    ) -> StudyStep {
        let countdown = options.mode.unwrap_or(prefs.mode) == StudyMode::Countdown;
        if self.running.as_ref().is_some_and(|running| {
            running.subject_id == subject_id && countdown == running.ends_at.is_some()
        }) {
            return StudyStep::default();
        }
        let previous = self.running.take();
        let keep_focus = previous.as_ref().is_some_and(|run| run.focus_mode_by_timer);
        let turn_on = options.focus_mode.unwrap_or(prefs.focus_mode) && !focus_on;
        self.running = Some(StudyRunning {
            subject_id: subject_id.into(),
            started_at: now,
            focus_mode_by_timer: turn_on || keep_focus,
            ends_at: countdown
                .then(|| now.saturating_add(i64::from(prefs.focus_minutes) * MS_PER_MINUTE)),
            round: countdown.then_some(1),
            rounds: countdown.then_some(prefs.rounds),
            distractions: None,
            distraction_times: None,
            gave_in: None,
        });
        self.heartbeat = Some(now);
        self.paused_reason = None;
        StudyStep {
            transition: StudyTransition::Started,
            session: previous.and_then(|run| finished(run, now, finished_session_id)),
            set_focus_mode: turn_on.then_some(true),
        }
    }

    pub fn stop(&mut self, at: i64, now: i64, focus_on: bool, session_id: &str) -> StudyStep {
        self.end(at.min(now), focus_on, session_id, StudyTransition::Stopped)
    }

    /// Update the heartbeat, stop at the scheduled end rather than a late tick,
    /// or pause at the instant the caller's idle clock last recorded activity.
    pub fn tick(
        &mut self,
        now: i64,
        idle_seconds: u64,
        prefs: &StudyPrefs,
        focus_on: bool,
        session_id: &str,
    ) -> StudyStep {
        let Some(run) = self.running.as_ref() else {
            return StudyStep::default();
        };
        if let Some(end) = run.ends_at.filter(|end| now >= *end) {
            let transition = StudyTransition::CountdownEnded {
                round: run.round.unwrap_or(1),
                rounds: run.rounds.unwrap_or(1),
            };
            return self.end(end, focus_on, session_id, transition);
        }
        let idle_limit = u64::from(prefs.idle_minutes) * 60;
        if idle_limit > 0 && idle_seconds >= idle_limit {
            let idle_ms = i64::try_from(idle_seconds.saturating_mul(1_000)).unwrap_or(i64::MAX);
            return self.end(
                now.saturating_sub(idle_ms),
                focus_on,
                session_id,
                StudyTransition::PausedAway,
            );
        }
        self.heartbeat = Some(now);
        StudyStep::default()
    }

    /// Recover a timer left running by a prior process without counting time
    /// the browser was closed or passing a saved countdown's scheduled end.
    pub fn recover(&mut self, now: i64, focus_on: bool, session_id: &str) -> StudyStep {
        let Some(run) = self.running.as_ref() else {
            return StudyStep::default();
        };
        let last = self
            .heartbeat
            .filter(|seen| *seen >= run.started_at)
            .unwrap_or(run.started_at)
            .min(now)
            .min(run.ends_at.unwrap_or(i64::MAX));
        self.end(last, focus_on, session_id, StudyTransition::Recovered)
    }

    fn end(
        &mut self,
        at: i64,
        focus_on: bool,
        session_id: &str,
        transition: StudyTransition,
    ) -> StudyStep {
        let Some(run) = self.running.take() else {
            return StudyStep::default();
        };
        self.heartbeat = None;
        self.paused_reason =
            (transition == StudyTransition::PausedAway).then_some(StudyPausedReason::Away);
        let turn_off = run.focus_mode_by_timer && focus_on;
        StudyStep {
            transition,
            session: finished(run, at, session_id),
            set_focus_mode: turn_off.then_some(false),
        }
    }
}

fn finished(run: StudyRunning, at: i64, id: &str) -> Option<StudySession> {
    let length = at.saturating_sub(run.started_at).min(MAX_SESSION_MS);
    (length >= MIN_STUDY_SESSION_MS).then(|| StudySession {
        id: id.into(),
        subject_id: run.subject_id,
        start: run.started_at,
        end: run.started_at.saturating_add(length),
        distractions: run.distractions,
        gave_in: run.gave_in,
        distraction_times: run.distraction_times.filter(|times| !times.is_empty()),
    })
}
