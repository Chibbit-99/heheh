use serde::{Deserialize, Serialize};

pub const STUDY_FOCUS_MINUTES: i64 = 25;
pub const STUDY_BREAK_MINUTES: i64 = 5;
pub const FOCUS_SESSION_MINUTES: [i64; 3] = [15, 25, 50];
pub const MAX_WAIT_MS: i64 = i32::MAX as i64;
const MINUTE_MS: i64 = 60_000;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct FocusTimer {
    pub focus_mode: bool,
    pub focus_until: i64,
    pub focus_break_until: i64,
    pub study_round: u32,
    pub study_rounds: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusEvent {
    Ended,
    Break { round: u32, rounds: u32 },
    Round { round: u32, rounds: u32 },
    Done { rounds: u32 },
}

impl FocusTimer {
    pub fn study_session(now: i64, rounds: u32) -> Self {
        Self {
            focus_mode: true,
            focus_until: now.saturating_add(STUDY_FOCUS_MINUTES * MINUTE_MS),
            focus_break_until: 0,
            study_round: 1,
            study_rounds: rounds,
        }
    }

    /// Reconcile with the current time at startup, after an edit, and when the event-loop timer fires.
    pub fn tick(&mut self, now: i64) -> Option<FocusEvent> {
        if self.focus_break_until > 0 {
            if self.study_round == 0 {
                self.focus_break_until = 0;
                return None;
            }
            if self.focus_break_until > now {
                return None;
            }
            self.study_round = self.study_round.saturating_add(1);
            self.focus_break_until = 0;
            self.focus_mode = true;
            self.focus_until = now.saturating_add(STUDY_FOCUS_MINUTES * MINUTE_MS);
            return Some(FocusEvent::Round {
                round: self.study_round,
                rounds: self.study_rounds,
            });
        }
        if !self.focus_mode {
            self.focus_until = 0;
            self.study_round = 0;
            return None;
        }
        if self.focus_until <= 0 || self.focus_until > now {
            return None;
        }
        self.focus_mode = false;
        self.focus_until = 0;
        if self.study_round > 0 && self.study_round < self.study_rounds {
            self.focus_break_until = now.saturating_add(STUDY_BREAK_MINUTES * MINUTE_MS);
            return Some(FocusEvent::Break {
                round: self.study_round,
                rounds: self.study_rounds,
            });
        }
        let studied = self.study_round > 0;
        self.study_round = 0;
        Some(if studied {
            FocusEvent::Done {
                rounds: self.study_rounds,
            }
        } else {
            FocusEvent::Ended
        })
    }

    pub fn next_delay(&self, now: i64) -> Option<u64> {
        let until = if self.study_round > 0 && self.focus_break_until > 0 {
            self.focus_break_until
        } else if self.focus_mode {
            self.focus_until
        } else {
            0
        };
        (until > 0).then(|| until.saturating_sub(now).clamp(0, MAX_WAIT_MS) as u64)
    }
}
