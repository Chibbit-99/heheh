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
