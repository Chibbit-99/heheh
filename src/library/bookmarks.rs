use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use url::{Position, Url};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryBookmark {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub created_at: u64,
    pub group_id: Option<u64>,
    pub position: usize,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookmarkGroup {
    pub id: u64,
    pub name: String,
    pub position: usize,
    pub parent_id: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarItem {
    Bookmark(u64),
    Group(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderEntry<'a> {
    Bookmark(&'a LibraryBookmark),
    Group(&'a BookmarkGroup),
}

pub fn folder_items<'a>(
    bookmarks: &'a [LibraryBookmark],
    groups: &'a [BookmarkGroup],
    parent: Option<u64>,
) -> Vec<FolderEntry<'a>> {
    let mut entries: Vec<_> = groups
        .iter()
        .filter(|g| g.parent_id == parent)
        .map(FolderEntry::Group)
        .chain(
            bookmarks
                .iter()
                .filter(|b| b.group_id == parent)
                .map(FolderEntry::Bookmark),
        )
        .collect();
    entries.sort_by_key(|entry| match entry {
        FolderEntry::Bookmark(b) => b.position,
        FolderEntry::Group(g) => g.position,
    });
    entries
}

pub fn bar_items<'a>(
    bookmarks: &'a [LibraryBookmark],
    groups: &'a [BookmarkGroup],
) -> Vec<FolderEntry<'a>> {
    folder_items(bookmarks, groups, None)
}

/// Largest prefix that fits the measured native controls. Reserve an overflow
/// control only when needed; never silently drop bookmarks at a fixed count.
pub fn visible_bar_items(widths: &[usize], available: usize, gap: usize, overflow: usize) -> usize {
    let total = widths
        .iter()
        .fold(0usize, |total, width| total.saturating_add(*width))
        .saturating_add(gap.saturating_mul(widths.len().saturating_sub(1)));
    if total <= available {
        return widths.len();
    }
    let mut used = overflow;
    let mut visible = 0;
    for &width in widths {
        let next = used.saturating_add(gap).saturating_add(width);
        if next > available {
            break;
        }
        used = next;
        visible += 1;
    }
    visible
}

pub fn folder_tree(groups: &[BookmarkGroup]) -> Vec<(&BookmarkGroup, usize, String)> {
    let mut by_parent = HashMap::<Option<u64>, Vec<&BookmarkGroup>>::new();
    for group in groups {
        by_parent.entry(group.parent_id).or_default().push(group);
    }
    let by_id: HashMap<_, _> = groups.iter().map(|group| (group.id, group)).collect();
    let mut stack = vec![(None, 0, String::new())];
    let mut seen = HashSet::new();
    let mut tree = Vec::new();
    while let Some((parent, depth, path)) = stack.pop() {
        if let Some(id) = parent {
            if !seen.insert(id) {
                continue;
            }
            if let Some(&group) = by_id.get(&id) {
                tree.push((group, depth - 1, path.clone()));
            }
        }
        for group in by_parent.get(&parent).into_iter().flatten().rev() {
            let next_path = if path.is_empty() {
                group.name.clone()
            } else {
                format!("{path} / {}", group.name)
            };
            stack.push((Some(group.id), depth + 1, next_path));
        }
    }
    tree
}

pub fn bookmark_key(address: &str) -> String {
    let Ok(url) = Url::parse(address) else {
        return address.into();
    };
    let host = url[Position::BeforeHost..Position::AfterPort].to_lowercase();
    format!(
        "{}://{}{}{}",
        url.scheme(),
        host.strip_prefix("www.").unwrap_or(&host),
        url.path().trim_end_matches('/'),
        &url[Position::AfterPath..Position::AfterQuery]
    )
}

pub fn duplicate_bookmarks(bookmarks: &[LibraryBookmark]) -> Vec<Vec<&LibraryBookmark>> {
    let mut indices = HashMap::new();
    let mut sets: Vec<Vec<&LibraryBookmark>> = Vec::new();
    for bookmark in bookmarks {
        let index = *indices
            .entry(bookmark_key(&bookmark.url))
            .or_insert_with(|| {
                sets.push(Vec::new());
                sets.len() - 1
            });
        sets[index].push(bookmark);
    }
    sets.retain(|set| set.len() > 1);
    for set in &mut sets {
        set.sort_by_key(|bookmark| bookmark.id);
    }
    sets
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookmarks {
    entries: Vec<LibraryBookmark>,
    groups: Vec<BookmarkGroup>,
    icons: BTreeMap<String, String>,
    next_id: u64,
}

fn host_of(address: &str) -> String {
    Url::parse(address)
        .map(|url| url[Position::BeforeHost..Position::AfterPort].into())
        .unwrap_or_default()
}

impl Bookmarks {
    pub(crate) fn from_records(entries: Vec<LibraryBookmark>, groups: Vec<BookmarkGroup>) -> Self {
        Self {
            entries,
            groups,
            ..Self::default()
        }
    }

    fn last_id(&self) -> u64 {
        self.entries
            .iter()
            .map(|b| b.id)
            .chain(self.groups.iter().map(|g| g.id))
            .max()
            .unwrap_or_default()
            .max(self.next_id)
    }

    fn next_id(&mut self) -> u64 {
        self.next_id = self.last_id().saturating_add(1);
        self.next_id
    }

    fn next_position(&self) -> usize {
        self.entries
            .iter()
            .map(|b| b.position)
            .chain(self.groups.iter().map(|g| g.position))
            .max()
            .unwrap_or_default()
            + 1
    }

    fn valid_parent(&self, parent_id: Option<u64>) -> bool {
        parent_id.is_none_or(|id| self.groups.iter().any(|g| g.id == id))
    }

    pub fn list(&self) -> Vec<LibraryBookmark> {
        let mut entries = self.entries.clone();
        entries.sort_by_key(|entry| (entry.position, entry.id));
        for entry in &mut entries {
            entry.icon = self.icons.get(&host_of(&entry.url)).cloned();
        }
        entries
    }

    pub fn groups(&self) -> Vec<BookmarkGroup> {
        let mut groups = self.groups.clone();
        groups.sort_by_key(|group| (group.position, group.id));
        groups
    }

    pub fn has(&self, url: &str) -> bool {
        self.entries.iter().any(|b| b.url == url)
    }

    pub fn add_group(&mut self, name: &str, parent_id: Option<u64>) -> Option<u64> {
        if !self.valid_parent(parent_id) {
            return None;
        }
        let id = self.next_id();
        self.groups.push(BookmarkGroup {
            id,
            name: name.into(),
            parent_id,
            position: self.next_position(),
        });
        Some(id)
    }

    pub fn move_group(&mut self, id: u64, parent: Option<u64>) -> bool {
        if !self.valid_parent(parent) {
            return false;
        }
        let mut at = parent;
        let mut seen = HashSet::new();
        while let Some(ancestor) = at {
            if ancestor == id || !seen.insert(ancestor) {
                return false;
            }
            at = self
                .groups
                .iter()
                .find(|g| g.id == ancestor)
                .and_then(|g| g.parent_id);
        }
        let position = self.next_position();
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == id) {
            group.parent_id = parent;
            group.position = position;
            true
        } else {
            false
        }
    }

    pub fn rename_group(&mut self, id: u64, name: &str) {
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == id) {
            group.name = name.into();
        }
    }

    pub fn remove_group(&mut self, id: u64) {
        let Some(index) = self.groups.iter().position(|g| g.id == id) else {
            return;
        };
        let parent = self.groups.remove(index).parent_id;
        for b in self.entries.iter_mut().filter(|b| b.group_id == Some(id)) {
            b.group_id = parent;
        }
        for g in self.groups.iter_mut().filter(|g| g.parent_id == Some(id)) {
            g.parent_id = parent;
        }
    }

    pub fn edit(&mut self, id: u64, title: &str, url: &str) -> bool {
        if self.entries.iter().any(|b| b.id != id && b.url == url) {
            return false;
        }
        if let Some(entry) = self.entries.iter_mut().find(|b| b.id == id) {
            entry.title = title.into();
            entry.url = url.into();
            true
        } else {
            false
        }
    }

    pub fn rename(&mut self, id: u64, title: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|b| b.id == id) {
            entry.title = title.into();
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|b| b.id != id);
    }

    pub fn remove_url(&mut self, url: &str) {
        self.entries.retain(|b| b.url != url);
    }

    pub fn set_group(&mut self, id: u64, group_id: Option<u64>) {
        if !self.valid_parent(group_id) {
            return;
        }
        let position = self.next_position();
        if let Some(bookmark) = self.entries.iter_mut().find(|b| b.id == id) {
            bookmark.group_id = group_id;
            bookmark.position = position;
        }
    }

    pub fn arrange(&mut self, items: &[BarItem]) {
        for (position, &item) in items.iter().enumerate() {
            let value = match item {
                BarItem::Bookmark(id) => self
                    .entries
                    .iter_mut()
                    .find(|b| b.id == id)
                    .map(|b| &mut b.position),
                BarItem::Group(id) => self
                    .groups
                    .iter_mut()
                    .find(|g| g.id == id)
                    .map(|g| &mut g.position),
            };
            if let Some(value) = value {
                *value = position;
            }
        }
    }

    fn insert(&mut self, url: &str, title: &str, now: u64) -> u64 {
        let id = self.next_id();
        self.entries.push(LibraryBookmark {
            id,
            url: url.into(),
            title: title.into(),
            created_at: now,
            group_id: None,
            position: self.next_position(),
            icon: None,
        });
        id
    }

    pub fn toggle(&mut self, url: &str, title: &str, now: u64) {
        if let Some(index) = self.entries.iter().position(|b| b.url == url) {
            self.entries.remove(index);
        } else {
            self.insert(url, title, now);
        }
    }

    /// Bookmark the distinct open web pages without moving existing bookmarks.
    /// Duplicate URLs retain their first position and latest title, as Map did.
    /// No empty folder is created when every page is already saved.
    pub fn bookmark_tabs<'a>(
        &mut self,
        pages: impl IntoIterator<Item = (&'a str, &'a str)>,
        folder_name: &str,
        now: u64,
    ) -> Option<(u64, usize)> {
        let mut pages_by_url = Vec::<(&str, &str)>::new();
        let mut indices = HashMap::new();
        for (url, title) in pages {
            if !crate::navigation::is_web(url) {
                continue;
            }
            let title = if title.is_empty() { url } else { title };
            if let Some(&index) = indices.get(url) {
                pages_by_url[index] = (url, title);
            } else {
                indices.insert(url, pages_by_url.len());
                pages_by_url.push((url, title));
            }
        }
        let before: HashSet<_> = self.entries.iter().map(|entry| entry.url.clone()).collect();
        let added = self.import_many(pages_by_url, now);
        if added == 0 {
            return None;
        }
        let mut name = folder_name.to_owned();
        for suffix in 2.. {
            if !self.groups.iter().any(|group| group.name == name) {
                break;
            }
            name = format!("{folder_name} ({suffix})");
        }
        let group = self.add_group(&name, None)?;
        for entry in &mut self.entries {
            if !before.contains(&entry.url) {
                entry.group_id = Some(group);
            }
        }
        Some((group, added))
    }

    pub fn import_many<'a>(
        &mut self,
        items: impl IntoIterator<Item = (&'a str, &'a str)>,
        now: u64,
    ) -> usize {
        let mut existing: HashSet<_> = self.entries.iter().map(|b| b.url.clone()).collect();
        let mut added = 0;
        let mut position = self.next_position();
        let mut last_id = self.last_id();
        for (url, title) in items {
            if existing.insert(url.into()) {
                let Some(id) = last_id.checked_add(1) else {
                    break;
                };
                last_id = id;
                self.entries.push(LibraryBookmark {
                    id,
                    url: url.into(),
                    title: title.into(),
                    created_at: now,
                    group_id: None,
                    position,
                    icon: None,
                });
                position = position.saturating_add(1);
                added += 1;
            }
        }
        self.next_id = last_id;
        added
    }

    pub fn place_imported(
        &mut self,
        items: &[super::ImportedBookmark],
        new_urls: &HashSet<String>,
    ) {
        let indexes: HashMap<_, _> = self
            .entries
            .iter()
            .enumerate()
            .map(|(index, bookmark)| (bookmark.url.clone(), index))
            .collect();
        let mut folders = HashMap::new();
        for group in &self.groups {
            folders
                .entry((group.parent_id, group.name.clone()))
                .or_insert(group.id);
        }
        let mut last_id = self.last_id();
        let mut position = self.next_position();
        for item in items
            .iter()
            .filter(|item| new_urls.contains(&item.url) && !item.folder.is_empty())
        {
            let Some(&index) = indexes.get(&item.url) else {
                continue;
            };
            let mut parent = None;
            for name in &item.folder {
                let key = (parent, name.to_string());
                let id = if let Some(&id) = folders.get(&key) {
                    id
                } else {
                    let Some(id) = last_id.checked_add(1) else {
                        break;
                    };
                    last_id = id;
                    self.groups.push(BookmarkGroup {
                        id,
                        name: name.to_string(),
                        parent_id: parent,
                        position,
                    });
                    position = position.saturating_add(1);
                    folders.insert(key, id);
                    id
                };
                parent = Some(id);
            }
            self.entries[index].group_id = parent;
            self.entries[index].position = position;
            position = position.saturating_add(1);
        }
        self.next_id = last_id;
    }

    pub fn set_icon(&mut self, host: &str, icon: &str) {
        self.icons.insert(host.into(), icon.into());
    }

    pub fn icons_for(&self, hosts: &[&str]) -> BTreeMap<String, String> {
        hosts
            .iter()
            .filter_map(|&host| {
                self.icons
                    .get(host)
                    .or_else(|| self.icons.get(&format!("www.{host}")))
                    .map(|icon| (host.into(), icon.clone()))
            })
            .collect()
    }
}
