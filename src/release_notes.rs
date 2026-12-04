//! Historical release notes from the original Electron snapshot.
//!
//! This data describes the original app, not the unfinished Rust rewrite.
//! It must not be presented as a list of features supported by this build.

use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct ReleaseNotes {
    pub version: String,
    pub date: String,
    pub items: Vec<String>,
}

/// The reference release notes, in the original newest-first order.
/// The immutable snapshot is bundled so lookups do not require a network.
pub fn historical_release_notes() -> &'static [ReleaseNotes] {
    static NOTES: OnceLock<Vec<ReleaseNotes>> = OnceLock::new();
    NOTES.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/release_notes.json"))
            .expect("bundled release notes are valid JSON")
    })
}
