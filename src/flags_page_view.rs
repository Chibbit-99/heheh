//! Passive browser flags settings presentation, with no mutation or restart.

use crate::privacy::containers::BROWSER_FLAGS;

const FLAGS_NOTICE: &str =
    "Experimental switches. They may cause problems, and take effect after a restart.";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlagRow {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub checked: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FlagGroup {
    pub heading: Option<&'static str>,
    pub rows: Vec<FlagRow>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FlagsPageView {
    pub notice: &'static str,
    pub groups: [FlagGroup; 2],
    pub restart_label: Option<&'static str>,
}

/// Read the caller's enabled IDs and sticky page-change state. Loading saved
/// enabled flags is not a change; changing a flag and then restoring its value
/// can still leave the restart indication visible, just like the original.
pub fn flags_page_view(enabled_ids: &[&str], changed: bool) -> FlagsPageView {
    let mut groups = [
        FlagGroup {
            heading: None,
            rows: Vec::new(),
        },
        FlagGroup {
            heading: Some("Just for fun"),
            rows: Vec::new(),
        },
    ];

    for flag in BROWSER_FLAGS {
        let group = if flag.fun { 1 } else { 0 };
        groups[group].rows.push(FlagRow {
            id: flag.id,
            name: flag.name,
            description: flag.description,
            checked: enabled_ids.contains(&flag.id),
        });
    }

    FlagsPageView {
        notice: FLAGS_NOTICE,
        groups,
        restart_label: changed.then_some("Restart now"),
    }
}
