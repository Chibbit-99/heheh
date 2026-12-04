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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_deduplicates_by_fragmentless_page_and_caps_utf16_lengths() {
        let mut store = HighlightStore::default();
        assert_eq!(
            store.add("https://example.com/", "Title", "   \n\t ", 1),
            Err("Select some words to highlight.")
        );

        let id = store
            .add(
                "https://example.com/post#intro",
                &"😀".repeat(200),
                "  first\n  quote  ",
                10,
            )
            .unwrap()
            .id
            .clone();
        assert_eq!(store.list()[0].title.encode_utf16().count(), 300);
        assert_eq!(store.list()[0].text, "first quote");

        // Duplicate selection on another anchor of the same page returns the existing highlight.
        let duplicate = store
            .add(
                "https://example.com/post#outro",
                "Ignored",
                "first quote",
                20,
            )
            .unwrap()
            .id
            .clone();
        assert_eq!(duplicate, id);
        assert_eq!(store.for_page("https://example.com/post#any").len(), 1);

        store.set_note(&id, &"👍".repeat(1_200));
        assert_eq!(store.list()[0].note.encode_utf16().count(), MAX_NOTE_CHARS);

        store.remove(&id);
        assert!(store.list().is_empty());
    }
}
