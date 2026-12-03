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
}
