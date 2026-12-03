//! Read-only layout and totals for the Focus page's study heatmap.

use jiff::{Span, civil::Date};

use crate::study::StudyDay;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FocusCalendarDay<'a> {
    pub day: &'a str,
    pub total_ms: i64,
    pub level: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FocusCalendar<'a> {
    /// Column-major cells, padded to Monday at the start of the first week.
    pub cells: Vec<Option<FocusCalendarDay<'a>>>,
    /// Month number (1–12) for the first week and weeks starting on days 1–7.
    pub month_headers: Vec<Option<i8>>,
    pub studied_days: usize,
    pub total_ms: i64,
    /// Absent when the user has not set a positive goal.
    pub met_goal: Option<usize>,
}

/// Derive a calendar for already aggregated, contiguous local civil days.
/// Invalid dates or gaps are rejected; no clock or time zone is consulted.
pub fn focus_calendar(days: &[StudyDay], goal_minutes: i64) -> Option<FocusCalendar<'_>> {
    let mut view = FocusCalendar {
        cells: Vec::new(),
        month_headers: Vec::new(),
        studied_days: 0,
        total_ms: 0,
        met_goal: (goal_minutes > 0).then_some(0),
    };
    let actual_goal_ms = i128::from(goal_minutes) * 60_000;
    let heat_goal_ms = i128::from(goal_minutes.max(60)) * 60_000;
    let mut previous: Option<Date> = None;
    for day in days {
        let date: Date = day.day.parse().ok()?;
        if let Some(previous) = previous {
            if date != previous.checked_add(Span::new().days(1)).ok()? {
                return None;
            }
        } else {
            let padding = date.weekday().to_monday_zero_offset() as usize;
            view.cells.resize(padding, None);
        }
        previous = Some(date);

        if view.month_headers.len() == view.cells.len() / 7 {
            let show_month = view.month_headers.is_empty() || date.day() <= 7;
            view.month_headers.push(show_month.then_some(date.month()));
        }
        let ms = i128::from(day.total);
        let level = if ms <= 0 {
            0
        } else if 4 * ms < heat_goal_ms {
            1
        } else if 5 * ms < 3 * heat_goal_ms {
            2
        } else if ms < heat_goal_ms {
            3
        } else {
            4
        };
        view.cells.push(Some(FocusCalendarDay {
            day: &day.day,
            total_ms: day.total,
            level,
        }));
        view.studied_days += usize::from(ms > 0);
        view.total_ms = view.total_ms.saturating_add(day.total);
        if let Some(count) = &mut view.met_goal {
            *count += usize::from(ms >= actual_goal_ms);
        }
    }
    Some(view)
}
