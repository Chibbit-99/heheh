//! Interaction model for the two-press confirmation used on internal pages.
use std::time::Duration;
pub const CONFIRM_WINDOW: Duration = Duration::from_secs(4);
pub const DEFAULT_CONFIRM_LABEL: &str = "Are you sure?";
pub const ARIA_LIVE: &str = "polite";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Press {
    Ask,
    Confirm,
}
#[derive(Clone, Debug, Default)]
pub struct ConfirmButton {
    asking_since: Option<Duration>,
}
impl ConfirmButton {
    /// Timestamps should use the same monotonic clock.
    pub fn is_asking(&self, now: Duration) -> bool {
        self.asking_since
            .and_then(|since| now.checked_sub(since))
            .is_some_and(|elapsed| elapsed < CONFIRM_WINDOW)
    }
    pub fn press(&mut self, now: Duration) -> Press {
        if self.is_asking(now) {
            self.asking_since = None;
            Press::Confirm
        } else {
            self.asking_since = Some(now);
            Press::Ask
        }
    }
    pub fn blur(&mut self) {
        self.asking_since = None;
    }
    pub fn label<'a>(
        &self,
        now: Duration,
        idle_label: &'a str,
        confirm_label: Option<&'a str>,
    ) -> &'a str {
        if self.is_asking(now) {
            confirm_label.unwrap_or(DEFAULT_CONFIRM_LABEL)
        } else {
            idle_label
        }
    }
}
