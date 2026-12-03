use serde::{Deserialize, Serialize};

pub use crate::highlights::*;

fn normalized(text: &str, max: usize) -> String {
    let mut units = 0;
    text.chars()
        .take_while(|ch| {
            units += ch.len_utf16();
            units <= max
        })
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HighlightStore {
    items: Vec<Highlight>,
    next_id: u64,
}

impl HighlightStore {
    pub fn list(&self) -> &[Highlight] {
        &self.items
    }

    pub fn for_page(&self, url: &str) -> Vec<&Highlight> {
        let page = highlight_page(url);
        self.items.iter().filter(|mark| mark.url == page).collect()
    }

    pub fn add(
        &mut self,
        url: &str,
        title: &str,
        text: &str,
        now: u64,
    ) -> Result<&Highlight, &'static str> {
        let text = normalized(
            &text.split_whitespace().collect::<Vec<_>>().join(" "),
            MAX_HIGHLIGHT_CHARS,
        );
        if text.is_empty() {
            return Err("Select some words to highlight.");
        }
        let page = highlight_page(url);
        if let Some(index) = self
            .items
            .iter()
            .position(|mark| mark.url == page && mark.text == text)
        {
            return Ok(&self.items[index]);
        }
        self.next_id += 1;
        self.items.insert(
            0,
            Highlight {
                id: format!("highlight-{}", self.next_id),
                url: page,
                title: normalized(title, 300),
                text,
                note: String::new(),
                created_at: now as i64,
            },
        );
        self.items.truncate(MAX_HIGHLIGHTS);
        Ok(&self.items[0])
    }

    pub fn set_note(&mut self, id: &str, note: &str) {
        if let Some(mark) = self.items.iter_mut().find(|mark| mark.id == id) {
            mark.note = normalized(note, MAX_NOTE_CHARS);
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|mark| mark.id != id);
    }
}
