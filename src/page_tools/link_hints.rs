pub const HINT_LETTERS: &str = "sadfjklewcmpgh";
pub const MAX_HINTS: usize = 600;

/// Isolated-world probe returning only ordered viewport coordinates, not elements, text or URLs.
/// It inspects light DOM and open shadows without changing selection or activating a target.
pub const LINK_HINT_TARGETS_SCRIPT: &str = include_str!("link_hints_dom.js");

pub fn hint_labels(count: usize, letters: &str) -> Vec<String> {
    let letters: Vec<_> = letters.chars().collect();
    let base = letters.len();
    if base == 0 || (base == 1 && count > 1) {
        return Vec::new();
    }
    let mut length = 1;
    let mut capacity = base;
    while capacity < count {
        length += 1;
        capacity = capacity.saturating_mul(base);
    }
    (0..count)
        .map(|mut index| {
            let mut label = vec![' '; length];
            for unit in label.iter_mut().rev() {
                *unit = letters[index % base];
                index /= base;
            }
            label.into_iter().collect()
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HintKey {
    Escape,
    Backspace,
    Letter(char),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HintUpdate {
    Filter { prefix: String, visible: Vec<usize> },
    Choose { index: usize, background: bool },
    Close,
    Ignore,
}

pub struct LinkHints {
    labels: Vec<String>,
    prefix: String,
}

impl LinkHints {
    pub fn new(targets: usize) -> Self {
        Self {
            labels: hint_labels(targets.min(MAX_HINTS), HINT_LETTERS),
            prefix: String::new(),
        }
    }

    pub fn labels(&self) -> &[String] {
        &self.labels
    }

    pub fn key(&mut self, key: HintKey, shift: bool) -> HintUpdate {
        match key {
            HintKey::Escape => return HintUpdate::Close,
            HintKey::Backspace => {
                self.prefix.pop();
            }
            HintKey::Letter(letter) => {
                let letter = letter.to_ascii_lowercase();
                if !HINT_LETTERS.contains(letter) {
                    return HintUpdate::Ignore;
                }
                self.prefix.push(letter);
            }
        }
        let mut visible = Vec::new();
        for (index, label) in self.labels.iter().enumerate() {
            if *label == self.prefix {
                return HintUpdate::Choose {
                    index,
                    background: shift,
                };
            }
            if label.starts_with(&self.prefix) {
                visible.push(index);
            }
        }
        if visible.is_empty() {
            HintUpdate::Close
        } else {
            HintUpdate::Filter {
                prefix: self.prefix.clone(),
                visible,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_grow_and_stay_prefix_free() {
        let labels = hint_labels(5, HINT_LETTERS);
        assert_eq!(labels.len(), 5);
        assert!(labels.iter().all(|l| l.len() == 1));
        let two = hint_labels(HINT_LETTERS.chars().count() + 1, HINT_LETTERS);
        assert!(two.iter().all(|l| l.len() == 2));
        for a in &two {
            for b in &two {
                if a != b {
                    assert!(!b.starts_with(a), "{b} starts with {a}");
                }
            }
        }
    }

    #[test]
    fn single_letter_exact_match_chooses() {
        let mut hints = LinkHints::new(5);
        let first = hints.labels()[0].chars().next().unwrap();
        let update = hints.key(HintKey::Letter(first), false);
        assert!(matches!(
            update,
            HintUpdate::Choose {
                index: 0,
                background: false
            }
        ));

        let mut hints = LinkHints::new(5);
        let first = hints.labels()[0].chars().next().unwrap();
        let update = hints.key(HintKey::Letter(first), true);
        assert!(matches!(
            update,
            HintUpdate::Choose {
                index: 0,
                background: true
            }
        ));
    }

    #[test]
    fn typing_filters_then_disambiguates_to_a_choice() {
        let mut hints = LinkHints::new(20);
        let update = hints.key(HintKey::Letter('s'), false);
        assert!(matches!(update, HintUpdate::Filter { ref prefix, .. } if prefix == "s"));
        let update = hints.key(HintKey::Letter('a'), false);
        assert!(matches!(
            update,
            HintUpdate::Choose {
                index: 1,
                background: false
            }
        ));
    }

    #[test]
    fn escape_closes_and_unknown_keys_are_ignored() {
        let mut hints = LinkHints::new(5);
        assert!(matches!(
            hints.key(HintKey::Escape, false),
            HintUpdate::Close
        ));
        let mut hints = LinkHints::new(5);
        assert!(matches!(
            hints.key(HintKey::Letter('z'), false),
            HintUpdate::Ignore
        ));
    }

    #[test]
    fn viewport_probe_keeps_the_same_600_target_contract_as_rust_labels() {
        assert!(LINK_HINT_TARGETS_SCRIPT.contains(&format!("const MAX_HINTS = {MAX_HINTS};")));
        assert_eq!(LinkHints::new(MAX_HINTS + 1).labels().len(), MAX_HINTS);
    }
}
