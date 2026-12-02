use std::collections::HashSet;

use url::Url;

use crate::{
    calc::{calculate, format_calculation},
    navigation::{
        SEARCH_ENGINES, SearchKeyword, is_new_tab, keyword_named, keyword_search,
        resolve_with_keywords, search,
    },
    profile::{Bookmark, Visit},
    units::convert_units,
};

pub const MAX_SUGGESTIONS: usize = 8;
const MAX_TABS: usize = 2;
const MAX_SEARCH_SUGGESTIONS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Bookmarks,
    History,
    Tabs,
    Ai,
}

pub const SCOPES: &[(Scope, &str, &str)] = &[
    (Scope::Bookmarks, "bookmarks", "Search bookmarks"),
    (Scope::History, "history", "Search history"),
    (Scope::Tabs, "tabs", "Search open tabs"),
    (Scope::Ai, "ai", "Ask scTerra AI"),
];

impl Scope {
    pub fn keyword(self) -> &'static str {
        SCOPES
            .iter()
            .find(|(scope, _, _)| *scope == self)
            .expect("known scope")
            .1
    }
}

pub fn scope_from_input(input: &str) -> Option<(Scope, &str)> {
    let (prefix, rest) = input.strip_prefix('@')?.split_once(char::is_whitespace)?;
    let prefix = prefix.to_ascii_lowercase();
    if prefix.is_empty()
        || !prefix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return None;
    }
    let mut matches = SCOPES
        .iter()
        .filter(|(_, word, _)| word.starts_with(&prefix));
    let (scope, _, _) = matches.next()?;
    matches.next().is_none().then_some((*scope, rest))
}

pub fn complete_domain(input: &str) -> Option<String> {
    let word = input.trim();
    if !word
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        || !word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return None;
    }
    Some(format!("https://www.{}.com/", word.to_ascii_lowercase()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Autofill {
    pub text: String,
    pub url: String,
}

fn trim_address_prefix(address: &str) -> &str {
    let lower = address.to_ascii_lowercase();
    let begin = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        0
    };
    let begin = if lower[begin..].starts_with("www.") {
        begin + 4
    } else {
        begin
    };
    &address[begin..]
}

pub fn inline_autofill<'a>(
    input: &str,
    urls: impl IntoIterator<Item = &'a str>,
) -> Option<Autofill> {
    if input.is_empty() || input.chars().any(char::is_whitespace) {
        return None;
    }
    let raw = trim_address_prefix(input);
    let typed = raw.to_lowercase();
    if typed.is_empty() || typed.starts_with('/') || typed.contains(['?', '#']) {
        return None;
    }
    let wants_path = typed.contains('/');
    for candidate in urls {
        let Ok(parsed) = Url::parse(candidate) else {
            continue;
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            continue;
        }
        if wants_path {
            let whole = trim_address_prefix(candidate);
            if whole.to_lowercase().starts_with(&typed)
                && let Some(suffix) = whole.get(raw.len()..).filter(|suffix| !suffix.is_empty())
            {
                return Some(Autofill {
                    text: format!("{input}{suffix}"),
                    url: candidate.into(),
                });
            }
        } else {
            let authority = &parsed[url::Position::BeforeHost..url::Position::AfterPort];
            let host = authority.strip_prefix("www.").unwrap_or(authority);
            if host.to_lowercase().starts_with(&typed) {
                let suffix = host.get(raw.len()..)?;
                let url = format!("{}://{authority}/", parsed.scheme());
                return Some(Autofill {
                    text: format!("{input}{suffix}/"),
                    url,
                });
            }
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Tabs,
    Bookmarks,
    History,
    Assistant,
}

const DEFAULT_SOURCES: &[Source] = &[
    Source::Tabs,
    Source::Bookmarks,
    Source::History,
    Source::Assistant,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Navigate,
    Search,
    Tab,
    Bookmark,
    History,
    SearchSuggestion,
    Ask,
    AskPage,
    Calculate,
    Scope,
    Keyword,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Navigate(String),
    Copy(String),
    SwitchTab(u64),
    Ask(String),
    AskPage(String),
    Scope(Scope),
    Fill(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub detail: Option<String>,
    pub action: Action,
}

impl Suggestion {
    fn new(
        id: impl Into<String>,
        kind: Kind,
        title: impl Into<String>,
        detail: Option<String>,
        action: Action,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            title: title.into(),
            detail,
            action,
        }
    }
}

pub struct OpenTab<'a> {
    pub id: u64,
    pub url: &'a str,
    pub title: &'a str,
}

#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub history: &'a [&'a Visit],
    pub bookmarks: &'a [Bookmark],
    pub tabs: &'a [OpenTab<'a>],
    pub active_tab: Option<u64>,
    pub search_suggestions: &'a [&'a str],
    pub assistant_ready: bool,
    pub sources: &'a [Source],
    pub engine: (&'a str, &'a str),
    pub autofill: Option<&'a Autofill>,
    pub calculator: bool,
    pub scope: Option<Scope>,
    pub keywords: &'a [SearchKeyword],
}

impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            history: &[],
            bookmarks: &[],
            tabs: &[],
            active_tab: None,
            search_suggestions: &[],
            assistant_ready: false,
            sources: DEFAULT_SOURCES,
            engine: SEARCH_ENGINES[0],
            autofill: None,
            calculator: true,
            scope: None,
            keywords: &[],
        }
    }
}

fn matches(needle: &str, url: &str, title: &str) -> bool {
    url.to_lowercase().contains(needle) || title.to_lowercase().contains(needle)
}

fn label<'a>(title: &'a str, url: &'a str) -> &'a str {
    if title.is_empty() { url } else { title }
}

fn tab_row(tab: &OpenTab<'_>) -> Suggestion {
    Suggestion::new(
        format!("tab:{}", tab.id),
        Kind::Tab,
        label(tab.title, tab.url),
        Some(tab.url.into()),
        Action::SwitchTab(tab.id),
    )
}

fn local_row(kind: Kind, key: &str, title: &str, url: &str) -> Suggestion {
    Suggestion::new(
        format!("{key}:{url}"),
        kind,
        label(title, url),
        Some(url.into()),
        Action::Navigate(url.into()),
    )
}

fn assistant_rows(input: &str) -> [Suggestion; 2] {
    [
        Suggestion::new(
            "ask",
            Kind::Ask,
            input,
            Some("Ask scTerra".into()),
            Action::Ask(input.into()),
        ),
        Suggestion::new(
            "ask-page",
            Kind::AskPage,
            input,
            Some("Ask Assistant".into()),
            Action::AskPage(input.into()),
        ),
    ]
}

fn scoped(input: &str, scope: Scope, options: &Options<'_>) -> Vec<Suggestion> {
    let needle = input.to_lowercase();
    match scope {
        Scope::Ai if options.assistant_ready && !input.is_empty() => assistant_rows(input).into(),
        Scope::Ai => Vec::new(),
        Scope::Tabs => options
            .tabs
            .iter()
            .filter(|tab| {
                Some(tab.id) != options.active_tab
                    && !is_new_tab(tab.url)
                    && matches(&needle, tab.url, tab.title)
            })
            .take(MAX_SUGGESTIONS)
            .map(tab_row)
            .collect(),
        Scope::Bookmarks => options
            .bookmarks
            .iter()
            .filter(|bookmark| matches(&needle, &bookmark.url, &bookmark.title))
            .take(MAX_SUGGESTIONS)
            .map(|entry| local_row(Kind::Bookmark, "bookmark", &entry.title, &entry.url))
            .collect(),
        Scope::History if input.is_empty() => Vec::new(),
        Scope::History => options
            .history
            .iter()
            .take(MAX_SUGGESTIONS)
            .map(|entry| local_row(Kind::History, "history", &entry.title, &entry.url))
            .collect(),
    }
}

pub fn build_suggestions(input: &str, options: &Options<'_>) -> Vec<Suggestion> {
    let input = input.trim();
    if let Some(scope) = options.scope {
        return scoped(input, scope, options);
    }
    if input.is_empty() {
        return Vec::new();
    }
    if let Some(prefix) = input.strip_prefix('@').filter(|prefix| {
        prefix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    }) {
        let prefix = prefix.to_ascii_lowercase();
        let scopes = SCOPES
            .iter()
            .filter(|(scope, key, _)| {
                key.starts_with(&prefix) && (*scope != Scope::Ai || options.assistant_ready)
            })
            .map(|(scope, key, hint)| {
                Suggestion::new(
                    format!("scope:{key}"),
                    Kind::Scope,
                    format!("@{key}"),
                    Some((*hint).into()),
                    Action::Scope(*scope),
                )
            })
            .collect::<Vec<_>>();
        if !scopes.is_empty() {
            return scopes;
        }
    }

    let needle = input.to_lowercase();
    let (engine, template) = options.engine;
    let resolved = resolve_with_keywords(input, template, &[]);
    let web_search = search(template, input);
    let is_search = resolved == web_search;
    let site = keyword_search(input, options.keywords);
    let mut seen = HashSet::from([resolved.clone()]);
    let mut results = if let Some((keyword, query, target)) = &site {
        seen.insert(target.clone());
        vec![
            Suggestion::new(
                "default",
                Kind::Search,
                *query,
                Some(format!("Search {}", keyword.name)),
                Action::Navigate(target.clone()),
            ),
            Suggestion::new(
                "web",
                Kind::Search,
                input,
                Some(format!("Search {engine}")),
                Action::Navigate(web_search),
            ),
        ]
    } else if let Some(autofill) = options.autofill {
        seen.insert(autofill.url.clone());
        vec![Suggestion::new(
            "default",
            Kind::Navigate,
            &autofill.url,
            None,
            Action::Navigate(autofill.url.clone()),
        )]
    } else if is_search {
        vec![Suggestion::new(
            "default",
            Kind::Search,
            input,
            Some(format!("Search {engine}")),
            Action::Navigate(resolved),
        )]
    } else {
        vec![Suggestion::new(
            "default",
            Kind::Navigate,
            &resolved,
            None,
            Action::Navigate(resolved.clone()),
        )]
    };
    if site.is_none()
        && let Some(keyword) = keyword_named(input, options.keywords)
    {
        results.push(Suggestion::new(
            "keyword",
            Kind::Keyword,
            format!("Search {}", keyword.name),
            Some(format!("{} and your search", keyword.keyword)),
            Action::Fill(format!("{} ", keyword.keyword)),
        ));
    }
    if options.calculator {
        if let Some(sum) = calculate(input) {
            let answer = format_calculation(sum);
            let expression = input.strip_suffix('=').unwrap_or(input).trim();
            results.push(Suggestion::new(
                "calc",
                Kind::Calculate,
                format!("{expression} = {answer}"),
                None,
                Action::Copy(answer),
            ));
        } else if let Some(converted) = convert_units(input) {
            results.push(Suggestion::new(
                "calc",
                Kind::Calculate,
                format!("{input} = {}", converted.text),
                None,
                Action::Copy(converted.answer),
            ));
        }
    }
    if is_search && options.assistant_ready && options.sources.contains(&Source::Assistant) {
        results.extend(assistant_rows(input));
    }
    if options.sources.contains(&Source::Tabs) {
        for tab in options
            .tabs
            .iter()
            .filter(|tab| {
                Some(tab.id) != options.active_tab
                    && !is_new_tab(tab.url)
                    && matches(&needle, tab.url, tab.title)
            })
            .take(MAX_TABS)
        {
            seen.insert(tab.url.into());
            results.push(tab_row(tab));
        }
    }
    if options.sources.contains(&Source::Bookmarks) {
        for bookmark in options.bookmarks {
            if results.len() >= MAX_SUGGESTIONS - 1 {
                break;
            }
            if matches(&needle, &bookmark.url, &bookmark.title) && seen.insert(bookmark.url.clone())
            {
                results.push(local_row(
                    Kind::Bookmark,
                    "bookmark",
                    &bookmark.title,
                    &bookmark.url,
                ));
            }
        }
    }
    if options.sources.contains(&Source::History) {
        for visit in options.history {
            if results.len() >= MAX_SUGGESTIONS - 1 {
                break;
            }
            if seen.insert(visit.url.clone()) {
                results.push(local_row(
                    Kind::History,
                    "history",
                    &visit.title,
                    &visit.url,
                ));
            }
        }
    }
    for phrase in options
        .search_suggestions
        .iter()
        .filter(|phrase| phrase.to_lowercase() != needle)
        .take(MAX_SEARCH_SUGGESTIONS)
    {
        if results.len() >= MAX_SUGGESTIONS {
            break;
        }
        results.push(Suggestion::new(
            format!("suggest:{phrase}"),
            Kind::SearchSuggestion,
            *phrase,
            None,
            Action::Navigate(search(template, phrase)),
        ));
    }
    results
}
