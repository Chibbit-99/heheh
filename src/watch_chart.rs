//! Numeric chart model for the bounded history of a watched value. No UI,
//! page reads, network, notifications, or watch state changes occur here.

use std::fmt::Write;

use crate::watch::{MAX_WATCH_HISTORY, WatchPoint, WatchTarget};

const WIDTH: f64 = 240.0;
const BASE_Y: f64 = 36.0;
const VALUE_HEIGHT: f64 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WatchChart {
    pub low: f64,
    pub high: f64,
    pub first_at: i64,
    pub last_at: i64,
    pub readings: usize,
    /// Numeric SVG path data only, with absolute M/L commands.
    pub path: String,
    pub last: ChartPoint,
    pub target_y: Option<f64>,
}

// JS toFixed rounds exact decimal ties upward here (all chart coordinates
// are nonnegative). The only half-tenth fractions exactly representable by
// f64 are .25 and .75. Normal Rust formatting handles the remaining cases.
fn one_decimal(value: f64) -> String {
    if matches!(value.fract(), 0.25 | 0.75) {
        format!("{:.1}", (value * 10.0).round() / 10.0)
    } else {
        format!("{value:.1}")
    }
}

fn elapsed(at: i64, first: i64) -> f64 {
    (i128::from(at) - i128::from(first)) as f64
}

/// Preserve the original chart geometry for ordered, finite readings.
/// Equal timestamps share a horizontal coordinate. Oversize histories retain
/// the latest samples; malformed values or decreasing times do not draw.
pub fn watch_chart(points: &[WatchPoint], target: Option<WatchTarget>) -> Option<WatchChart> {
    let points = &points[points.len().saturating_sub(MAX_WATCH_HISTORY)..];
    let first = points.first()?;
    let last = points.last()?;
    if points.len() < 2
        || points.iter().any(|point| !point.value.is_finite())
        || points.windows(2).any(|pair| pair[0].at > pair[1].at)
    {
        return None;
    }

    let (mut low, mut high) = (first.value, first.value);
    for point in points {
        low = low.min(point.value);
        high = high.max(point.value);
    }
    let span = high - low;
    if !span.is_finite() {
        return None;
    }
    let span = if span == 0.0 { 1.0 } else { span };
    let duration = elapsed(last.at, first.at).max(1.0);
    let y_of = |value: f64| BASE_Y - (value - low) / span * VALUE_HEIGHT;
    let project = |point: &WatchPoint| ChartPoint {
        x: elapsed(point.at, first.at) / duration * WIDTH,
        y: y_of(point.value),
    };

    let mut path = String::with_capacity(points.len() * 16);
    for (index, point) in points.iter().enumerate() {
        let ChartPoint { x, y } = project(point);
        if index != 0 {
            path.push(' ');
        }
        let command = if index == 0 { 'M' } else { 'L' };
        let _ = write!(path, "{command}{},{}", one_decimal(x), one_decimal(y));
    }
    let target_y = target
        .filter(|target| (low..=high).contains(&target.value))
        .map(|target| y_of(target.value));
    Some(WatchChart {
        low,
        high,
        first_at: first.at,
        last_at: last.at,
        readings: points.len(),
        path,
        last: project(last),
        target_y,
    })
}
