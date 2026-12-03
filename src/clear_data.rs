use serde::{Deserialize, Serialize};

/// A time range offered when clearing browsing data.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClearRange {
    Hour,
    Day,
    Week,
    Month,
    All,
}

pub const CLEAR_RANGES: [ClearRange; 5] = [
    ClearRange::Hour,
    ClearRange::Day,
    ClearRange::Week,
    ClearRange::Month,
    ClearRange::All,
];

impl ClearRange {
    pub fn parse(id: &str) -> Option<Self> {
        CLEAR_RANGES.into_iter().find(|range| range.id() == id)
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::All => "all",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hour => "The last hour",
            Self::Day => "The last 24 hours",
            Self::Week => "The last 7 days",
            Self::Month => "The last 4 weeks",
            Self::All => "All time",
        }
    }

    /// Finite ranges are elapsed durations, not local calendar ranges.
    pub const fn duration_ms(self) -> Option<i64> {
        match self {
            Self::Hour => Some(3_600_000),
            Self::Day => Some(86_400_000),
            Self::Week => Some(7 * 86_400_000),
            Self::Month => Some(28 * 86_400_000),
            Self::All => None,
        }
    }
}

/// The earliest Unix millisecond in the selected range, or 0 for all time.
pub const fn clear_since(range: ClearRange, now: i64) -> i64 {
    match range.duration_ms() {
        Some(duration) => now.saturating_sub(duration),
        None => 0,
    }
}

/// Metadata for the four targets offered by the browser. No data is accessed here.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClearKind {
    History,
    Downloads,
    Cookies,
    Cache,
}

pub const CLEAR_KINDS: [ClearKind; 4] = [
    ClearKind::History,
    ClearKind::Downloads,
    ClearKind::Cookies,
    ClearKind::Cache,
];

impl ClearKind {
    pub fn parse(id: &str) -> Option<Self> {
        CLEAR_KINDS.into_iter().find(|kind| kind.id() == id)
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::Downloads => "downloads",
            Self::Cookies => "cookies",
            Self::Cache => "cache",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::History => "Browsing history",
            Self::Downloads => "Download list",
            Self::Cookies => "Cookies and site data",
            Self::Cache => "Cached pictures and files",
        }
    }

    pub const fn hint(self) -> &'static str {
        match self {
            Self::History => "Pages visited in that time, from history and the address bar.",
            Self::Downloads => "The list of finished downloads. The files stay where they are.",
            Self::Cookies => {
                "Signs you out of most sites. Chromium keeps no dates for these, so it’s all of them, whatever the time. Extensions keep theirs."
            }
            Self::Cache => {
                "Pages load a little slower the next time. All of it, whatever the time."
            }
        }
    }
}
