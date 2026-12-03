pub const HINT_LETTERS: &str = "sadfjklewcmpgh";
pub const MAX_HINTS: usize = 600;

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
