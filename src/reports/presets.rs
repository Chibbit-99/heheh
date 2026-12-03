use std::{borrow::Cow, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};

use super::{
    quiz::base36,
    report::{Report, ReportBlock, prefix},
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReportPreset {
    pub id: Cow<'static, str>,
    pub name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub icon: Cow<'static, str>,
    pub theme: Cow<'static, str>,
    pub shape: Cow<'static, str>,
}

const fn preset(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    icon: &'static str,
    theme: &'static str,
    shape: &'static str,
) -> ReportPreset {
    ReportPreset {
        id: Cow::Borrowed(id),
        name: Cow::Borrowed(name),
        description: Cow::Borrowed(description),
        icon: Cow::Borrowed(icon),
        theme: Cow::Borrowed(theme),
        shape: Cow::Borrowed(shape),
    }
}

pub const REPORT_PRESETS: &[ReportPreset] = &[
    preset(
        "compare",
        "Compare these tabs",
        "A side-by-side table of the pages you picked",
        "Columns3",
        "clean",
        "Open with a callout naming the best choice and why, in two sentences. Then one table with a column for each page and a row for each thing worth comparing (price, features, limits and so on, whatever these pages share); write \"not stated\" where a page does not say, and never guess. Then proscons for each page if they differ meaningfully, and finish with a section on who should pick which.",
    ),
    preset(
        "brief",
        "Research brief",
        "What it is, what matters, and what to read next",
        "BookOpen",
        "clean",
        "Open with a callout giving the answer in two sentences. Then stats for up to four key figures if the material has real ones, sections for background, key findings and open questions, and finish with a list of what to look into next.",
    ),
    preset(
        "executive",
        "Executive summary",
        "One page for someone with five minutes",
        "Briefcase",
        "brief",
        "Keep it under 400 words. Start with a callout holding the bottom line, then stats for the headline numbers, then three short sections: situation, what it means, and recommended actions as an ordered list.",
    ),
    preset(
        "comparison",
        "Comparison",
        "Options side by side, with a verdict",
        "Columns3",
        "modern",
        "Put the options in a table, one column each, with rows for the criteria that matter. Add a cards block with one card per option giving who it suits. End with a callout naming the best choice and why.",
    ),
    preset(
        "proscons",
        "Pros and cons",
        "The trade-offs, weighed up",
        "Scale",
        "clean",
        "Start with one paragraph framing the decision, then a proscons block, then a short section on what would change the answer, and a callout with a balanced conclusion.",
    ),
    preset(
        "decision",
        "Decision memo",
        "Options, risks and a recommendation",
        "Signpost",
        "brief",
        "Sections: the decision to make, options as cards, risks as a table with likelihood and impact columns, and the recommendation as a callout followed by next steps.",
    ),
    preset(
        "swot",
        "SWOT analysis",
        "Strengths, weaknesses, opportunities and threats",
        "LayoutGrid",
        "modern",
        "Open with a short paragraph of context. Then a cards block with exactly four cards titled Strengths, Weaknesses, Opportunities and Threats, each holding two or three short points in one sentence each. End with a section on what to do about it.",
    ),
    preset(
        "timeline",
        "Timeline",
        "How it unfolded, in order",
        "History",
        "editorial",
        "A short introduction, then a timeline block with the events in order, then sections on turning points and what came after. Only use dates that the material or well-known history supports.",
    ),
    preset(
        "howto",
        "How-to guide",
        "Clear steps from start to finish",
        "ListChecks",
        "modern",
        "Begin with a callout listing what you need first. Then a steps block with each step as a short title and a sentence or two. Finish with a section of common problems and fixes.",
    ),
    preset(
        "study",
        "Study notes",
        "Key ideas, terms and questions to test yourself",
        "GraduationCap",
        "notebook",
        "Sections: the big idea in a callout, key concepts as cards, a table of terms and definitions, and finish with a quiz block of five to eight practice questions, each with a short answer.",
    ),
    preset(
        "literature",
        "Literature review",
        "What the sources say, and where they disagree",
        "Library",
        "academic",
        "A formal tone. Sections: scope, main themes, points of agreement, points of disagreement, gaps in what is known, and a conclusion. Quote sources sparingly with quote blocks, and name the sources the material gives.",
    ),
    preset(
        "review",
        "Product review",
        "A verdict, a score and who it is for",
        "Star",
        "magazine",
        "Start with stats holding a score out of 10 and one or two key specs, then a callout verdict. Then a proscons block, sections on design, performance and value, and cards for who should and shouldn’t buy it.",
    ),
    preset(
        "trip",
        "Trip plan",
        "Day by day, with what to book and pack",
        "Map",
        "magazine",
        "Start with stats for length, rough budget and best time to go if known. Then a timeline with one item per day, a table of places to stay or book, and a list of what to pack.",
    ),
    preset(
        "meeting",
        "Meeting notes",
        "Decisions, actions and owners",
        "Users",
        "brief",
        "Sections: summary in a callout, decisions made as a list, action items as a table with action, owner and due date columns, and open questions.",
    ),
    preset(
        "factsheet",
        "Fact sheet",
        "The essentials on one page",
        "Info",
        "modern",
        "Stats for the headline facts, a table of key details, cards for three to six things worth knowing, and a short list of sources or where to learn more.",
    ),
    preset(
        "explainer",
        "Explainer",
        "A topic made simple, from the ground up",
        "Lightbulb",
        "editorial",
        "Write for someone new to the topic. Start with a callout giving the one-sentence version, then sections that build up step by step, cards for common misconceptions, and a short glossary table.",
    ),
    preset(
        "news",
        "News roundup",
        "What happened, why it matters, what’s next",
        "Newspaper",
        "magazine",
        "A short lead paragraph, then cards with one card per story or development, a timeline if the order matters, and a section on what to watch next. Stick to what the material says.",
    ),
];

pub fn preset_by_id(id: &str) -> Option<&'static ReportPreset> {
    REPORT_PRESETS.iter().find(|preset| preset.id == id)
}
pub fn preset_prompt(preset: &ReportPreset, topic: &str, about_page: bool) -> String {
    let topic = topic.trim();
    let asked = if topic.is_empty() {
        if about_page {
            "this page"
        } else {
            &preset.name
        }
    } else {
        topic
    };
    let page = if about_page { " about this page" } else { "" };
    format!(
        "Write a \"{0}\" report{page}. Use the {1} theme and set \"kind\" to \"{0}\". Layout: {2}\n\nTopic: {asked}",
        preset.name, preset.theme, preset.shape
    )
}
pub fn shown_preset_message(content: &str) -> Option<String> {
    static ASK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)^Write a "([^\n]+?)" report(?: about this page)?\. Use the [A-Za-z0-9_]+ theme and set "kind" to "([^\n]+?)"\. Layout: .*?\n\nTopic: (.*)$"#).unwrap()
    });
    let asked = ASK.captures(content)?;
    let (name, kind, topic) = (&asked[1], &asked[2], &asked[3]);
    if name != kind {
        return None;
    }
    if topic
        .to_lowercase()
        .starts_with(&format!("{}:", name.to_lowercase()))
    {
        return Some(topic.to_owned());
    }
    Some(format!("{name}: {topic}"))
}

pub const MAX_CUSTOM_PRESETS: usize = 30;
pub const CUSTOM_PRESET_PREFIX: &str = "mine-";

pub fn template_from(report: &Report, name: &str, now: u64) -> ReportPreset {
    let mut parts = Vec::new();
    let mut opening = Vec::new();
    let mut sections: Vec<(&str, Vec<&str>)> = Vec::new();
    for block in &report.blocks {
        let word = match block {
            ReportBlock::Heading { text, level: 2 } => {
                sections.push((text, Vec::new()));
                continue;
            }
            ReportBlock::Paragraph { .. } => "a paragraph",
            ReportBlock::List { .. } => "a list",
            ReportBlock::Quote { .. } => "a quote",
            ReportBlock::Callout { .. } => "a callout",
            ReportBlock::Table { .. } => "a table",
            ReportBlock::Stats { .. } => "stats",
            ReportBlock::Timeline { .. } => "a timeline",
            ReportBlock::Proscons { .. } => "a proscons block",
            ReportBlock::Cards { .. } => "cards",
            ReportBlock::Steps { .. } => "steps",
            ReportBlock::Quiz { .. } => "a quiz block",
            _ => continue,
        };
        let list = sections
            .last_mut()
            .map_or(&mut opening, |section| &mut section.1);
        if list.last() != Some(&word) {
            list.push(word);
        }
    }
    if !opening.is_empty() {
        parts.push(format!("Open with {}.", opening.join(", then ")));
    }
    if !sections.is_empty() {
        let shapes = sections
            .iter()
            .map(|(title, words)| {
                if words.is_empty() {
                    format!("\"{title}\"")
                } else {
                    format!("\"{title}\" with {}", words.join(", then "))
                }
            })
            .collect::<Vec<_>>()
            .join("; ");
        parts.push(format!("Then these sections, in order: {shapes}. Keep the section names, changing them only where the topic needs it."));
    }
    let name = prefix(name.trim(), 60);
    let clean = if name.is_empty() {
        report
            .kind
            .as_deref()
            .filter(|kind| !kind.is_empty())
            .unwrap_or_else(|| prefix(&report.title, 60))
    } else {
        name
    };
    let title = prefix(&report.title, 40);
    let description = if sections.is_empty() {
        format!("Laid out like “{title}”")
    } else {
        format!("{} sections, like “{title}”", sections.len())
    };
    let shape = if parts.is_empty() {
        "Use the same plain layout as before.".to_owned()
    } else {
        parts.join(" ")
    };
    ReportPreset {
        id: format!("{CUSTOM_PRESET_PREFIX}{}", base36(now)).into(),
        name: clean.to_owned().into(),
        description: description.into(),
        icon: "FileText".into(),
        theme: report.theme.clone().into(),
        shape: prefix(&shape, 1500).to_owned().into(),
    }
}
pub fn is_custom_preset(preset: &ReportPreset) -> bool {
    let units = |text: &str| text.encode_utf16().count();
    preset.id.starts_with(CUSTOM_PRESET_PREFIX)
        && units(&preset.id) <= 40
        && !preset.name.is_empty()
        && units(&preset.name) <= 60
        && !preset.name.contains(['"', '\n'])
        && units(&preset.description) <= 120
        && units(&preset.shape) <= 1500
}
pub fn video_report_prompt(preset: &ReportPreset) -> String {
    let mut preset = preset.clone();
    preset.shape.to_mut().push_str(" This is a video: work from its transcript, and after each point give the time it comes from, like [1:23], so it can be jumped to.");
    preset_prompt(&preset, "this video", true)
}
