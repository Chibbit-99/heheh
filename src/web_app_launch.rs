//! On-disk shortcut metadata generation only. Nothing is written or launched.
use std::{error::Error, fmt};
use url::Url;

pub const WEB_APP_FLAG: &str = "--sc-app=";

/// Honor the first shortcut flag and preserve the supplied URL spelling. Only
/// ordinary web URLs without user information or control characters qualify.
pub fn web_app_url_from_argv<'a>(args: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let raw = args
        .into_iter()
        .find_map(|arg| arg.strip_prefix(WEB_APP_FLAG))?;
    if raw.trim() != raw || raw.chars().any(char::is_control) {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(raw)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesktopEntryError {
    InvalidExecutable,
    ControlCharacter,
}

impl fmt::Display for DesktopEntryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidExecutable => "a desktop entry needs a valid executable",
            Self::ControlCharacter => "a desktop entry cannot contain a raw control character",
        })
    }
}

impl Error for DesktopEntryError {}

/// Encode literal process arguments using the Desktop Entry quoting rules,
/// not shell quoting. The executable must come from a trusted caller.
pub fn desktop_exec(args: &[&str]) -> Result<String, DesktopEntryError> {
    if args
        .first()
        .is_none_or(|exec| exec.is_empty() || exec.contains('='))
    {
        return Err(DesktopEntryError::InvalidExecutable);
    }
    let mut output = String::new();
    for arg in args {
        if !output.is_empty() {
            output.push(' ');
        }
        output.push('"');
        for ch in arg.chars() {
            match ch {
                '\\' => output.push_str(r"\\\\"),
                '"' | '$' | '\u{60}' => {
                    output.push_str(r"\\");
                    output.push(ch);
                }
                '%' => output.push_str("%%"),
                c if c.is_control() => return Err(DesktopEntryError::ControlCharacter),
                c => output.push(c),
            }
        }
        output.push('"');
    }
    Ok(output)
}

fn line_value(value: &str) -> Result<String, DesktopEntryError> {
    let leading_spaces = value.bytes().take_while(|byte| *byte == b' ').count();
    let trailing_spaces = value.trim_end_matches(' ').len();
    let mut escaped = String::new();
    for (index, ch) in value.char_indices() {
        match ch {
            '\\' => escaped.push_str(r"\\"),
            ' ' if index < leading_spaces || index >= trailing_spaces => escaped.push_str(r"\s"),
            c if c.is_control() => return Err(DesktopEntryError::ControlCharacter),
            c => escaped.push(c),
        }
    }
    Ok(escaped)
}

pub fn desktop_entry(name: &str, args: &[&str], icon: &str) -> Result<String, DesktopEntryError> {
    let mut single_line = String::new();
    let mut in_line_break = false;
    for ch in name.chars() {
        if matches!(ch, '\r' | '\n') {
            if !in_line_break {
                single_line.push(' ');
            }
            in_line_break = true;
        } else {
            single_line.push(ch);
            in_line_break = false;
        }
    }
    let name = line_value(&single_line)?;
    let exec = desktop_exec(args)?;
    let icon = line_value(icon)?;
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nIcon={icon}\nTerminal=false\nCategories=Network;\nStartupWMClass=scTerra\n"
    ))
}
