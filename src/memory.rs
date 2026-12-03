use serde::{Deserialize, Serialize};

pub const MAX_MEMORY_NOTES: usize = 100;
pub const MAX_MEMORY_CHARS: usize = 500;

/// A note written by the user, with a creation timestamp in Unix milliseconds.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryNote {
    pub id: String,
    pub text: String,
    pub created_at: i64,
}

fn js_whitespace(character: char) -> bool {
    character == '\u{feff}' || (character.is_whitespace() && character != '\u{0085}')
}

/// Format user-authored notes as text only. This neither saves notes nor calls a model.
pub fn memory_prompt<T: AsRef<str>>(notes: &[T]) -> String {
    if notes.is_empty() {
        return String::new();
    }
    let mut prompt = String::from(
        "\n\nThe person asked you to remember these notes. Use them when they're relevant, and don't mention them otherwise:",
    );
    for note in notes {
        prompt.push_str("\n- ");
        let mut in_whitespace = false;
        for character in note.as_ref().chars() {
            if js_whitespace(character) {
                if !in_whitespace {
                    prompt.push(' ');
                }
                in_whitespace = true;
            } else {
                prompt.push(character);
                in_whitespace = false;
            }
        }
    }
    prompt
}

impl AsRef<str> for MemoryNote {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

/// Borrow the nonempty text following a complete, case-insensitive `/remember` command.
pub fn remember_command(text: &str) -> Option<&str> {
    const COMMAND: &str = "/remember";
    let text = text.trim_matches(js_whitespace);
    if !text.get(..COMMAND.len())?.eq_ignore_ascii_case(COMMAND) {
        return None;
    }
    let rest = text.get(COMMAND.len()..)?;
    if !rest.chars().next().is_some_and(js_whitespace) {
        return None;
    }
    let note = rest.trim_matches(js_whitespace);
    (!note.is_empty()).then_some(note)
}
