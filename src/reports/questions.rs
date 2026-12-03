use std::{collections::HashSet, sync::LazyLock};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::report::prefix;

pub const QUESTION_FENCE: &str = "scterra-question";
const MAX_QUESTIONS: usize = 4;
const MAX_OPTIONS: usize = 6;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct QuestionOption {
    pub label: String,
    pub description: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub question: String,
    pub header: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}

fn pick<'a>(value: &'a Value, keys: &[&str]) -> &'a Value {
    keys.iter()
        .find_map(|key| value.get(key).filter(|entry| !entry.is_null()))
        .unwrap_or(&Value::Null)
}
fn words(value: &Value, limit: usize) -> Option<&str> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| prefix(text, limit))
}
pub fn parse_questions(value: &Value) -> Option<Vec<Question>> {
    let value = if value.is_object()
        && value.get("question").is_none()
        && (value.get("questions").is_some() || value.get("items").is_some())
    {
        pick(value, &["questions", "items"])
    } else {
        value
    };
    let entries = if let Some(list) = value.as_array() {
        list.as_slice()
    } else {
        std::slice::from_ref(value)
    };
    let questions: Vec<_> = entries
        .iter()
        .take(MAX_QUESTIONS)
        .filter_map(|entry| {
            let question = if entry.is_string() {
                words(entry, 600)
            } else {
                words(pick(entry, &["question", "text", "prompt"]), 600)
            }?;
            let mut seen = HashSet::new();
            let raw = entry["options"]
                .as_array()
                .or_else(|| entry["choices"].as_array());
            let options = raw
                .into_iter()
                .flatten()
                .take(MAX_OPTIONS)
                .filter_map(|option| {
                    let label = if option.is_string() {
                        words(option, 120)
                    } else {
                        words(pick(option, &["label", "text", "value"]), 120)
                    }?;
                    if !seen.insert(label) {
                        return None;
                    }
                    Some(QuestionOption {
                        label: label.to_owned(),
                        description: words(pick(option, &["description", "hint"]), 300)
                            .unwrap_or_default()
                            .to_owned(),
                    })
                })
                .collect();
            let header = words(pick(entry, &["header", "title"]), 40)
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    question
                        .split_whitespace()
                        .take(2)
                        .collect::<Vec<_>>()
                        .join(" ")
                });
            Some(Question {
                question: question.to_owned(),
                header: prefix(header.trim_end_matches(['?', ':']), 24).to_owned(),
                options,
                multi_select: ["multiSelect", "multi_select", "multiple"]
                    .iter()
                    .any(|key| entry[key] == true),
            })
        })
        .collect();
    (!questions.is_empty()).then_some(questions)
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct QuestionParts {
    pub text: String,
    pub questions: Option<Vec<Question>>,
    pub writing: bool,
}

pub fn split_question(reply: &str) -> QuestionParts {
    static OPEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:^|\n)[ \t]*(`{3,}|~{3,})[ \t]*scterra-question[ \t]*\r?\n").unwrap()
    });
    let Some(open) = OPEN.captures(reply) else {
        return QuestionParts {
            text: reply.to_owned(),
            questions: None,
            writing: false,
        };
    };
    let matched = open.get(0).unwrap();
    let fence = &open[1];
    let closing = Regex::new(&format!(
        r"\n[ \t]*{}{{{},}}[ \t]*(?:\r?\n|$)",
        &fence[..1],
        fence.len()
    ))
    .unwrap();
    let body = &reply[matched.end()..];
    let before = reply[..matched.start()].trim_end();
    let Some(close) = closing.find(body) else {
        return QuestionParts {
            text: before.to_owned(),
            questions: None,
            writing: true,
        };
    };
    let questions = serde_json::from_str::<Value>(&body[..close.start()])
        .ok()
        .as_ref()
        .and_then(parse_questions);
    if questions.is_none() {
        return QuestionParts {
            text: reply.to_owned(),
            questions: None,
            writing: false,
        };
    }
    let after = body[close.end()..].trim();
    let text = if after.is_empty() {
        before.to_owned()
    } else {
        format!("{before}\n\n{after}")
    };
    QuestionParts {
        text,
        questions,
        writing: false,
    }
}

pub fn question_answer_message(questions: &[Question], answers: Option<&[Vec<String>]>) -> String {
    let Some(answers) = answers else {
        return "I’d rather not choose. Go with what you think is best, and say what you picked."
            .to_owned();
    };
    let answer = |index: usize, fallback: &str| {
        answers
            .get(index)
            .filter(|answer| !answer.is_empty())
            .map_or_else(|| fallback.to_owned(), |answer| answer.join(", "))
    };
    if questions.len() == 1 {
        return answer(0, "I’d rather not choose. Go with what you think is best.");
    }
    questions
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let name = if question.header.is_empty() {
                &question.question
            } else {
                &question.header
            };
            format!("**{name}:** {}", answer(index, "your call"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub const QUESTION_INSTRUCTIONS: &str = r###"When you can't give a good answer without a choice only the person can make (which of a few options they mean, their preference, details you can't find out), ask instead of guessing: write a short sentence, then end your reply with one fenced block tagged scterra-question holding only JSON, which shows them buttons to pick from:
```scterra-question
{"questions":[{"question":"Which trip should I plan?","header":"Trip","options":[{"label":"A weekend","description":"Two nights, nearby"},{"label":"A week","description":"Seven nights, further away"}],"multiSelect":false}]}
```
Up to 4 questions, each with 2 to 6 short options; they can also write their own answer. Ask only when it matters, not for things you can reasonably assume, and never more than once in a row."###;
