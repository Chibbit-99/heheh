//! Pure accent decisions for the fun flags. Timers, DOM state and audio are
//! deliberately left to the application layer.

use std::time::Duration;

pub const ACCENT_CHROMA: f64 = 0.15;
pub const DAY_REFRESH: Duration = Duration::from_secs(600);
pub const DISCO_REFRESH: Duration = Duration::from_secs(1);
const DISCO_PERIOD_MS: f64 = 120_000.0;
const DAY: [(f64, f64); 7] = [
    (0.0, 265.0),
    (6.0, 320.0),
    (8.0, 30.0),
    (12.0, 200.0),
    (17.0, 60.0),
    (20.0, 300.0),
    (24.0, 265.0),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentMode {
    Daylight,
    Disco,
}

impl AccentMode {
    pub fn refresh_interval(self) -> Duration {
        match self {
            Self::Daylight => DAY_REFRESH,
            Self::Disco => DISCO_REFRESH,
        }
    }
}

pub fn accent_mode(flags: &[&str], prefers_reduced_motion: bool) -> Option<AccentMode> {
    if flags.contains(&"disco-accent") {
        // Match the reference precedence: when both flags are enabled,
        // reduced motion suppresses disco without falling back to daylight.
        (!prefers_reduced_motion).then_some(AccentMode::Disco)
    } else {
        flags.contains(&"day-cycle").then_some(AccentMode::Daylight)
    }
}

/// Computes the reference linear interpolation for a local decimal hour.
pub fn hue_at(hour: f64) -> Option<u16> {
    if !(0.0..24.0).contains(&hour) {
        return None;
    }
    for window in DAY.windows(2) {
        let [(from_hour, from_hue), (to_hour, to_hue)] = [window[0], window[1]];
        if hour < to_hour {
            let hue = from_hue + ((to_hue - from_hue) * (hour - from_hour)) / (to_hour - from_hour);
            return Some(hue.round() as u16);
        }
    }
    None
}

/// Paints only from the local clock's hour and minute, like the original.
pub fn daylight_hue(hour: u8, minute: u8) -> Option<u16> {
    if minute >= 60 {
        return None;
    }
    hue_at(f64::from(hour) + f64::from(minute) / 60.0)
}

/// One turn every two minutes, based on wall-clock Unix milliseconds.
pub fn disco_hue(unix_ms: u64) -> u16 {
    (((unix_ms as f64 / DISCO_PERIOD_MS) % 1.0) * 360.0).round() as u16
}
