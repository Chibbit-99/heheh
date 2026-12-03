use serde::{Deserialize, Serialize};

use super::report::{Report, ReportBlock, Stat};

const LINES_PER_SLIDE: usize = 11;
const CHARS_PER_LINE: usize = 88;

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct SlideLine {
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lead: String,
    #[serde(default)]
    pub bullet: bool,
    #[serde(default)]
    pub numbered: bool,
    #[serde(default)]
    pub level: u8,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub accent: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Slide {
    Title {
        title: String,
        subtitle: String,
        label: String,
    },
    Text {
        title: String,
        lines: Vec<SlideLine>,
    },
    Table {
        title: String,
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Stats {
        title: String,
        items: Vec<Stat>,
    },
}

pub fn slide_weight(line: &SlideLine) -> usize {
    (line.lead.encode_utf16().count() + line.text.encode_utf16().count() + 2)
        .div_ceil(CHARS_PER_LINE)
}
fn lines_of(block: &ReportBlock) -> Vec<SlideLine> {
    let style = |text: String| SlideLine {
        text,
        ..SlideLine::default()
    };
    let item = |lead: &str, text: &str, numbered: bool| SlideLine {
        lead: lead.to_owned(),
        text: text.to_owned(),
        numbered,
        bullet: !numbered,
        ..SlideLine::default()
    };
    match block {
        ReportBlock::Heading { text, .. } => vec![SlideLine {
            bold: true,
            ..style(text.clone())
        }],
        ReportBlock::Paragraph { text } => vec![style(text.clone())],
        ReportBlock::Quote { text } => vec![SlideLine {
            italic: true,
            ..style(format!("“{text}”"))
        }],
        ReportBlock::Callout { text } => vec![SlideLine {
            bold: true,
            accent: true,
            ..style(text.clone())
        }],
        ReportBlock::List { items, ordered } => {
            items.iter().map(|text| item("", text, *ordered)).collect()
        }
        ReportBlock::Timeline { items } => items
            .iter()
            .map(|value| item(&value.when, &value.text, false))
            .collect(),
        ReportBlock::Cards { items } | ReportBlock::Steps { items } => {
            let numbered = matches!(block, ReportBlock::Steps { .. });
            items
                .iter()
                .map(|value| item(&value.title, &value.text, numbered))
                .collect()
        }
        ReportBlock::Proscons { pros, cons } => [("Pros", pros), ("Cons", cons)]
            .into_iter()
            .filter(|(_, items)| !items.is_empty())
            .flat_map(|(name, items)| {
                std::iter::once(SlideLine {
                    bold: true,
                    ..style(name.to_owned())
                })
                .chain(items.iter().map(|text| SlideLine {
                    level: 1,
                    ..item("", text, false)
                }))
            })
            .collect(),
        ReportBlock::Quiz { items } => items
            .iter()
            .flat_map(|card| {
                [
                    item("", &card.question, true),
                    SlideLine {
                        level: 1,
                        italic: true,
                        ..item("", &card.answer, false)
                    },
                ]
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn section_title(title: &str, part: usize) -> String {
    if part > 0 {
        format!("{title} (continued)")
    } else {
        title.to_owned()
    }
}
fn flush(
    slides: &mut Vec<Slide>,
    title: &str,
    part: &mut usize,
    lines: &mut Vec<SlideLine>,
    used: &mut usize,
) {
    if !lines.is_empty() {
        slides.push(Slide::Text {
            title: section_title(title, *part),
            lines: std::mem::take(lines),
        });
        *used = 0;
        *part += 1;
    }
}
pub fn report_slides(report: &Report) -> Vec<Slide> {
    let mut slides = vec![Slide::Title {
        title: report.title.clone(),
        subtitle: report.summary.clone(),
        label: report.kind.clone().unwrap_or_default(),
    }];
    let mut title = "Overview";
    let mut lines = Vec::new();
    let (mut used, mut part) = (0, 0);
    for block in &report.blocks {
        match block {
            ReportBlock::Heading { text, level: 2 } => {
                flush(&mut slides, title, &mut part, &mut lines, &mut used);
                title = text;
                part = 0;
            }
            ReportBlock::Table { headers, rows } => {
                flush(&mut slides, title, &mut part, &mut lines, &mut used);
                for offset in (0..rows.len().max(1)).step_by(8) {
                    slides.push(Slide::Table {
                        title: section_title(title, part),
                        headers: headers.clone(),
                        rows: rows[offset..(offset + 8).min(rows.len())].to_vec(),
                    });
                    part += 1;
                }
            }
            ReportBlock::Stats { items } => {
                flush(&mut slides, title, &mut part, &mut lines, &mut used);
                slides.push(Slide::Stats {
                    title: section_title(title, part),
                    items: items.iter().take(4).cloned().collect(),
                });
                part += 1;
            }
            _ => {
                for line in lines_of(block) {
                    let weight = slide_weight(&line);
                    if used + weight > LINES_PER_SLIDE {
                        flush(&mut slides, title, &mut part, &mut lines, &mut used);
                    }
                    lines.push(line);
                    used += weight;
                }
            }
        }
    }
    flush(&mut slides, title, &mut part, &mut lines, &mut used);
    if let Some(sources) = report.sources.as_ref().filter(|items| !items.is_empty()) {
        let lines = sources
            .iter()
            .map(|source| {
                let text = if source.title.is_empty() {
                    source.url.clone()
                } else {
                    format!("{}, {}", source.title, source.url)
                };
                SlideLine {
                    lead: format!("{}.", source.n),
                    text,
                    ..SlideLine::default()
                }
            })
            .collect();
        slides.push(Slide::Text {
            title: "Sources".to_owned(),
            lines,
        });
    }
    slides
}
pub fn slide_text(slide: &Slide) -> String {
    match slide {
        Slide::Title {
            title,
            subtitle,
            label,
        } => [label, title, subtitle]
            .into_iter()
            .filter(|str| !str.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"),
        Slide::Text { title, lines } => std::iter::once(title.clone())
            .chain(lines.iter().map(|line| {
                let bullet = if line.bullet || line.numbered {
                    "- "
                } else {
                    ""
                };
                let lead = if line.lead.is_empty() {
                    String::new()
                } else {
                    format!("{}: ", line.lead)
                };
                format!("{bullet}{lead}{}", line.text)
            }))
            .collect::<Vec<_>>()
            .join("\n"),
        Slide::Table {
            title,
            headers,
            rows,
        } => [title.clone(), headers.join(" | ")]
            .into_iter()
            .chain(rows.iter().map(|row| row.join(" | ")))
            .collect::<Vec<_>>()
            .join("\n"),
        Slide::Stats { title, items } => std::iter::once(title.clone())
            .chain(
                items
                    .iter()
                    .map(|item| format!("{}: {}", item.value, item.label)),
            )
            .collect::<Vec<_>>()
            .join("\n"),
    }
}
