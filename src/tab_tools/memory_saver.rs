use std::time::{Duration, Instant};

pub const CHECK_MS: u64 = 20_000;
pub const MIN_IDLE_MS: u64 = 60_000;
pub const PER_CHECK: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryInfo {
    pub total_kb: u64,
    pub free_kb: u64,
}

pub fn is_short_of_memory(info: MemoryInfo) -> bool {
    info.total_kb > 0
        && (u128::from(info.free_kb) * 10 < u128::from(info.total_kb) || info.free_kb < 700 * 1024)
}

/// A single check. Run this at `CHECK_MS` on the browser event loop.
pub fn check(
    enabled: bool,
    memory: impl FnOnce() -> Option<MemoryInfo>,
    sleep_oldest: impl FnOnce(usize, u64) -> usize,
) -> usize {
    if enabled && memory().is_some_and(is_short_of_memory) {
        sleep_oldest(PER_CHECK, MIN_IDLE_MS)
    } else {
        0
    }
}

/// A host-driven memory-pressure interval. The host schedules the next timer
/// from `next_delay`; this owns no thread, reads no OS state and sleeps no tabs.
pub struct MemorySaverCadence {
    next: Option<Instant>,
}

impl MemorySaverCadence {
    pub fn start(now: Instant) -> Self {
        Self {
            next: now.checked_add(Duration::from_millis(CHECK_MS)),
        }
    }

    pub fn next_delay(&self, now: Instant) -> Option<Duration> {
        self.next.map(|next| next.saturating_duration_since(now))
    }

    pub fn cancel(&mut self) {
        self.next = None;
    }

    /// Run one check on a due tick. A late timer does not replay earlier ticks.
    /// Returns `None` if early or cancelled, or the result of `check` if due.
    pub fn on_timer(
        &mut self,
        now: Instant,
        enabled: impl FnOnce() -> bool,
        memory: impl FnOnce() -> Option<MemoryInfo>,
        sleep_oldest: impl FnOnce(usize, u64) -> usize,
    ) -> Option<usize> {
        if now < self.next? {
            return None;
        }
        self.next = now.checked_add(Duration::from_millis(CHECK_MS));
        Some(check(enabled(), memory, sleep_oldest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_low_memory_by_share_or_absolute() {
        assert!(!is_short_of_memory(MemoryInfo {
            total_kb: 1_000_000,
            free_kb: 900_000
        }));
        assert!(is_short_of_memory(MemoryInfo {
            total_kb: 1_000_000,
            free_kb: 50_000
        }));
        assert!(!is_short_of_memory(MemoryInfo {
            total_kb: 0,
            free_kb: 0
        }));
        assert!(is_short_of_memory(MemoryInfo {
            total_kb: 10_000_000,
            free_kb: 800_000
        }));
    }

    #[test]
    fn check_sleeps_oldest_when_short_and_enabled() {
        let mut slept = 0;
        let n = check(
            true,
            || {
                Some(MemoryInfo {
                    total_kb: 1_000_000,
                    free_kb: 10_000,
                })
            },
            |count, min_idle| {
                assert_eq!(count, PER_CHECK);
                assert_eq!(min_idle, MIN_IDLE_MS);
                slept = count;
                count
            },
        );
        assert_eq!(n, PER_CHECK);
        assert_eq!(slept, PER_CHECK);
    }

    #[test]
    fn check_does_nothing_when_disabled_or_not_short() {
        assert_eq!(
            check(
                false,
                || Some(MemoryInfo {
                    total_kb: 1,
                    free_kb: 1
                }),
                |_, _| panic!("sleep")
            ),
            0
        );
        assert_eq!(
            check(
                true,
                || Some(MemoryInfo {
                    total_kb: 1_000_000,
                    free_kb: 900_000
                }),
                |_, _| panic!("sleep")
            ),
            0
        );
        assert_eq!(check(true, || None, |_, _| panic!("sleep")), 0);
    }

    #[test]
    fn cadence_waits_twenty_seconds_and_forwards_one_pressure_check() {
        let start = Instant::now();
        let period = Duration::from_millis(20_000);
        let due = start + period;
        let early = due - Duration::from_millis(1);
        let mut cadence = MemorySaverCadence::start(start);
        assert_eq!(cadence.next_delay(start), Some(period));
        assert_eq!(cadence.next_delay(early), Some(Duration::from_millis(1)));
        assert_eq!(
            cadence.on_timer(
                early,
                || panic!("early tick checked settings"),
                || panic!("early tick read memory"),
                |_, _| panic!("early tick slept tabs"),
            ),
            None
        );

        let mut receipt = None;
        assert_eq!(
            cadence.on_timer(
                due,
                || true,
                || Some(MemoryInfo {
                    total_kb: 1024 * 1024,
                    free_kb: 32 * 1024,
                }),
                |count, idle_ms| {
                    receipt = Some((count, idle_ms));
                    1
                },
            ),
            Some(1)
        );
        assert_eq!(receipt, Some((2, 60_000)));
        assert_eq!(cadence.next_delay(due), Some(period));
    }

    #[test]
    fn a_late_tick_does_not_replay_or_read_memory_while_disabled() {
        let start = Instant::now();
        let late = start + Duration::from_secs(95);
        let mut cadence = MemorySaverCadence::start(start);
        assert_eq!(cadence.next_delay(late), Some(Duration::ZERO));
        assert_eq!(
            cadence.on_timer(
                late,
                || false,
                || panic!("disabled tick read memory"),
                |_, _| panic!("disabled tick slept tabs"),
            ),
            Some(0)
        );
        assert_eq!(
            cadence.on_timer(
                late,
                || panic!("late tick replayed"),
                || panic!("late tick replayed"),
                |_, _| panic!("late tick replayed"),
            ),
            None
        );

        let next = late + Duration::from_secs(20);
        let mut sampled = false;
        assert_eq!(
            cadence.on_timer(
                next,
                || true,
                || {
                    sampled = true;
                    None
                },
                |_, _| panic!("missing sample slept tabs"),
            ),
            Some(0)
        );
        assert!(sampled);
    }

    #[test]
    fn cancellation_ignores_an_already_enqueued_timer() {
        let start = Instant::now();
        let mut cadence = MemorySaverCadence::start(start);
        cadence.cancel();
        cadence.cancel();
        assert_eq!(cadence.next_delay(start), None);
        let late = start + Duration::from_secs(60);
        assert_eq!(cadence.next_delay(late), None);
        assert_eq!(
            cadence.on_timer(
                late,
                || panic!("cancelled tick checked settings"),
                || panic!("cancelled tick read memory"),
                |_, _| panic!("cancelled tick slept tabs"),
            ),
            None
        );
    }
}
