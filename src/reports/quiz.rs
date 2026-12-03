use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::report::{Card, Report, ReportBlock, escape_html};

pub const MAX_QUIZ_CARDS: usize = 3000;
pub const BOX_DAYS: [i64; 7] = [0, 1, 3, 7, 16, 35, 90];
const DAY: i64 = 86_400_000;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CardProgress {
    #[serde(rename = "box")]
    pub box_number: usize,
    pub due: i64,
}
pub type QuizProgress = HashMap<String, CardProgress>;

pub(super) fn base36(mut number: u64) -> String {
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut formatted = Vec::new();
    loop {
        formatted.push(char::from(digits[(number % 36) as usize]));
        number /= 36;
        if number == 0 {
            return formatted.into_iter().rev().collect();
        }
    }
}

pub fn card_key(question: &str) -> String {
    let text = question
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let (mut a, mut b) = (0x811c9dc5_u32, 0x01000193_u32);
    for code in text.encode_utf16() {
        a = (a ^ u32::from(code)).wrapping_mul(0x01000193);
        b = (b ^ u32::from(code)).wrapping_mul(0x5bd1e995);
    }
    format!("q{}{}", base36(u64::from(a)), base36(u64::from(b)))
}

pub fn schedule(previous: Option<&CardProgress>, knew: bool, now: i64) -> CardProgress {
    if !knew {
        return CardProgress {
            box_number: 1,
            due: now,
        };
    }
    let box_number = previous
        .map_or(1, |card| card.box_number.saturating_add(1))
        .min(BOX_DAYS.len() - 1);
    CardProgress {
        box_number,
        due: now.saturating_add(BOX_DAYS[box_number] * DAY),
    }
}
pub fn is_due(progress: Option<&CardProgress>, now: i64) -> bool {
    progress.is_none_or(|card| card.due <= now)
}
pub fn order_cards<'a>(cards: &'a [Card], progress: &QuizProgress, now: i64) -> Vec<&'a Card> {
    let mut ordered = cards.iter().collect::<Vec<_>>();
    ordered.sort_by_cached_key(|card| match progress.get(&card_key(&card.question)) {
        Some(card) if card.due <= now => (0, card.due),
        None => (1, 0),
        Some(card) => (2, card.due),
    });
    ordered
}
pub fn due_label(due: i64, now: i64) -> String {
    let days = due
        .saturating_sub(now)
        .saturating_add(DAY / 2)
        .div_euclid(DAY);
    match days {
        ..=0 => "today".to_owned(),
        1 => "tomorrow".to_owned(),
        _ => format!("in {days} days"),
    }
}
pub fn quiz_cards(report: &Report) -> impl Iterator<Item = &Card> {
    report.blocks.iter().flat_map(|block| match block {
        ReportBlock::Quiz { items } => items.as_slice(),
        _ => &[],
    })
}
fn csv_field(text: &str) -> String {
    if text.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}
pub fn quiz_csv(report: &Report) -> String {
    let rows = quiz_cards(report)
        .map(|card| format!("{},{}", csv_field(&card.question), csv_field(&card.answer)))
        .collect::<Vec<_>>();
    rows.join("\r\n") + "\r\n"
}
pub fn quiz_worksheet_html(report: &Report, css: &str) -> String {
    let title = escape_html(&report.title);
    let count = quiz_cards(report).count();
    let questions = quiz_cards(report)
        .map(|card| {
            let question = escape_html(&card.question);
            let lines = r#"<div class="line"></div>"#
                .repeat((card.answer.encode_utf16().count().div_ceil(70) + 1).clamp(2, 6));
            format!(r#"<li><div class="q">{question}</div>{lines}</li>"#)
        })
        .collect::<String>();
    let answers = quiz_cards(report)
        .map(|card| {
            format!(
                r#"<li><p class="q">{}</p><p class="a">{}</p></li>"#,
                escape_html(&card.question),
                escape_html(&card.answer)
            )
        })
        .collect::<String>();
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>{title}: practice questions</title>
<style>
{css}
body {{ margin: 0; padding: 40px 24px; background: #fff; color: #1f2328; font-family: var(--sc-font-sans); font-size: 14px; }}
.sheet {{ max-width: 720px; margin: 0 auto; }}
.sheet h1 {{ font-size: 24px; margin: 0 0 4px; letter-spacing: -0.02em; }}
.sheet .meta {{ display: flex; gap: 24px; margin: 18px 0 28px; color: #5f6670; }}
.sheet .meta span {{ flex: 1; border-bottom: 1px solid #c9ced4; padding-bottom: 4px; }}
.sheet ol {{ padding-left: 22px; margin: 0; }}
.sheet li {{ margin-bottom: 22px; break-inside: avoid; }}
.sheet .q {{ font-weight: 600; margin-bottom: 10px; }}
.sheet .line {{ height: 26px; border-bottom: 1px solid #d9dde1; }}
.sheet .answers {{ break-before: page; }}
.sheet .answers h2 {{ font-size: 18px; margin: 0 0 16px; }}
.sheet .answers li {{ margin-bottom: 10px; }}
.sheet .answers .q {{ font-weight: 600; margin: 0; }}
.sheet .answers .a {{ color: #3d434a; }}
</style>
</head>
<body>
<main class="sheet">
<h1>{title}</h1>
<div style="color:#5f6670">Practice questions</div>
<div class="meta"><span>Name</span><span>Date</span><span>Score&nbsp;&nbsp;&nbsp;&nbsp;/ {count}</span></div>
<ol>{questions}</ol>
<section class="answers"><h2>Answers</h2><ol>{answers}</ol></section>
</main>
</body>
</html>
"#
    )
}
