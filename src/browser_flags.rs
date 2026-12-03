//! Pure startup flag decisions. The browser owns file I/O and live configuration.
use std::{error::Error, fmt};

use crate::privacy::containers::BROWSER_FLAGS;

fn known_id(id: &str) -> Option<&'static str> {
    BROWSER_FLAGS
        .iter()
        .find_map(|flag| (flag.id == id).then_some(flag.id))
}

/// Invalid or non-array JSON behaves like an absent flag file. Preserve the
/// order and multiplicity of known entries in a valid array.
pub fn read_flags(persisted_json: &str) -> Vec<&'static str> {
    let Ok(serde_json::Value::Array(flags)) = serde_json::from_str(persisted_json) else {
        return Vec::new();
    };
    flags
        .into_iter()
        .filter_map(|flag| flag.as_str().and_then(known_id))
        .collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnknownFlag;

impl fmt::Display for UnknownFlag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Unknown flag")
    }
}

impl Error for UnknownFlag {}

/// Return the replacement JSON without writing it. Enabling appends a single
/// occurrence after removing any previous occurrences of the same flag.
pub fn set_flag(persisted_json: &str, id: &str, enabled: bool) -> Result<String, UnknownFlag> {
    let id = known_id(id).ok_or(UnknownFlag)?;
    let mut flags = read_flags(persisted_json);
    flags.retain(|flag| *flag != id);
    if enabled {
        flags.push(id);
    }
    Ok(serde_json::to_string(&flags).expect("static flag IDs serialize as JSON strings"))
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StartupFlags {
    pub disable_hardware_acceleration: bool,
    pub disable_smooth_scrolling: bool,
}

/// Only the two original early-startup flags become native startup decisions.
pub fn startup_flags(persisted_json: &str) -> StartupFlags {
    let flags = read_flags(persisted_json);
    StartupFlags {
        disable_hardware_acceleration: flags.contains(&"no-gpu"),
        disable_smooth_scrolling: flags.contains(&"no-smooth-scrolling"),
    }
}
