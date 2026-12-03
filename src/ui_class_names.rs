//! Typed class-name composition for UI presentation, matching the original UI's
//! string and conditional usage of `cx`. This does not merge CSS utilities or
//! escape HTML attributes.

/// A borrowed class fragment or group of fragments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassName<'a> {
    /// Include a nonempty string as written.
    Text(&'a str),
    /// Include the string only when the condition is true.
    When(bool, &'a str),
    /// Include nested fragments in order.
    Group(&'a [ClassName<'a>]),
}

/// Join included fragments with one space. Order, duplicate tokens, and
/// whitespace inside a nonempty fragment are preserved.
#[must_use]
pub fn cx(parts: &[ClassName<'_>]) -> String {
    let mut output = String::new();
    append(&mut output, parts);
    output
}

fn append(output: &mut String, parts: &[ClassName<'_>]) {
    for part in parts {
        let text = match part {
            ClassName::Text(text) | ClassName::When(true, text) => *text,
            ClassName::When(false, _) => continue,
            ClassName::Group(nested) => {
                append(output, nested);
                continue;
            }
        };
        if text.is_empty() {
            continue;
        }
        if !output.is_empty() {
            output.push(' ');
        }
        output.push_str(text);
    }
}
