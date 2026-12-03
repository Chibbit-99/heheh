use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
};

use jiff::{Zoned, civil::Date};
use regex::Regex;

use super::{
    chat_extras::{Turn, note_file_name},
    questions::split_question,
    report::{prefix, report_markdown, shown_message, split_reply},
};

const ASSISTANT_NAME: &str = "scAI";

fn reply_markdown(content: &str) -> String {
    let parsed = split_question(content);
    let mut rest = parsed.text;
    let mut parts = Vec::new();
    for _ in 0..20 {
        if rest.is_empty() {
            break;
        }
        let split = split_reply(&rest, true);
        let Some(report) = split.report else {
            parts.push(rest.trim().to_owned());
            break;
        };
        if !split.before.trim().is_empty() {
            parts.push(split.before.trim().to_owned());
        }
        parts.push(report_markdown(&report).trim().to_owned());
        rest = split.after;
    }
    if let Some(questions) = parsed.questions {
        let questions = questions
            .into_iter()
            .map(|question| {
                let mut rows = vec![format!("**{}**", question.question)];
                rows.extend(question.options.iter().map(|option| {
                    if option.description.is_empty() {
                        format!("- {}", option.label)
                    } else {
                        format!("- {}: {}", option.label, option.description)
                    }
                }));
                rows.join("\n")
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        parts.push(questions);
    }
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}

pub fn chat_title(turns: &[Turn]) -> String {
    let line = turns
        .iter()
        .find(|turn| turn.role == "user")
        .map_or_else(String::new, |turn| {
            shown_message(&turn.content)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        });
    if line.is_empty() {
        return "Chat".to_owned();
    }
    if line.encode_utf16().count() > 60 {
        return format!("{}…", prefix(&line, 59).trim_end());
    }
    line
}

pub fn chat_markdown(turns: &[Turn], date_display: &str) -> String {
    let mut lines = vec![
        format!("# {}", chat_title(turns)),
        String::new(),
        format!("_Saved from scTerra on {date_display}_"),
    ];
    for turn in turns {
        if turn.content.trim().is_empty() {
            continue;
        }
        lines.push(String::new());
        if turn.role == "user" {
            lines.extend([
                "## You".to_owned(),
                String::new(),
                shown_message(&turn.content).trim().to_owned(),
            ]);
        } else {
            lines.push(format!("## {ASSISTANT_NAME}"));
            if let Some(title) = turn.page_title.as_deref().filter(|title| !title.is_empty()) {
                lines.extend([String::new(), format!("_About: {title}_")]);
            }
            lines.extend([String::new(), reply_markdown(&turn.content)]);
        }
    }
    lines.join("\n") + "\n"
}

pub fn chat_file_name(turns: &[Turn]) -> String {
    static FORBIDDEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"[\\/:*?"<>|\r\n]+"#).unwrap());
    let title = chat_title(turns);
    let name = FORBIDDEN
        .replace_all(title.trim_end_matches('…'), " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let name = prefix(&name, 60);
    format!(
        "{}.md",
        if name.is_empty() || name == "." || name == ".." {
            "Chat"
        } else {
            name
        }
    )
}

pub fn write_chat_markdown(path: &Path, turns: &[Turn], saved_at: &Zoned) -> io::Result<bool> {
    if turns.iter().all(|turn| turn.content.trim().is_empty()) {
        return Ok(false);
    }
    let date_display = saved_at
        .strftime("%B %e, %Y at %l:%M %p")
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    fs::write(path, chat_markdown(turns, &date_display))?;
    Ok(true)
}

pub fn save_note_to_folder(
    folder: &Path,
    markdown: &str,
    title: &str,
    date: Date,
) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let name = note_file_name(title, &date.to_string());
    let stem = name.strip_suffix(".md").unwrap_or(&name);
    for n in 1.. {
        let next = if n == 1 {
            name.clone()
        } else {
            format!("{stem} ({n}).md")
        };
        let path = folder.join(next);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(markdown.as_bytes()) {
                    drop(file);
                    let _ = fs::remove_file(&path);
                    return Err(error);
                }
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    unreachable!()
}
