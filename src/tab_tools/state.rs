use serde::{Deserialize, Serialize};

use super::{archive::ArchivedTabs, snooze::SnoozedTabs};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct TabUtilities {
    pub archive: ArchivedTabs,
    pub snoozed: SnoozedTabs,
}
