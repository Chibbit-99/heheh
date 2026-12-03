use jiff::{Zoned, civil::Time};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub focus: bool,
    pub schedule: Option<WorkspaceSchedule>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            id: "main".into(),
            name: "Personal".into(),
            focus: false,
            schedule: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct WorkspaceSchedule {
    pub days: Vec<u8>,
    pub from: String,
    pub to: String,
}

impl Default for WorkspaceSchedule {
    fn default() -> Self {
        Self {
            days: vec![1, 2, 3, 4, 5],
            from: "09:00".into(),
            to: "17:00".into(),
        }
    }
}

fn parse_time(value: &str) -> Option<Time> {
    let [h1, h2, b':', m1, m2] = *value.as_bytes() else {
        return None;
    };
    if ![h1, h2, m1, m2]
        .into_iter()
        .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let hour = ((h1 - b'0') * 10 + h2 - b'0') as i8;
    let minute = ((m1 - b'0') * 10 + m2 - b'0') as i8;
    Time::new(hour, minute, 0, 0).ok()
}

fn valid_days(days: &[u8]) -> bool {
    days.len() <= 7 && days.iter().all(|&day| day <= 6)
}
fn minute(time: Time) -> u16 {
    time.hour() as u16 * 60 + time.minute() as u16
}

impl WorkspaceSchedule {
    pub fn is_valid(&self) -> bool {
        valid_days(&self.days)
            && self.from != self.to
            && parse_time(&self.from).is_some()
            && parse_time(&self.to).is_some()
    }

    pub fn covers(&self, now: &Zoned) -> bool {
        let (Some(from), Some(to)) = (parse_time(&self.from), parse_time(&self.to)) else {
            return false;
        };
        let (at, from, to) = (minute(now.time()), minute(from), minute(to));
        let day = now.weekday().to_sunday_zero_offset() as u8;
        if from <= to {
            self.days.contains(&day) && from <= at && at < to
        } else if at >= from {
            self.days.contains(&day)
        } else {
            at < to && self.days.contains(&((day + 6) % 7))
        }
    }

    pub fn label(&self) -> String {
        format!("{}, {}–{}", days_label(&self.days), self.from, self.to)
    }
}

fn days_label(days: &[u8]) -> String {
    let names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let sorted = [1u8, 2, 3, 4, 5, 6, 0]
        .into_iter()
        .filter(|day| days.contains(day))
        .collect::<Vec<_>>();
    match sorted.as_slice() {
        [1, 2, 3, 4, 5, 6, 0] => "Every day".into(),
        [1, 2, 3, 4, 5] => "Mon–Fri".into(),
        [6, 0] => "Weekends".into(),
        _ => sorted
            .into_iter()
            .map(|day| names[usize::from(day)])
            .collect::<Vec<_>>()
            .join(", "),
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Routine {
    pub set_id: String,
    pub days: Vec<u8>,
    pub time: String,
    pub workspace: Option<String>,
    pub last_run: Option<String>,
}
pub const MAX_ROUTINES: usize = 20;
pub const ROUTINE_GRACE_MS: i64 = 10_800_000;

impl Routine {
    pub fn is_valid(&self) -> bool {
        let is_date = |date: &str| {
            date.len() == 10
                && date.bytes().enumerate().all(|(i, byte)| {
                    if i == 4 || i == 7 {
                        byte == b'-'
                    } else {
                        byte.is_ascii_digit()
                    }
                })
        };
        !self.set_id.is_empty()
            && self.set_id.encode_utf16().count() <= 64
            && !self.days.is_empty()
            && valid_days(&self.days)
            && parse_time(&self.time).is_some()
            && self
                .workspace
                .as_ref()
                .is_none_or(|id| id.encode_utf16().count() <= 64)
            && self.last_run.as_deref().is_none_or(is_date)
    }

    pub fn is_due(&self, now: &Zoned) -> bool {
        if !self
            .days
            .contains(&(now.weekday().to_sunday_zero_offset() as u8))
            || self.last_run.as_ref() == Some(&now.date().to_string())
        {
            return false;
        }
        let Some(time) = parse_time(&self.time) else {
            return false;
        };
        let Ok(at) = now
            .date()
            .to_datetime(time)
            .to_zoned(now.time_zone().clone())
        else {
            return false;
        };
        let elapsed = now.timestamp().as_millisecond() - at.timestamp().as_millisecond();
        (0..=ROUTINE_GRACE_MS).contains(&elapsed)
    }

    pub fn mark_run(&mut self, now: &Zoned) {
        self.last_run = Some(now.date().to_string());
    }
    pub fn label(&self) -> String {
        format!("{} at {}", days_label(&self.days), self.time)
    }
}
