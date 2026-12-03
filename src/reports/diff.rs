use serde::{Deserialize, Serialize};

use super::report::{Report, ReportBlock};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockChange {
    Added,
    Removed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReportDiff {
    pub blocks: Vec<ReportBlock>,
    pub changes: Vec<Option<BlockChange>>,
}

pub fn diff_reports(before: &Report, after: &Report) -> ReportDiff {
    let a = &before.blocks;
    let b = &after.blocks;
    let mut common = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i][j] = if a[i] == b[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let mut result = ReportDiff {
        blocks: Vec::new(),
        changes: Vec::new(),
    };
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            result.blocks.push(b[j].clone());
            result.changes.push(None);
            i += 1;
            j += 1;
        } else if i < a.len() && (j == b.len() || common[i + 1][j] >= common[i][j + 1]) {
            result.blocks.push(a[i].clone());
            result.changes.push(Some(BlockChange::Removed));
            i += 1;
        } else {
            result.blocks.push(b[j].clone());
            result.changes.push(Some(BlockChange::Added));
            j += 1;
        }
    }
    result
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChangeCounts {
    pub added: usize,
    pub removed: usize,
}

pub fn change_counts(changes: &[Option<BlockChange>]) -> ChangeCounts {
    let mut counts = ChangeCounts::default();
    for change in changes.iter().flatten() {
        match change {
            BlockChange::Added => counts.added += 1,
            BlockChange::Removed => counts.removed += 1,
        }
    }
    counts
}
