//! Profile-backed browser conversations. Callers save the displayed turns, not
//! the transient page context assembled for a provider request.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    assistant::{
        Role,
        shared::{ChatSummary, SavedChat, SavedTurn},
    },
    chat_search::{BrowserChatText, browser_chat_title, search_browser_chats},
};

const MAX_LISTED: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Chats(BTreeMap<String, SavedChat>);

impl Chats {
    pub(crate) fn insert_saved(&mut self, chat: SavedChat) {
        self.0.insert(chat.summary.id.clone(), chat);
    }

    pub fn save(&mut self, id: &str, turns: Vec<SavedTurn>, now: i64) {
        let asked = turns
            .iter()
            .find(|turn| turn.message.role == Role::User)
            .map(|turn| turn.message.content.as_str());
        let title = browser_chat_title(asked);
        let mut summary = self
            .0
            .get(id)
            .map(|chat| chat.summary.clone())
            .unwrap_or_else(|| ChatSummary {
                id: id.into(),
                title: String::new(),
                updated_at: now,
                pinned: false,
                archived: false,
                name: None,
                project: None,
            });
        summary.title = title;
        summary.updated_at = now;
        self.0.insert(id.into(), SavedChat { summary, turns });
    }

    fn newest(&self) -> Vec<&SavedChat> {
        let mut chats = self.0.values().collect::<Vec<_>>();
        chats.sort_by_key(|chat| std::cmp::Reverse(chat.summary.updated_at));
        chats
    }

    pub fn list(&self) -> Vec<&ChatSummary> {
        self.newest()
            .into_iter()
            .take(MAX_LISTED)
            .map(|chat| &chat.summary)
            .collect()
    }

    pub fn get(&self, id: &str) -> Option<&SavedChat> {
        self.0.get(id)
    }

    pub fn delete(&mut self, id: &str) -> bool {
        self.0.remove(id).is_some()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Search only the saved messages. Titles, source URLs and other metadata
    /// must not create a hit; the portable matcher bounds candidate reads.
    pub fn search(&self, query: &str) -> Vec<String> {
        let chats = self.newest();
        let contents = chats
            .iter()
            .map(|chat| {
                chat.turns
                    .iter()
                    .map(|turn| turn.message.content.as_str())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let texts = chats
            .iter()
            .zip(&contents)
            .map(|(chat, contents)| BrowserChatText {
                id: &chat.summary.id,
                turn_contents: contents,
            })
            .collect::<Vec<_>>();
        search_browser_chats(query, &texts)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }
}
