use serde::{Deserialize, Serialize};

use crate::snooze::{MAX_SNOOZED, SnoozedTab, snooze_host};

pub const TICK_MS: u64 = 30_000;
pub const FIRST_TICK_MS: u64 = 4_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnoozeLimit;

impl std::fmt::Display for SnoozeLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "You can snooze {MAX_SNOOZED} tabs at most.")
    }
}
impl std::error::Error for SnoozeLimit {}

/// Profile-owned data. The browser calls `tick` from its foreground event loop.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct SnoozedTabs(Vec<SnoozedTab>);

impl SnoozedTabs {
    pub fn list(&self) -> Vec<&SnoozedTab> {
        let mut tabs = self.0.iter().collect::<Vec<_>>();
        tabs.sort_by_key(|tab| tab.wake_at);
        tabs
    }
    pub fn add(&mut self, mut tab: SnoozedTab) -> Result<(), SnoozeLimit> {
        if self.0.len() >= MAX_SNOOZED {
            return Err(SnoozeLimit);
        }
        // The original slices by UTF-16 code units; keep whole characters so
        // surrogate pairs are never split.
        let mut length = 0;
        tab.title = tab
            .title
            .chars()
            .take_while(|ch| {
                length += ch.len_utf16();
                length <= 300
            })
            .collect();
        self.0.push(tab);
        Ok(())
    }
    pub fn take(&mut self, id: &str) -> Option<SnoozedTab> {
        self.0
            .iter()
            .position(|tab| tab.id == id)
            .map(|i| self.0.remove(i))
    }
    pub fn visited(&mut self, address: &str, wake: impl FnMut(&SnoozedTab) -> bool) -> usize {
        let host = snooze_host(address);
        if host.is_empty() {
            return 0;
        }
        self.wake_matching(|tab| tab.wake_host.as_deref() == Some(&host), wake)
    }
    pub fn tick(&mut self, now: i64, wake: impl FnMut(&SnoozedTab) -> bool) -> usize {
        self.wake_matching(|tab| tab.wake_at <= now, wake)
    }
    fn wake_matching(
        &mut self,
        matches: impl Fn(&SnoozedTab) -> bool,
        mut wake: impl FnMut(&SnoozedTab) -> bool,
    ) -> usize {
        self.0.sort_by_key(|tab| tab.wake_at);
        let mut woken = 0;
        let mut blocked = false;
        self.0.retain(|tab| {
            if blocked || !matches(tab) {
                return true;
            }
            if wake(tab) {
                woken += 1;
                false
            } else {
                blocked = true;
                true
            }
        });
        woken
    }
}
