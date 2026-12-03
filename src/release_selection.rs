//! Release display state and local version selection; no I/O or installation.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdatePhase {
    #[default]
    Idle,
    Checking,
    Current,
    Available,
    Downloading,
    Ready,
    Installing,
    Manual,
    Error,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    pub phase: UpdatePhase,
    pub version: Option<String>,
    pub percent: Option<f64>,
    pub error: Option<String>,
    pub supported: bool,
    pub installs_on_quit: bool,
    pub whats_new: Option<String>,
}

fn is_js_whitespace(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{0085}')
}

fn numeric_prefix(component: &str) -> (bool, &str) {
    let component = component.trim_start_matches(is_js_whitespace);
    let (negative, digits) = if let Some(rest) = component.strip_prefix('-') {
        (true, rest)
    } else {
        (false, component.strip_prefix('+').unwrap_or(component))
    };
    let end = digits
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(digits.len());
    let normalized = digits[..end].trim_start_matches('0');
    (negative && !normalized.is_empty(), normalized)
}

fn compare_component(a: &str, b: &str) -> Ordering {
    let (a_negative, a_digits) = numeric_prefix(a);
    let (b_negative, b_digits) = numeric_prefix(b);
    let magnitude = || {
        a_digits
            .len()
            .cmp(&b_digits.len())
            .then_with(|| a_digits.cmp(b_digits))
    };
    match (a_negative, b_negative) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (true, true) => magnitude().reverse(),
        (false, false) => magnitude(),
    }
}

/// Compare dotted numeric components. Missing or non-numeric components count
/// as zero, and a numeric prefix is used before a suffix, as in the reference.
/// Comparing digits directly avoids overflow or rounding on unusually large input.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let mut a = a.split('.');
    let mut b = b.split('.');
    loop {
        let (lhs, rhs) = (a.next(), b.next());
        if lhs.is_none() && rhs.is_none() {
            return Ordering::Equal;
        }
        let order = compare_component(lhs.unwrap_or(""), rhs.unwrap_or(""));
        if !order.is_eq() {
            return order;
        }
    }
}

fn stable_version(release: &Value) -> Option<&str> {
    if release.get("draft").and_then(Value::as_bool) == Some(true)
        || release.get("prerelease").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let version = release.get("tag_name")?.as_str()?.strip_prefix('v')?;
    let mut parts = version.split('.');
    let three_numeric = (0..3).all(|_| {
        parts
            .next()
            .is_some_and(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    });
    (three_numeric && parts.next().is_none()).then_some(version)
}

/// Select the newest published stable release strictly older than current from
/// already available GitHub-shaped release data. Return a version without "v".
pub fn previous_release<'a>(releases: &'a Value, current: &str) -> Option<&'a str> {
    releases
        .as_array()?
        .iter()
        .filter_map(stable_version)
        .filter(|version| compare_versions(version, current).is_lt())
        .max_by(|a, b| compare_versions(a, b))
}
