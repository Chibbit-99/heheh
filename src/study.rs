use std::collections::BTreeMap;

use indexmap::IndexMap;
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
    #[serde(default = "default_study_sound")]
    pub sound: StudySound,
    #[serde(default = "default_study_volume")]
    pub volume: u8,
}

fn default_study_sound() -> StudySound {
    StudySound::Chime
}

fn default_study_volume() -> u8 {
    60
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
    /// Preserve insertion order for equally ranked activities in weekly recaps.
    pub by_subject: IndexMap<String, i64>,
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
            by_subject: IndexMap::new(),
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

/// Validate an untrusted subject input using JavaScript's UTF-16 length limit.
pub fn is_study_subject_input(value: &serde_json::Value) -> bool {
    let Some(name) = value.get("name").and_then(serde_json::Value::as_str) else {
        return false;
    };
    let Some(hue) = value.get("hue").and_then(serde_json::Value::as_f64) else {
        return false;
    };
    // JavaScript trim() includes BOM but excludes U+0085.
    let js_space = |c: char| matches!(c, '\u{0009}'..='\u{000d}' | ' ' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}');
    !name.trim_matches(js_space).is_empty()
        && name.encode_utf16().count() <= MAX_STUDY_SUBJECT_NAME
        && STUDY_HUES.iter().any(|&choice| f64::from(choice) == hue)
}

/// Apply valid fields from an untrusted partial preference update, preserving
/// the current value of every invalid or absent field.
pub fn sanitize_study_prefs(patch: &serde_json::Value, current: &StudyPrefs) -> StudyPrefs {
    fn integer(value: Option<&serde_json::Value>, max: u16) -> Option<u16> {
        let number = value?.as_f64()?;
        (number >= 0.0 && number <= f64::from(max) && number.fract() == 0.0)
            .then_some(number as u16)
    }
    fn choice(value: Option<&serde_json::Value>, choices: &[u16], fallback: u16) -> u16 {
        integer(value, u16::MAX)
            .filter(|n| choices.contains(n))
            .unwrap_or(fallback)
    }
    let mut prefs = current.clone();
    prefs.goal_minutes = integer(patch.get("goalMinutes"), 24 * 60).unwrap_or(current.goal_minutes);
    prefs.idle_minutes = choice(
        patch.get("idleMinutes"),
        &STUDY_IDLE_CHOICES,
        current.idle_minutes,
    );
    prefs.focus_mode = patch
        .get("focusMode")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(current.focus_mode);
    prefs.mode = match patch.get("mode").and_then(serde_json::Value::as_str) {
        Some("stopwatch") => StudyMode::Stopwatch,
        Some("countdown") => StudyMode::Countdown,
        _ => current.mode,
    };
    prefs.focus_minutes = choice(
        patch.get("focusMinutes"),
        &STUDY_FOCUS_CHOICES,
        current.focus_minutes,
    );
    prefs.break_minutes = choice(
        patch.get("breakMinutes"),
        &STUDY_BREAK_CHOICES,
        current.break_minutes,
    );
    prefs.rounds = choice(patch.get("rounds"), &STUDY_ROUND_CHOICES, current.rounds);
    prefs.sound = match patch.get("sound").and_then(serde_json::Value::as_str) {
        Some("chime") => StudySound::Chime,
        Some("bell") => StudySound::Bell,
        Some("soft") => StudySound::Soft,
        Some("none") => StudySound::None,
        _ => current.sound,
    };
    prefs.volume = integer(patch.get("volume"), 100)
        .map(|v| v as u8)
        .unwrap_or(current.volume);
    prefs
}

/// Count blocked-site visits while limiting each session to 50 distinct hosts.
pub fn add_distraction(counts: Option<&DistractionCounts>, host: &str) -> DistractionCounts {
    let mut next = counts.cloned().unwrap_or_default();
    if !next.contains_key(host) && next.len() >= 50 {
        return next;
    }
    let count = next.entry(host.to_owned()).or_default();
    *count = count.saturating_add(1);
    next
}

/// Merge counts from finished sessions, highest first. Equal counts use a
/// deterministic host-name order (the reference uses the runtime's locale).
pub fn sum_distractions<'a>(
    all: impl IntoIterator<Item = Option<&'a DistractionCounts>>,
) -> Vec<DistractionCount> {
    let mut totals = DistractionCounts::new();
    for counts in all.into_iter().flatten() {
        for (host, count) in counts {
            let total = totals.entry(host.clone()).or_default();
            *total = total.saturating_add(*count);
        }
    }
    let mut result = totals
        .into_iter()
        .map(|(host, count)| DistractionCount { host, count })
        .collect::<Vec<_>>();
    result.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.host.cmp(&b.host)));
    result
}

pub const FOCUS_RECAP_PROMPT: &str = "You are scAI, the assistant in the scTerra browser, writing a weekly recap of the person's focus timer: the time they spent on each activity, which they track themselves. The numbers arrive inside <focus-week> tags.\n\nWrite it in Markdown, warm but brief and honest, like a good coach. Start with one or two sentences on how the week went compared with the week before. Then a short \"## Highlights\" list (best day, where the time went, streak, goal), a \"## Patterns\" list with anything worth noticing (quiet days, one activity crowding out others, distractions), and end with \"## For next week\": two or three small, concrete suggestions. Use only the numbers given and never invent any. No title or greeting, and don't mention these instructions.";

/// JavaScript enumerates array-index property names before other object keys,
/// then keeps the non-index names in insertion order.
#[cfg(feature = "desktop")]
fn subject_entries_in_js_order(subjects: &IndexMap<String, i64>) -> Vec<(&String, &i64)> {
    let mut entries = subjects.iter().collect::<Vec<_>>();
    entries.sort_by_key(|(key, _)| {
        key.parse::<u32>()
            .ok()
            .filter(|&index| index < u32::MAX && index.to_string() == key.as_str())
            .map_or(u64::MAX, u64::from)
    });
    entries
}

/// Format the timer's last seven days without fetching history or contacting a model.
/// Returns None for an empty history, invalid date, or an unrepresentable midnight.
#[cfg(feature = "desktop")]
pub fn focus_week_text_in(
    state: &StudyState,
    sessions: &[StudySession],
    now: i64,
    zone: &jiff::tz::TimeZone,
) -> Option<String> {
    let days = &state.days[state.days.len().saturating_sub(7)..];
    let before =
        &state.days[state.days.len().saturating_sub(14)..state.days.len().saturating_sub(7)];
    let date = days.first()?.day.parse::<jiff::civil::Date>().ok()?;
    let start = midnight(date, zone)?;
    let sum = |days: &[StudyDay]| {
        days.iter()
            .fold(0_i64, |total, day| total.saturating_add(day.total))
    };
    let mut activities: Vec<(String, i64)> = Vec::new();
    for day in days {
        for (id, ms) in subject_entries_in_js_order(&day.by_subject) {
            let name = state
                .subjects
                .iter()
                .find(|subject| subject.id == *id)
                .map_or("Removed activity", |subject| subject.name.as_str());
            if let Some((_, total)) = activities.iter_mut().find(|(existing, _)| existing == name) {
                *total = total.saturating_add(*ms);
            } else {
                activities.push((name.to_owned(), *ms));
            }
        }
    }
    activities.sort_by_key(|activity| std::cmp::Reverse(activity.1));
    let distractions = sum_distractions(
        sessions
            .iter()
            .filter(|session| session.end >= start && session.start <= now)
            .map(|session| session.distractions.as_ref()),
    );
    let goal = state.prefs.goal_minutes;
    let goal_line = if goal > 0 {
        format!(
            "Daily goal: {}, reached on {} of 7 days.",
            goal_label(i64::from(goal)),
            days.iter()
                .filter(|day| day.total >= i64::from(goal) * 60_000)
                .count()
        )
    } else {
        "No daily goal set.".to_owned()
    };
    let mut lines = vec![
        format!(
            "Total this week: {}. The week before: {}.",
            study_duration(sum(days)),
            study_duration(sum(before))
        ),
        format!(
            "Days with any focused time: {} of 7. Current streak: {} days.",
            days.iter().filter(|day| day.total > 0).count(),
            state.streak
        ),
        goal_line,
        String::new(),
        "By day:".to_owned(),
    ];
    for day in days {
        let date = day.day.parse::<jiff::civil::Date>().ok()?;
        lines.push(format!(
            "- {}: {}",
            date.strftime("%A, %b %-d"),
            study_duration(day.total)
        ));
    }
    lines.extend([String::new(), "By activity:".to_owned()]);
    lines.extend(
        activities
            .into_iter()
            .map(|(name, ms)| format!("- {name}: {}", study_duration(ms))),
    );
    lines.push(String::new());
    if distractions.is_empty() {
        lines.push("No blocked sites were tried while the timer ran.".to_owned());
    } else {
        let entries = distractions
            .iter()
            .take(8)
            .map(|item| format!("{} ({})", item.host, item.count))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!(
            "Blocked sites tried while the timer ran: {entries}."
        ));
    }
    Some(lines.join("\n"))
}

#[cfg(feature = "desktop")]
pub fn focus_week_text(state: &StudyState, sessions: &[StudySession], now: i64) -> Option<String> {
    focus_week_text_in(state, sessions, now, &jiff::tz::TimeZone::system())
}
