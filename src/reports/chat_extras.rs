pub const REMEMBER_INSTRUCTIONS: &str = r####"

If, in this message, the person tells you something lasting about themselves or how they like answers (a preference, their job, a constraint such as "I'm vegetarian" or "use metric units") that isn't in your notes yet, you may offer to remember it: end your reply with a fenced block marked scterra-remember holding one short sentence about them, such as
```scterra-remember
Prefers metric units.
```
Only for something they'd want remembered next time, at most once per reply, and never for anything sensitive (health, money, passwords, other people's details). Most replies have none."####;

pub const CHAT_COMPACT_PROMPT: &str = r####"You sum up a conversation between a person and their AI assistant so it can carry on with less to read. The assistant will see only your summary in place of these messages, so it must stand on its own.

Keep: what the person wants and why, facts and decisions they gave, what the assistant found or answered (with numbers, names and links where they matter), anything left to do, and the person's preferences for how they're answered. Leave out greetings and repetition. Write it as short paragraphs or a list, in the person's language, at most about 400 words."####;

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

pub const REMEMBER_FENCE: &str = "scterra-remember";

pub fn split_remember(reply: &str) -> (&str, Option<String>) {
    static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?s)\n*```scterra-remember[^\S\n]*\n(.*?)\n?```\s*$").unwrap()
    });
    if let Some(block) = BLOCK.captures(reply) {
        let contents: String = block[1]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(300)
            .collect();
        return (
            reply[..block.get(0).unwrap().start()].trim_end(),
            (!contents.is_empty()).then_some(contents),
        );
    }
    let text = reply
        .rfind("```scterra-remember")
        .map_or(reply, |start| reply[..start].trim_end());
    (text, None)
}

pub fn is_compact_command(input: &str) -> bool {
    input.trim().eq_ignore_ascii_case("/compact")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub role: String,
    pub content: String,
    #[serde(rename = "pageTitle", skip_serializing_if = "Option::is_none", default)]
    pub page_title: Option<String>,
    /// Preserve message metadata such as sources when continuing or repairing.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

pub fn with_summary(turns: &[Turn], summary: Option<(&str, usize)>) -> Vec<Turn> {
    let Some((summary, up_to)) = summary.filter(|(_, up_to)| *up_to > 0) else {
        return turns.to_vec();
    };
    let mut result = vec![
        Turn {
            role: "user".into(),
            content: format!("(Earlier in this chat, summed up to make room:)\n{summary}"),
            page_title: None,
            extra: BTreeMap::new(),
        },
        Turn {
            role: "assistant".into(),
            content: "Understood. I’ll carry on from there.".into(),
            page_title: None,
            extra: BTreeMap::new(),
        },
    ];
    result.extend_from_slice(&turns[up_to.min(turns.len())..]);
    result
}

pub fn context_window_for(model: Option<&str>) -> u64 {
    static LARGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"1m\b").unwrap());
    let model = model.unwrap_or_default().to_lowercase();
    if LARGE.is_match(&model) {
        1_000_000
    } else if ["claude", "anthropic", "opus", "sonnet", "haiku", "fable"]
        .iter()
        .any(|part| model.contains(part))
        || model == "scterra-chat"
    {
        200_000
    } else if ["gemini", "gpt-4.1"]
        .iter()
        .any(|part| model.contains(part))
    {
        1_000_000
    } else if ["gpt-5", "o3", "o4"]
        .iter()
        .any(|part| model.contains(part))
    {
        400_000
    } else {
        128_000
    }
}

pub fn short_count(count: f64) -> String {
    if count < 1000.0 {
        format!("{:.0}", count.round())
    } else if count < 10_000.0 {
        format!("{:.1}k", count / 1000.0)
    } else if count < 1_000_000.0 {
        format!("{:.0}k", count / 1000.0)
    } else {
        format!("{:.1}M", count / 1_000_000.0)
    }
}

pub fn note_file_name(title: &str, local_day: &str) -> String {
    let words: String = title
        .replace(
            [
                '\\', '/', ':', '*', '?', '"', '<', '>', '|', '#', '^', '[', ']', '\n', '\r', '\t',
            ],
            " ",
        )
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(60)
        .collect();
    let words = words.trim();
    format!(
        "{local_day} {}.md",
        if words.is_empty() { "Note" } else { words }
    )
}

pub fn note_markdown(
    answer: &str,
    question: Option<&str>,
    page: Option<(&str, &str)>,
    iso_date: &str,
) -> String {
    let mut lines = vec!["---".into(), format!("created: {iso_date}")];
    if let Some((_, url)) = page {
        lines.push(format!(
            "source: \"{}\"",
            url.replace('"', "%22")
                .replace('\r', "%0D")
                .replace('\n', "%0A")
        ));
    }
    lines.extend(["tags: [scterra]".into(), "---".into(), String::new()]);
    if let Some(question) = question.filter(|question| !question.is_empty()) {
        let flat: String = question
            .lines()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(500)
            .collect();
        lines.extend([format!("> {flat}"), String::new()]);
    }
    if let Some((title, url)) = page {
        lines.extend([
            format!("From [{}]({url})", title.replace(['[', ']'], "")),
            String::new(),
        ]);
    }
    lines.extend([answer.trim().into(), String::new()]);
    lines.join("\n")
}
