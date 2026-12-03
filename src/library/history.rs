use std::collections::{HashMap, HashSet};

use url::Url;

use crate::profile::Visit;

const DAY_MS: f64 = 86_400_000.0;

pub fn record_visit(history: &mut Vec<Visit>, url: &str, title: &str, now: u64) -> bool {
    if !url
        .get(..7)
        .is_some_and(|value| value.eq_ignore_ascii_case("http://"))
        && !url
            .get(..8)
            .is_some_and(|value| value.eq_ignore_ascii_case("https://"))
    {
        return false;
    }
    let previous = history
        .iter()
        .position(|visit| visit.url == url)
        .map(|index| history.remove(index));
    history.insert(
        0,
        Visit {
            url: url.into(),
            title: if title.is_empty() {
                previous.as_ref().map_or("", |visit| visit.title.as_str())
            } else {
                title
            }
            .into(),
            count: previous.map_or(1, |visit| visit.count.saturating_add(1)),
            last_ms: now,
        },
    );
    true
}

pub fn update_visit_title(history: &mut [Visit], url: &str, title: &str) -> bool {
    if !title.is_empty()
        && let Some(visit) = history.iter_mut().find(|visit| visit.url == url)
        && visit.title != title
    {
        visit.title = title.into();
        return true;
    }
    false
}

pub fn import_history(history: &mut Vec<Visit>, entries: impl IntoIterator<Item = Visit>) -> usize {
    let previous = history.len();
    let mut addresses: HashSet<_> = history.iter().map(|visit| visit.url.clone()).collect();
    history.extend(
        entries
            .into_iter()
            .filter(|visit| addresses.insert(visit.url.clone())),
    );
    history.sort_by_key(|visit| std::cmp::Reverse(visit.last_ms));
    history.len() - previous
}

pub fn merge_history(history: &mut Vec<Visit>, entries: impl IntoIterator<Item = Visit>) {
    let mut addresses: HashMap<_, _> = history
        .iter()
        .enumerate()
        .map(|(index, visit)| (visit.url.clone(), index))
        .collect();
    for entry in entries {
        if let Some(index) = addresses.get(&entry.url) {
            let visit = &mut history[*index];
            visit.count = visit.count.max(entry.count);
            visit.last_ms = visit.last_ms.max(entry.last_ms);
            if !entry.title.is_empty() {
                visit.title = entry.title;
            }
        } else {
            addresses.insert(entry.url.clone(), history.len());
            history.push(entry);
        }
    }
    history.sort_by_key(|visit| std::cmp::Reverse(visit.last_ms));
}

fn matches(visit: &Visit, query: &str) -> bool {
    visit.url.to_ascii_lowercase().contains(query)
        || visit.title.to_ascii_lowercase().contains(query)
}

pub fn list_history<'a>(
    history: &'a [Visit],
    query: &str,
    limit: usize,
    offset: usize,
) -> Vec<&'a Visit> {
    let query = query.trim().to_ascii_lowercase();
    let mut entries: Vec<_> = history
        .iter()
        .filter(|visit| matches(visit, &query))
        .collect();
    entries.sort_by_key(|visit| std::cmp::Reverse(visit.last_ms));
    entries.into_iter().skip(offset).take(limit).collect()
}

pub fn search_history_terms<'a>(
    history: &'a [Visit],
    terms: &[String],
    after: Option<u64>,
    before: Option<u64>,
    limit: usize,
) -> Vec<&'a Visit> {
    let terms: Vec<_> = terms.iter().map(|term| term.to_ascii_lowercase()).collect();
    let mut entries: Vec<_> = history
        .iter()
        .filter(|visit| {
            visit.last_ms >= after.unwrap_or(0)
                && visit.last_ms < before.unwrap_or(u64::MAX)
                && terms.iter().any(|term| matches(visit, term))
        })
        .collect();
    entries.sort_by_key(|visit| std::cmp::Reverse(visit.last_ms));
    entries.truncate(limit);
    entries
}

pub fn history_between(history: &[Visit], after: u64, before: u64, limit: usize) -> Vec<&Visit> {
    let mut entries: Vec<_> = history
        .iter()
        .filter(|visit| (after..before).contains(&visit.last_ms))
        .collect();
    entries.sort_by_key(|visit| visit.last_ms);
    entries.truncate(limit);
    entries
}

pub fn top_history(history: &[Visit], limit: usize) -> Vec<&Visit> {
    let mut entries: Vec<_> = history.iter().collect();
    entries.sort_by_key(|visit| std::cmp::Reverse((visit.count, visit.last_ms)));
    entries.truncate(limit);
    entries
}

pub fn find_history<'a>(history: &'a [Visit], url: &str) -> Option<&'a Visit> {
    history.iter().find(|visit| visit.url == url)
}

pub fn delete_history(history: &mut Vec<Visit>, url: &str) -> bool {
    let previous = history.len();
    history.retain(|visit| visit.url != url);
    history.len() != previous
}

pub fn clear_history_since(history: &mut Vec<Visit>, since: u64) -> usize {
    let previous = history.len();
    history.retain(|visit| visit.last_ms < since);
    previous - history.len()
}

pub fn forget_site_history(history: &mut Vec<Visit>, base: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut origins = Vec::new();
    history.retain(|visit| {
        let Ok(url) = Url::parse(&visit.url) else {
            return true;
        };
        let Some(host) = url.host_str() else {
            return true;
        };
        if host != base
            && !host
                .strip_suffix(base)
                .is_some_and(|prefix| prefix.ends_with('.'))
        {
            return true;
        }
        let origin = url.origin().ascii_serialization();
        if seen.insert(origin.clone()) {
            origins.push(origin);
        }
        false
    });
    origins
}

pub fn search_history<'a>(
    history: &'a [Visit],
    query: &str,
    limit: usize,
    now: u64,
) -> Vec<&'a Visit> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let prefix = |visit: &Visit| {
        let address = visit.url.to_ascii_lowercase();
        let address = address
            .split_once("://")
            .map_or(address.as_str(), |(_, bare)| bare);
        address
            .strip_prefix("www.")
            .unwrap_or(address)
            .starts_with(&query)
    };
    let frecency = |visit: &Visit| {
        f64::from(visit.count) / (1.0 + (now as f64 - visit.last_ms as f64) / DAY_MS)
    };
    let mut entries: Vec<_> = history
        .iter()
        .filter(|visit| matches(visit, &query))
        .collect();
    entries.sort_by(|left, right| {
        prefix(right)
            .cmp(&prefix(left))
            .then_with(|| frecency(right).total_cmp(&frecency(left)))
    });
    entries.truncate(limit);
    entries
}
