use serde::{Deserialize, Serialize};
use url::Url;

pub const MAX_SNOOZED: usize = 100;

/// The information needed to reopen a snoozed tab, with Unix times in milliseconds.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnoozedTab {
    pub id: String,
    pub url: String,
    pub title: String,
    pub container: Option<String>,
    pub snoozed_at: i64,
    pub wake_at: i64,
    /// Wake immediately when this host is opened, if set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wake_host: Option<String>,
    /// Rejoin this tab group when the tab wakes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SnoozeChoice {
    Hour,
    Evening,
    Tomorrow,
    Week,
    Site,
}

pub const SNOOZE_CHOICES: [SnoozeChoice; 5] = [
    SnoozeChoice::Hour,
    SnoozeChoice::Evening,
    SnoozeChoice::Tomorrow,
    SnoozeChoice::Week,
    SnoozeChoice::Site,
];

impl SnoozeChoice {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "hour" => Some(Self::Hour),
            "evening" => Some(Self::Evening),
            "tomorrow" => Some(Self::Tomorrow),
            "week" => Some(Self::Week),
            "site" => Some(Self::Site),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hour => "In an hour",
            Self::Evening => "This evening, 6:00",
            Self::Tomorrow => "Tomorrow morning, 9:00",
            Self::Week => "Next Monday, 9:00",
            Self::Site => "Until I open this site again",
        }
    }
}

/// A site's host without its initial `www.`, or an empty string without a host.
pub fn snooze_host(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|url| {
            let host = url.host_str()?;
            Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
        })
        .unwrap_or_default()
}

/// Calculate the wake-up time in the system's local time zone.
///
/// No evening option is offered from 5 p.m. onwards, matching the original.
#[cfg(feature = "desktop")]
pub fn snooze_until(choice: SnoozeChoice, now: i64) -> Option<i64> {
    snooze_until_in(choice, now, &jiff::tz::TimeZone::system())
}

/// The explicit-zone version, for deterministic calendar tests.
#[cfg(feature = "desktop")]
pub fn snooze_until_in(choice: SnoozeChoice, now: i64, zone: &jiff::tz::TimeZone) -> Option<i64> {
    use jiff::{Span, Timestamp, civil::Weekday};

    match choice {
        SnoozeChoice::Hour => return now.checked_add(3_600_000),
        // A site wake-up also has a deadline: exactly 30 elapsed days.
        SnoozeChoice::Site => return now.checked_add(30 * 86_400_000),
        _ => {}
    }

    let local = Timestamp::from_millisecond(now)
        .ok()?
        .to_zoned(zone.clone());
    let (days, hour) = match choice {
        SnoozeChoice::Evening if local.hour() < 17 => (0_i64, 18),
        SnoozeChoice::Evening => return None,
        SnoozeChoice::Tomorrow => (1, 9),
        SnoozeChoice::Week => {
            let days = match local.weekday() {
                Weekday::Monday => 7,
                Weekday::Tuesday => 6,
                Weekday::Wednesday => 5,
                Weekday::Thursday => 4,
                Weekday::Friday => 3,
                Weekday::Saturday => 2,
                Weekday::Sunday => 1,
            };
            (days, 9)
        }
        SnoozeChoice::Hour | SnoozeChoice::Site => return None,
    };

    // JavaScript first sets the local calendar date, then the clock time.
    // Resolve both steps in the zone's compatible mode, including DST gaps.
    let next_date = zone
        .to_zoned(local.datetime().checked_add(Span::new().days(days)).ok()?)
        .ok()?
        .date();
    let wake = zone.to_zoned(next_date.at(hour, 0, 0, 0)).ok()?;
    Some(wake.timestamp().as_millisecond())
}
