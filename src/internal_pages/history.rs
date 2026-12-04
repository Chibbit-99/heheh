//! sc://history, as the original's `HistoryPage`: a search, then visits by day, newest first, with a
//! site seen three or more times in a day folded under one row.

use std::fmt::Write;

use jiff::{Timestamp, tz::TimeZone};
use url::Url;

use crate::{
    navigation::is_web,
    profile::Visit,
    web_ui::{confirm_button, empty_state, escape, icon, icon_button, input_class, no_matches},
};

pub const PAGE: &str = "sc://history/";
/// As many visits as the original listed at once.
pub const PAGE_SIZE: usize = 200;
/// A site visited this many times in a day folds under one row, so a long day isn't a wall of rows.
pub const FOLD_FROM: usize = 3;

/// The host of an address, with its port, as `new URL(url).host` gave it.
pub fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|url| {
            let host = url.host_str()?.to_owned();
            Some(match url.port() {
                Some(port) => format!("{host}:{port}"),
                None => host,
            })
        })
        .unwrap_or_default()
}

/// "Thursday, December 3, 2026", as `toLocaleDateString` wrote it in English.
pub fn day_label(ms: u64, zone: &TimeZone) -> String {
    local(ms, zone).strftime("%A, %B %-d, %Y").to_string()
}

/// "11:09 PM".
pub fn time_label(ms: u64, zone: &TimeZone) -> String {
    local(ms, zone).strftime("%-I:%M %p").to_string()
}

fn local(ms: u64, zone: &TimeZone) -> jiff::Zoned {
    Timestamp::from_millisecond(i64::try_from(ms).unwrap_or(i64::MAX))
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(zone.clone())
}

/// One row of a day: a visit, or a site's visits folded together.
#[derive(Debug, PartialEq)]
pub enum DayRow<'a> {
    Page(&'a Visit),
    Site {
        host: String,
        visits: Vec<&'a Visit>,
    },
}

/// A day's visits with repeated sites folded together, each at the place of its newest visit.
pub fn fold_by_site<'a>(visits: &[&'a Visit]) -> Vec<DayRow<'a>> {
    let hosts: Vec<String> = visits.iter().map(|visit| host_of(&visit.url)).collect();
    let mut placed = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for (index, visit) in visits.iter().enumerate() {
        let host = &hosts[index];
        let same: Vec<&Visit> = visits
            .iter()
            .zip(&hosts)
            .filter(|(_, other)| *other == host)
            .map(|(visit, _)| *visit)
            .collect();
        if !host.is_empty() && same.len() >= FOLD_FROM {
            if placed.insert(host.clone()) {
                rows.push(DayRow::Site {
                    host: host.clone(),
                    visits: same,
                });
            }
        } else {
            rows.push(DayRow::Page(visit));
        }
    }
    rows
}

/// The visits a search shows, newest first, by day.
pub fn days<'a>(
    history: &'a [Visit],
    query: &str,
    zone: &TimeZone,
) -> Vec<(String, Vec<&'a Visit>)> {
    let mut days: Vec<(String, Vec<&Visit>)> = Vec::new();
    for visit in crate::library::list_history(history, query, PAGE_SIZE, 0) {
        if !is_web(&visit.url) {
            continue;
        }
        let day = day_label(visit.last_ms, zone);
        match days.last_mut() {
            Some((label, visits)) if *label == day => visits.push(visit),
            _ => days.push((day, vec![visit])),
        }
    }
    days
}

/// Where an action on this page goes, keeping the search it was taken from.
pub fn change_url(query: &str, action: (&str, &str)) -> String {
    let mut url = Url::parse("sc://history/change").expect("history change URL");
    url.query_pairs_mut().append_pair(action.0, action.1);
    if !query.is_empty() {
        url.query_pairs_mut().append_pair("q", query);
    }
    url.into()
}

/// The page to return to after an action, with its search.
pub fn page_url(query: &str) -> String {
    let mut url = Url::parse(PAGE).expect("history URL");
    if !query.is_empty() {
        url.query_pairs_mut().append_pair("q", query);
    }
    url.into()
}

fn visit_row(output: &mut String, visit: &Visit, query: &str, zone: &TimeZone, hide_host: bool) {
    let title = if visit.title.trim().is_empty() {
        &visit.url
    } else {
        &visit.title
    };
    let host = if hide_host {
        String::new()
    } else {
        format!(
            r#"<span class="min-w-0 max-w-60 truncate text-xs text-text-faint">{}</span>"#,
            escape(&host_of(&visit.url))
        )
    };
    let remove = icon_button(
        "Remove from history",
        None,
        true,
        "opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 focus-visible:opacity-100",
        &format!(
            r#" data-href="{}""#,
            escape(&change_url(query, ("remove", &visit.url)))
        ),
        &icon("x", 12, 2.0, ""),
    );
    let _ = write!(
        output,
        r#"<li class="group flex h-9 items-center gap-3 rounded-md px-2 hover:bg-surface-hover"><span class="w-16 shrink-0 text-xs text-text-faint">{time}</span><a href="{href}" class="min-w-0 flex-1 truncate">{title}</a>{host}{remove}</li>"#,
        time = time_label(visit.last_ms, zone),
        href = escape(&visit.url),
        title = escape(title),
    );
}

/// The page under its heading.
pub fn render(history: &[Visit], query: &str, zone: &TimeZone) -> String {
    let days = days(history, query, zone);
    let mut output = String::new();
    // The search; Ask AI and the recaps join it once the assistant is part of the Rust browser.
    let _ = write!(
        output,
        r#"<div class="flex flex-col gap-2"><div class="flex gap-2"><form action="{PAGE}" method="get" role="search" class="relative min-w-0 flex-1"><label>{search_icon}<input name="q" aria-label="Search history" placeholder="Search, or describe a page you remember" spellcheck="false" autocomplete="off" class="{input}" value="{value}" data-search="{PAGE}"></label></form>{clear}</div></div>"#,
        search_icon = icon(
            "search",
            15,
            1.75,
            "pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-text-faint"
        ),
        input = input_class("h-9 w-full pl-9"),
        value = escape(query),
        clear = confirm_button(
            "Clear all",
            "Clear everything?",
            &change_url(query, ("clear", "1")),
            days.is_empty(),
            "h-9 shrink-0"
        ),
    );
    if days.is_empty() {
        output.push_str(&if query.trim().is_empty() {
            empty_state(
                "history",
                "No history yet",
                "Pages you visit appear here, newest first.",
                false,
            )
        } else {
            no_matches()
        });
        return output;
    }
    // A search shows every match on its own; folding is for browsing a day.
    let folding = query.trim().is_empty();
    for (day_index, (day, visits)) in days.iter().enumerate() {
        let _ = write!(
            output,
            r#"<section aria-label="{day}" class="flex flex-col gap-1"><h2 class="sticky top-0 z-10 -mx-2 bg-surface/90 px-2 py-1.5 text-xs font-medium text-text-muted backdrop-blur-sm">{day}</h2><ul>"#,
            day = escape(day)
        );
        let rows = if folding {
            fold_by_site(visits)
        } else {
            visits.iter().map(|visit| DayRow::Page(visit)).collect()
        };
        for row in rows {
            match row {
                DayRow::Page(visit) => visit_row(&mut output, visit, query, zone, false),
                DayRow::Site { host, visits } => {
                    let newest = time_label(visits[0].last_ms, zone);
                    let oldest = time_label(visits[visits.len() - 1].last_ms, zone);
                    // The span of the visits, when there is one: the first time is already at the start of the row.
                    let span = if oldest == newest {
                        String::new()
                    } else {
                        format!(
                            r#"<span class="min-w-0 max-w-60 truncate text-xs text-text-faint">{oldest} to {newest}</span>"#
                        )
                    };
                    let id = format!("site-{day_index}-{host}");
                    let _ = write!(
                        output,
                        r#"<li class="flex flex-col"><button type="button" aria-expanded="false" data-toggle="{id}" class="group/fold flex h-9 items-center gap-3 rounded-md px-2 text-left hover:bg-surface-hover"><span class="w-16 shrink-0 text-xs text-text-faint">{newest}</span><span class="flex min-w-0 flex-1 items-center gap-1.5">{chevron}<span class="truncate font-medium">{host_text}</span><span class="shrink-0 rounded-sm bg-surface-active px-1.5 text-2xs text-text-muted tabular-nums">{count} pages</span></span>{span}</button><ul id="{id}" hidden aria-label="Pages on {host_text}" class="ml-[5.25rem] border-l border-border pl-1">"#,
                        id = escape(&id),
                        chevron = icon(
                            "chevron-right",
                            15,
                            2.0,
                            "-ml-0.5 shrink-0 text-text-muted transition-transform group-aria-expanded/fold:rotate-90"
                        ),
                        host_text = escape(&host),
                        count = visits.len(),
                    );
                    for visit in visits {
                        visit_row(&mut output, visit, query, zone, true);
                    }
                    output.push_str("</ul></li>");
                }
            }
        }
        output.push_str("</ul></section>");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(url: &str, title: &str, last_ms: u64) -> Visit {
        Visit {
            url: url.into(),
            title: title.into(),
            count: 1,
            last_ms,
        }
    }

    // 2026-12-03 23:09 UTC.
    const EVENING: u64 = 1_796_339_340_000;
    const MINUTE: u64 = 60_000;

    #[test]
    fn labels_read_as_the_original_wrote_them() {
        assert_eq!(
            day_label(EVENING, &TimeZone::UTC),
            "Thursday, December 3, 2026"
        );
        assert_eq!(time_label(EVENING, &TimeZone::UTC), "11:09 PM");
        assert_eq!(
            time_label(EVENING - 23 * 60 * MINUTE, &TimeZone::UTC),
            "12:09 AM"
        );
        assert_eq!(host_of("http://127.0.0.1:36785/a"), "127.0.0.1:36785");
        assert_eq!(host_of("https://example.com/"), "example.com");
        assert_eq!(host_of("not a url"), "");
    }

    #[test]
    fn three_visits_to_a_site_fold_at_the_newest() {
        let visits = [
            visit("https://a.test/3", "A3", EVENING),
            visit("https://b.test/", "B", EVENING - MINUTE),
            visit("https://a.test/2", "A2", EVENING - 2 * MINUTE),
            visit("https://a.test/1", "A1", EVENING - 3 * MINUTE),
            visit("https://c.test/1", "C1", EVENING - 4 * MINUTE),
            visit("https://c.test/2", "C2", EVENING - 5 * MINUTE),
        ];
        let refs: Vec<&Visit> = visits.iter().collect();
        let rows = fold_by_site(&refs);
        assert_eq!(rows.len(), 4);
        assert!(
            matches!(&rows[0], DayRow::Site { host, visits } if host == "a.test" && visits.len() == 3 && visits[0].title == "A3")
        );
        assert_eq!(rows[1], DayRow::Page(&visits[1]));
        assert_eq!(rows[2], DayRow::Page(&visits[4]));
        assert_eq!(rows[3], DayRow::Page(&visits[5]));
    }

    #[test]
    fn days_group_newest_first_and_only_web_pages() {
        let history = [
            visit("https://a.test/", "Old", EVENING - 24 * 60 * MINUTE),
            visit("https://b.test/", "New", EVENING),
            visit("sc://settings/", "Settings", EVENING),
        ];
        let days = days(&history, "", &TimeZone::UTC);
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].0, "Thursday, December 3, 2026");
        assert_eq!(days[0].1[0].title, "New");
        assert_eq!(days[1].0, "Wednesday, December 2, 2026");
    }

    #[test]
    fn page_shows_folds_rows_and_the_empty_states() {
        let history: Vec<Visit> = (0..3)
            .map(|index| {
                visit(
                    &format!("http://127.0.0.1:36785/{index}"),
                    &format!("Page {index}"),
                    EVENING - index * MINUTE,
                )
            })
            .chain([visit("https://example.com/<x>", "", EVENING - 10 * MINUTE)])
            .collect();
        let html = render(&history, "", &TimeZone::UTC);
        assert!(html.contains(r#"placeholder="Search, or describe a page you remember""#));
        assert!(html.contains(
            r#"data-confirm="Clear everything?" data-href="sc://history/change?clear=1""#
        ));
        assert!(html.contains(r#"<h2 class="sticky top-0 z-10 -mx-2 bg-surface/90 px-2 py-1.5 text-xs font-medium text-text-muted backdrop-blur-sm">Thursday, December 3, 2026</h2>"#));
        assert!(html.contains(">127.0.0.1:36785</span>"));
        assert!(html.contains(">3 pages</span>"));
        assert!(html.contains(">11:07 PM to 11:09 PM</span>"));
        assert!(html.contains(r#"<a href="https://example.com/&lt;x&gt;" class="min-w-0 flex-1 truncate">https://example.com/&lt;x&gt;</a>"#));
        assert!(html.contains(
            r#"data-href="sc://history/change?remove=https%3A%2F%2Fexample.com%2F%3Cx%3E""#
        ));

        let searched = render(&history, "page", &TimeZone::UTC);
        assert!(!searched.contains("pages</span>"));
        assert!(
            searched.contains(
                "sc://history/change?remove=http%3A%2F%2F127.0.0.1%3A36785%2F0&amp;q=page"
            )
        );
        assert!(render(&history, "zzz", &TimeZone::UTC).contains("Nothing matches that search"));
        let empty = render(&[], "", &TimeZone::UTC);
        assert!(empty.contains("No history yet") && empty.contains(" disabled>Clear all</button>"));
    }
}
