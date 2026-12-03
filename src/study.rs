use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const STUDY_HUES: [u16; 8] = [200, 155, 38, 285, 0, 240, 95, 330];
pub const MAX_STUDY_SUBJECTS: usize = 24;
pub const MAX_STUDY_SUBJECT_NAME: usize = 40;
pub const STUDY_HISTORY_DAYS: u16 = 84;
pub const MIN_STUDY_SESSION_MS: i64 = 10_000;
pub const MAX_DISTRACTION_TIMES: usize = 100;
pub const STUDY_FOCUS_CHOICES: [u16; 8] = [15, 20, 25, 30, 45, 50, 60, 90];
pub const STUDY_BREAK_CHOICES: [u16; 5] = [3, 5, 10, 15, 20];
pub const STUDY_ROUND_CHOICES: [u16; 6] = [1, 2, 3, 4, 6, 8];
pub const STUDY_GOALS: [u16; 8] = [0, 60, 120, 180, 240, 300, 360, 480];
pub const STUDY_IDLE_CHOICES: [u16; 5] = [0, 2, 5, 10, 15];
pub const DEFAULT_STUDY_SUBJECTS: [(&str, u16); 1] = [("Focus", 200)];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudySubject {
    pub id: String,
    pub name: String,
    pub hue: u16,
}

pub type DistractionCounts = BTreeMap<String, u64>;

/// A recorded session. Times are Unix milliseconds.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudySession {
    pub id: String,
    pub subject_id: String,
    pub start: i64,
    pub end: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distractions: Option<DistractionCounts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gave_in: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distraction_times: Option<Vec<i64>>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyRunning {
    pub subject_id: String,
    pub started_at: i64,
    pub focus_mode_by_timer: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounds: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distractions: Option<DistractionCounts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distraction_times: Option<Vec<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gave_in: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyBreak {
    pub subject_id: String,
    pub until: i64,
    pub round: u16,
    pub rounds: u16,
    pub focus_mode_by_timer: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<StudyMode>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StudyMode {
    Stopwatch,
    Countdown,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StudySound {
    Chime,
    Bell,
    Soft,
    None,
}

pub const STUDY_SOUNDS: [(StudySound, &str); 4] = [
    (StudySound::Chime, "Chime"),
    (StudySound::Bell, "Bell"),
    (StudySound::Soft, "Soft"),
    (StudySound::None, "None"),
];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyPrefs {
    pub goal_minutes: u16,
    pub idle_minutes: u16,
    pub focus_mode: bool,
    pub mode: StudyMode,
    pub focus_minutes: u16,
    pub break_minutes: u16,
    pub rounds: u16,
    pub sound: StudySound,
    pub volume: u8,
}

pub const DEFAULT_STUDY_PREFS: StudyPrefs = StudyPrefs {
    goal_minutes: 180,
    idle_minutes: 5,
    focus_mode: false,
    mode: StudyMode::Stopwatch,
    focus_minutes: 25,
    break_minutes: 5,
    rounds: 4,
    sound: StudySound::Chime,
    volume: 60,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyDay {
    /// A local calendar date as YYYY-MM-DD.
    pub day: String,
    pub total: i64,
    pub by_subject: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DistractionCount {
    pub host: String,
    pub count: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StudyPausedReason {
    Away,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyState {
    pub subjects: Vec<StudySubject>,
    pub running: Option<StudyRunning>,
    pub on_break: Option<StudyBreak>,
    pub prefs: StudyPrefs,
    pub today: Vec<StudySession>,
    pub days: Vec<StudyDay>,
    pub streak: usize,
    pub paused_reason: Option<StudyPausedReason>,
    pub distractions: Vec<DistractionCount>,
    pub gave_in: u64,
    pub now: i64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningStudySummary {
    pub subject: String,
    pub hue: u16,
    pub started_at: i64,
    pub ends_at: Option<i64>,
    pub round: u16,
    pub rounds: u16,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NextStudySummary {
    pub subject: String,
    pub hue: u16,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudySummary {
    pub running: Option<RunningStudySummary>,
    pub break_until: Option<i64>,
    pub next: Option<NextStudySummary>,
    pub mode: StudyMode,
    pub today_before: i64,
    pub goal_minutes: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudySlice {
    pub day: String,
    pub ms: i64,
}

#[cfg(feature = "desktop")]
fn local_date(timestamp: i64, zone: &jiff::tz::TimeZone) -> Option<jiff::civil::Date> {
    Some(
        jiff::Timestamp::from_millisecond(timestamp)
            .ok()?
            .to_zoned(zone.clone())
            .date(),
    )
}

#[cfg(feature = "desktop")]
fn midnight(day: jiff::civil::Date, zone: &jiff::tz::TimeZone) -> Option<i64> {
    Some(
        zone.to_zoned(day.at(0, 0, 0, 0))
            .ok()?
            .timestamp()
            .as_millisecond(),
    )
}

#[cfg(feature = "desktop")]
pub fn study_day_key(time: i64) -> Option<String> {
    Some(local_date(time, &jiff::tz::TimeZone::system())?.to_string())
}

#[cfg(feature = "desktop")]
pub fn split_by_day(start: i64, end: i64) -> Option<Vec<StudySlice>> {
    split_by_day_in(start, end, &jiff::tz::TimeZone::system())
}

/// Divide elapsed time at local civil midnights rather than after each 24 hours.
#[cfg(feature = "desktop")]
pub fn split_by_day_in(start: i64, end: i64, zone: &jiff::tz::TimeZone) -> Option<Vec<StudySlice>> {
    let mut parts = Vec::new();
    if start >= end {
        return Some(parts);
    }
    // Reject invalid endpoints before beginning the calendar traversal.
    local_date(end, zone)?;
    let mut from = start;
    while from < end {
        let day = local_date(from, zone)?;
        let tomorrow = day.checked_add(jiff::Span::new().days(1)).ok()?;
        let to = end.min(midnight(tomorrow, zone)?);
        if to <= from {
            return None;
        }
        parts.push(StudySlice {
            day: day.to_string(),
            ms: to.checked_sub(from)?,
        });
        from = to;
    }
    Some(parts)
}

#[cfg(feature = "desktop")]
pub fn study_days(sessions: &[StudySession], now: i64, count: u16) -> Option<Vec<StudyDay>> {
    study_days_in(sessions, now, count, &jiff::tz::TimeZone::system())
}

#[cfg(feature = "desktop")]
pub fn study_days_in(
    sessions: &[StudySession],
    now: i64,
    count: u16,
    zone: &jiff::tz::TimeZone,
) -> Option<Vec<StudyDay>> {
    use std::collections::HashMap;

    let mut days = Vec::with_capacity(count.into());
    if count == 0 {
        return Some(days);
    }
    let one_day = jiff::Span::new().days(1);
    let today = local_date(now, zone)?;
    let first = today.checked_sub(jiff::Span::new().days(count - 1)).ok()?;
    let earliest = midnight(first, zone)?;
    let after_today = midnight(today.checked_add(one_day).ok()?, zone)?;

    let mut date = first;
    let mut keys = HashMap::new();
    for index in 0..usize::from(count) {
        let key = date.to_string();
        keys.insert(key.clone(), index);
        days.push(StudyDay {
            day: key,
            total: 0,
            by_subject: BTreeMap::new(),
        });
        date = date.checked_add(one_day).ok()?;
    }

    for session in sessions {
        // Ignore out-of-window portions before splitting to bound the amount of work.
        let start = session.start.max(earliest);
        let end = session.end.min(after_today);
        if start >= end {
            continue;
        }
        for part in split_by_day_in(start, end, zone)? {
            let Some(&index) = keys.get(&part.day) else {
                continue;
            };
            let day = &mut days[index];
            day.total = day.total.saturating_add(part.ms);
            let elapsed = day
                .by_subject
                .entry(session.subject_id.clone())
                .or_default();
            *elapsed = elapsed.saturating_add(part.ms);
        }
    }
    Some(days)
}

pub fn study_streak(days: &[StudyDay]) -> usize {
    let ending = if days.last().is_some_and(|day| day.total == 0) {
        &days[..days.len() - 1]
    } else {
        days
    };
    ending.iter().rev().take_while(|day| day.total > 0).count()
}

pub fn stopwatch(ms: i64) -> String {
    let seconds = ms.max(0) / 1_000;
    let hours = seconds / 3_600;
    let minutes = seconds / 60 % 60;
    let seconds = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn study_duration(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match (hours, minutes) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

pub fn short_duration(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    match (hours, minutes) {
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

pub fn goal_label(minutes: i64) -> String {
    if minutes == 0 {
        "No goal".to_owned()
    } else {
        study_duration(minutes.saturating_mul(60_000))
    }
}
