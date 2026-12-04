//! sc://archive, as the original's `ArchivePage`: saved tab sets with their timetables, when unused
//! tabs archive themselves, snoozed tabs, closed groups, and the archived tabs by day.

use std::fmt::Write;

use jiff::{Timestamp, tz::TimeZone};
use url::Url;

use crate::{
    archive::{ARCHIVE_CHOICES, ArchivedTab, ClosedGroup},
    snooze::SnoozedTab,
    tab_tools::schedule::Routine,
    web_ui::{
        REFRESH_ON_SHOW, Size, Variant, button_class, confirm_button, cx, empty_state, escape,
        icon, icon_button, input_class, no_matches, select_class,
    },
};

use super::history::day_label;

pub const PAGE: &str = "sc://archive/";
pub const CHANGE: &str = "sc://archive/change";
/// The longest name a saved tab set takes, as the original's text field.
pub const MAX_SET_NAME: usize = 80;

/// The days of a routine, Monday first, as the original's day buttons.
pub const DAYS: [(u8, &str, &str); 7] = [
    (1, "M", "Monday"),
    (2, "T", "Tuesday"),
    (3, "W", "Wednesday"),
    (4, "T", "Thursday"),
    (5, "F", "Friday"),
    (6, "S", "Saturday"),
    (0, "S", "Sunday"),
];

/// What the archive page draws from.
pub struct ArchiveView<'a> {
    pub archived: &'a [ArchivedTab],
    pub snoozed: &'a [&'a SnoozedTab],
    pub closed_groups: &'a [ClosedGroup],
    pub tab_sets: &'a [ClosedGroup],
    pub routines: &'a [Routine],
    /// Workspaces by id and name, for where a routine opens its set.
    pub workspaces: &'a [(String, String)],
    pub archive_after_days: u8,
    pub query: &'a str,
    /// The tab set whose timetable is open for editing.
    pub editing: Option<&'a str>,
}

/// "Never", "After a day unused", "After 3 days unused".
pub fn choice_label(days: u8) -> String {
    match days {
        0 => "Never".into(),
        1 => "After a day unused".into(),
        days => format!("After {days} days unused"),
    }
}

/// The host of an address without `www.`, or the address itself.
pub fn host_of(url: &str) -> String {
    let host = super::history::host_of(url);
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if host.is_empty() {
        url.into()
    } else {
        host.into()
    }
}

/// The line under a set with a timetable: "Opens Mon–Fri at 09:00 in Work".
pub fn routine_line(routine: &Routine, workspace: Option<&str>) -> String {
    let label = routine.label();
    let label = ["Every day", "Weekends"]
        .into_iter()
        .find_map(|words| {
            label
                .strip_prefix(words)
                .map(|rest| format!("{}{rest}", words.to_lowercase()))
        })
        .unwrap_or(label);
    match workspace {
        Some(name) => format!("Opens {label} in {name}"),
        None => format!("Opens {label}"),
    }
}

/// A routine from the editor's fields: `None` without a day or a valid time.
pub fn routine_from(
    set_id: &str,
    days: &[u8],
    time: &str,
    workspace: Option<&str>,
    last_run: Option<String>,
) -> Option<Routine> {
    let mut days: Vec<u8> = days.iter().copied().filter(|day| *day < 7).collect();
    days.sort_unstable();
    days.dedup();
    let routine = Routine {
        set_id: set_id.into(),
        days,
        time: time.into(),
        workspace: workspace.filter(|id| !id.is_empty()).map(Into::into),
        last_run,
    };
    let well_formed = time.len() == 5 && time.as_bytes()[2] == b':';
    (well_formed && routine.is_valid()).then_some(routine)
}

/// "Fri, Dec 4, 9:00 AM", as the original wrote when a snoozed tab comes back.
pub fn wake_label(ms: i64, zone: &TimeZone) -> String {
    Timestamp::from_millisecond(ms)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(zone.clone())
        .strftime("%a, %b %-d, %-I:%M %p")
        .to_string()
}

fn short_date(ms: i64, zone: &TimeZone) -> String {
    Timestamp::from_millisecond(ms)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(zone.clone())
        .strftime("%b %-d")
        .to_string()
}

pub fn change_url(params: &[(&str, &str)]) -> String {
    let mut url = Url::parse(CHANGE).expect("archive change URL");
    url.query_pairs_mut().extend_pairs(params);
    url.into()
}

fn href(params: &[(&str, &str)]) -> String {
    format!(r#" data-href="{}""#, escape(&change_url(params)))
}

const ROW: &str = "group flex h-9 items-center gap-3 rounded-md px-2 hover:bg-surface-hover";
const HOVER_ONLY: &str = "opacity-0 group-hover:opacity-100 focus-visible:opacity-100";
const ROW_TITLE: &str = "min-w-0 flex-1 truncate text-left";
const SECTION_HEADING: &str = "text-xs font-medium text-text-muted";

fn routine_editor(
    output: &mut String,
    set: &ClosedGroup,
    routine: Option<&Routine>,
    workspaces: &[(String, String)],
) {
    let days = routine.map_or(&[1, 2, 3, 4, 5][..], |routine| &routine.days[..]);
    let time = routine.map_or("09:00", |routine| routine.time.as_str());
    let _ = write!(
        output,
        r#"<form action="{CHANGE}" method="get" class="ml-6 flex flex-col gap-2.5 rounded-md border border-border p-3 text-sm" data-escape-href="{PAGE}"><input type="hidden" name="action" value="routine"><input type="hidden" name="set" value="{set}"><div class="flex flex-wrap items-center gap-x-3 gap-y-2"><div role="group" aria-label="Days" class="flex gap-1">"#,
        set = escape(&set.id)
    );
    for (day, label, name) in DAYS {
        let _ = write!(
            output,
            r#"<label title="{name}"><input type="checkbox" name="day" value="{day}" aria-label="{name}" class="peer sr-only"{checked}><span class="grid size-7 cursor-pointer place-items-center rounded-md border border-border text-xs text-text-muted hover:text-text peer-checked:border-transparent peer-checked:bg-text peer-checked:font-medium peer-checked:text-surface peer-focus-visible:outline-2 peer-focus-visible:outline-offset-1 peer-focus-visible:outline-focus-ring">{label}</span></label>"#,
            checked = if days.contains(&day) { " checked" } else { "" }
        );
    }
    let _ = write!(
        output,
        r#"</div><label class="flex items-center gap-1.5 text-text-muted">at<input type="time" name="time" required aria-label="Time" class="{input}" value="{time}"></label>"#,
        input = input_class("w-28"),
        time = escape(time)
    );
    if workspaces.len() > 1 {
        let chosen = routine.and_then(|routine| routine.workspace.as_deref());
        let _ = write!(
            output,
            r#"<label class="flex items-center gap-1.5 text-text-muted">in<select name="workspace" aria-label="Workspace" class="{}"><option value="">Whichever is open</option>"#,
            select_class("w-36")
        );
        for (id, name) in workspaces {
            let _ = write!(
                output,
                r#"<option value="{}"{}>{}</option>"#,
                escape(id),
                if chosen == Some(id.as_str()) {
                    " selected"
                } else {
                    ""
                },
                escape(name)
            );
        }
        output.push_str("</select></label>");
    }
    output.push_str(r#"</div><p class="text-xs text-text-faint">It opens once a day at that time while scTerra is open, or when you open scTerra within three hours of it.</p><div class="flex justify-end gap-2">"#);
    if routine.is_some() {
        let _ = write!(
            output,
            r#"<button type="button"{} class="{}">Stop opening it</button>"#,
            href(&[("action", "routine-remove"), ("set", &set.id)]),
            button_class(Variant::Ghost, Size::Md, "mr-auto")
        );
    }
    let _ = write!(
        output,
        r#"<a href="{PAGE}" class="{}">Cancel</a><button type="submit" class="{}">Save</button></div></form>"#,
        button_class(Variant::Ghost, Size::Md, ""),
        button_class(Variant::Primary, Size::Md, "")
    );
}

fn saved_tab_sets(output: &mut String, view: &ArchiveView) {
    let _ = write!(
        output,
        r#"<section aria-label="Saved tab sets" class="flex flex-col gap-3 rounded-lg bg-surface p-4 shadow-1"><form action="{CHANGE}" method="get" class="flex items-center gap-2"><input type="hidden" name="action" value="save-set"><input name="name" required aria-label="Name for this set of tabs" maxlength="{MAX_SET_NAME}" placeholder="Save the open tabs as…" spellcheck="false" autocomplete="off" class="{input}"><button type="submit" class="{save}" disabled>Save</button></form>"#,
        input = input_class("min-w-0 flex-1"),
        save = button_class(Variant::Secondary, Size::Md, ""),
    );
    if view.tab_sets.is_empty() {
        output.push_str("</section>");
        return;
    }
    output.push_str(r#"<ul class="flex flex-col">"#);
    for set in view.tab_sets {
        let routine = view
            .routines
            .iter()
            .find(|routine| routine.set_id == set.id);
        let workspace = routine
            .and_then(|routine| routine.workspace.as_deref())
            .and_then(|id| view.workspaces.iter().find(|(one, _)| one == id))
            .map(|(_, name)| name.as_str());
        let line = routine.map_or_else(String::new, |routine| {
            format!(
                r#"<span class="truncate text-xs text-text-faint">{}</span>"#,
                escape(&routine_line(routine, workspace))
            )
        });
        let split = set.split == Some(true);
        let count = if split {
            "Split view".to_owned()
        } else {
            format!(
                "{} {}",
                set.tabs.len(),
                if set.tabs.len() == 1 { "tab" } else { "tabs" }
            )
        };
        let editing = view.editing == Some(set.id.as_str());
        let timetable = if routine.is_some() {
            format!("Change when {} opens", set.name)
        } else {
            format!("Set a timetable for {}", set.name)
        };
        let edit_href = if editing {
            PAGE.to_owned()
        } else {
            let mut url = Url::parse(PAGE).expect("archive URL");
            url.query_pairs_mut().append_pair("edit", &set.id);
            url.into()
        };
        let _ = write!(
            output,
            r#"<li class="flex flex-col gap-1.5"><div class="{row}">{icon}<span class="flex min-w-0 flex-1 flex-col"><span class="truncate">{name}</span>{line}</span><span class="shrink-0 text-xs text-text-faint">{count}</span>{timetable}<button type="button"{open} class="{ghost}">Open</button>{remove}</div>"#,
            row = cx(&[
                "flex items-center gap-2 rounded-md px-1.5 hover:bg-surface-hover",
                if routine.is_some() {
                    "min-h-11 py-1"
                } else {
                    "h-9"
                },
            ]),
            icon = icon(
                if split { "columns-2" } else { "layers" },
                14,
                1.75,
                "shrink-0 text-text-faint"
            ),
            name = escape(&set.name),
            timetable = icon_button(
                &timetable,
                None,
                true,
                if routine.is_some() { "text-accent" } else { "" },
                &format!(
                    r#" data-href="{}" aria-expanded="{editing}""#,
                    escape(&edit_href)
                ),
                &icon("calendar-clock", 13, 1.75, ""),
            ),
            open = href(&[("action", "open-set"), ("id", &set.id)]),
            ghost = button_class(Variant::Ghost, Size::Md, ""),
            remove = icon_button(
                &format!("Remove {}", set.name),
                None,
                true,
                "",
                &href(&[("action", "remove-set"), ("id", &set.id)]),
                &icon("x", 13, 1.75, ""),
            ),
        );
        if editing {
            routine_editor(output, set, routine, view.workspaces);
        }
        output.push_str("</li>");
    }
    output.push_str("</ul></section>");
}

fn archive_options(output: &mut String, after: u8) {
    let _ = write!(
        output,
        r#"<section aria-label="Archive options" class="flex flex-col gap-2 rounded-lg bg-surface p-4 shadow-1"><div class="flex items-center justify-between gap-4"><div class="min-w-0 flex-1"><div>Archive unused tabs</div><div class="text-xs text-text-faint">Closes tabs you haven't looked at in a while and keeps them here. Pinned tabs, tabs playing sound and scTerra's own pages always stay.</div></div><form action="{CHANGE}" method="get" class="contents"><input type="hidden" name="action" value="after"><select name="days" aria-label="Archive unused tabs" data-submit-on-change class="{}">"#,
        select_class("w-48 shrink-0")
    );
    for days in ARCHIVE_CHOICES {
        let _ = write!(
            output,
            r#"<option value="{days}"{}>{}</option>"#,
            if days == after { " selected" } else { "" },
            choice_label(days)
        );
    }
    output.push_str("</select></form></div></section>");
}

fn snoozed_section(output: &mut String, snoozed: &[&SnoozedTab], zone: &TimeZone) {
    if snoozed.is_empty() {
        return;
    }
    let _ = write!(
        output,
        r#"<section aria-label="Snoozed tabs" class="flex flex-col gap-1"><h2 class="{SECTION_HEADING}">Snoozed tabs</h2><ul>"#
    );
    for tab in snoozed {
        let name = if tab.title.is_empty() {
            host_of(&tab.url)
        } else {
            tab.title.clone()
        };
        let when = match &tab.wake_host {
            Some(host) => format!("Back when you open {host}"),
            None => format!("Back {}", wake_label(tab.wake_at, zone)),
        };
        let into = tab
            .group
            .as_deref()
            .map_or_else(String::new, |group| format!(" · into {group}"));
        let wake = href(&[("action", "wake"), ("id", &tab.id)]);
        let _ = write!(
            output,
            r#"<li class="{ROW}">{icon}<button type="button" class="{ROW_TITLE}" title="{url}"{wake}>{name}</button><span class="shrink-0 text-xs text-text-faint">{when}{into}</span><button type="button" class="{now}"{wake}>Open now</button>{forget}</li>"#,
            icon = icon("alarm-clock", 14, 1.75, "shrink-0 text-text-muted"),
            url = escape(&tab.url),
            name = escape(&name),
            when = escape(&when),
            into = escape(&into),
            now = button_class(Variant::Ghost, Size::Md, HOVER_ONLY),
            forget = icon_button(
                &format!("Forget {name}"),
                None,
                true,
                HOVER_ONLY,
                &href(&[("action", "forget"), ("id", &tab.id)]),
                &icon("x", 12, 2.0, ""),
            ),
        );
    }
    output.push_str("</ul></section>");
}

fn reopen_button(params: &[(&str, &str)]) -> String {
    format!(
        r#"<button type="button" class="{}"{}>{}Reopen</button>"#,
        button_class(Variant::Ghost, Size::Md, HOVER_ONLY),
        href(params),
        icon("rotate-ccw", 12, 1.75, "")
    )
}

fn closed_groups_section(output: &mut String, groups: &[ClosedGroup], zone: &TimeZone) {
    if groups.is_empty() {
        return;
    }
    let _ = write!(
        output,
        r#"<section aria-label="Closed tab groups" class="flex flex-col gap-1"><h2 class="{SECTION_HEADING}">Closed tab groups</h2><ul>"#
    );
    for group in groups {
        let titles = group
            .tabs
            .iter()
            .map(|tab| {
                if tab.title.is_empty() {
                    tab.url.as_str()
                } else {
                    tab.title.as_str()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let reopen = [("action", "group-reopen"), ("id", group.id.as_str())];
        let _ = write!(
            output,
            r#"<li class="{ROW}">{icon}<button type="button" class="{ROW_TITLE}" title="{titles}"{open}>{name}</button><span class="shrink-0 text-xs text-text-faint">{count} {noun} · {date}</span>{reopen}{forget}</li>"#,
            icon = icon("layers", 14, 1.75, "shrink-0 text-text-muted"),
            titles = escape(&titles),
            open = href(&reopen),
            name = escape(&group.name),
            count = group.tabs.len(),
            noun = if group.tabs.len() == 1 { "tab" } else { "tabs" },
            date = short_date(group.closed_at, zone),
            reopen = reopen_button(&reopen),
            forget = icon_button(
                "Forget this group",
                None,
                true,
                HOVER_ONLY,
                &href(&[("action", "group-forget"), ("id", &group.id)]),
                &icon("x", 12, 2.0, ""),
            ),
        );
    }
    output.push_str("</ul></section>");
}

/// The page under its heading.
pub fn render(view: &ArchiveView, zone: &TimeZone) -> String {
    // Tabs are archived in the background, so it looks again when the page comes back into view.
    let mut output = String::from(REFRESH_ON_SHOW);
    saved_tab_sets(&mut output, view);
    archive_options(&mut output, view.archive_after_days);
    snoozed_section(&mut output, view.snoozed, zone);
    closed_groups_section(&mut output, view.closed_groups, zone);
    if view.archived.is_empty() {
        output.push_str(&empty_state(
            "archive",
            "Nothing archived yet",
            "Right-click a tab and pick Archive tab, or choose above when unused tabs archive themselves.",
            false,
        ));
        return output;
    }
    let _ = write!(
        output,
        r#"<div class="flex gap-2"><form action="{PAGE}" method="get" role="search" class="flex flex-1"><input name="q" aria-label="Search archived tabs" placeholder="Search archived tabs" spellcheck="false" autocomplete="off" class="{input}" value="{value}" data-search="{PAGE}"></form>{clear}</div>"#,
        input = input_class("flex-1"),
        value = escape(view.query),
        clear = confirm_button(
            "Clear all",
            "Clear the archive?",
            &change_url(&[("action", "clear")]),
            false,
            ""
        ),
    );
    let needle = view.query.trim().to_lowercase();
    let mut days: Vec<(String, Vec<&ArchivedTab>)> = Vec::new();
    for tab in view.archived.iter().filter(|tab| {
        needle.is_empty()
            || format!("{} {}", tab.title, tab.url)
                .to_lowercase()
                .contains(&needle)
    }) {
        let day = day_label(u64::try_from(tab.archived_at).unwrap_or_default(), zone);
        match days.last_mut() {
            Some((label, tabs)) if *label == day => tabs.push(tab),
            _ => days.push((day, vec![tab])),
        }
    }
    if days.is_empty() {
        output.push_str(&no_matches());
        return output;
    }
    for (day, tabs) in days {
        let _ = write!(
            output,
            r#"<section aria-label="{day}" class="flex flex-col gap-1"><h2 class="{SECTION_HEADING}">{day}</h2><ul>"#,
            day = escape(&day)
        );
        for tab in tabs {
            let restore = [("action", "restore"), ("id", tab.id.as_str())];
            let _ = write!(
                output,
                r#"<li class="{ROW}"><button type="button" class="{ROW_TITLE}"{open}>{title}</button><span class="min-w-0 max-w-60 truncate text-xs text-text-faint">{host}</span>{reopen}{remove}</li>"#,
                open = href(&restore),
                title = escape(if tab.title.is_empty() {
                    &tab.url
                } else {
                    &tab.title
                }),
                host = escape(&host_of(&tab.url)),
                reopen = reopen_button(&restore),
                remove = icon_button(
                    "Remove from archive",
                    None,
                    true,
                    HOVER_ONLY,
                    &href(&[("action", "remove"), ("id", &tab.id)]),
                    &icon("x", 12, 2.0, ""),
                ),
            );
        }
        output.push_str("</ul></section>");
    }
    output
}

/// A tab the idle check looks at.
#[derive(Clone, Copy, Debug)]
pub struct IdleCandidate<'a> {
    pub url: &'a str,
    pub pinned: bool,
    pub active: bool,
    pub in_split: bool,
    /// Playing sound now.
    pub audible: bool,
    /// Has the developer tools open.
    pub dev_tools: bool,
    pub last_active_at: i64,
}

/// Which tabs go to the archive after `days` unused, as the original's `archiveIdle`: never the
/// shown or split tabs, pinned ones, ones playing sound or with the developer tools open, or
/// anything but web and file pages, and never the last tab. The original also spares a popup and
/// the tab that opened it; the Rust browser opens popups as tabs of their own, so there are none.
pub fn idle_tabs(tabs: &[IdleCandidate], days: u8, now: i64) -> Vec<usize> {
    if days == 0 {
        return Vec::new();
    }
    let max_idle = i64::from(days) * 86_400_000;
    let mut left = tabs.len();
    let mut chosen = Vec::new();
    for (index, tab) in tabs.iter().enumerate() {
        if left <= 1 {
            break;
        }
        let page =
            Url::parse(tab.url).is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "file"));
        if tab.active
            || tab.in_split
            || tab.pinned
            || tab.audible
            || now - tab.last_active_at < max_idle
            || !page
            || tab.dev_tools
        {
            continue;
        }
        chosen.push(index);
        left -= 1;
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::ClosedGroupTab;

    const EVENING: i64 = 1_796_339_340_000;
    const DAY: i64 = 86_400_000;

    fn archived(id: &str, title: &str, url: &str, at: i64) -> ArchivedTab {
        ArchivedTab {
            id: id.into(),
            url: url.into(),
            title: title.into(),
            container: None,
            archived_at: at,
            last_active_at: at,
            by_hand: true,
        }
    }

    fn set(id: &str, name: &str, tabs: usize) -> ClosedGroup {
        ClosedGroup {
            id: id.into(),
            name: name.into(),
            closed_at: EVENING,
            tabs: (0..tabs)
                .map(|index| ClosedGroupTab {
                    url: format!("https://example.com/{index}"),
                    title: String::new(),
                    container: None,
                })
                .collect(),
            split: None,
        }
    }

    fn view<'a>() -> ArchiveView<'a> {
        ArchiveView {
            archived: &[],
            snoozed: &[],
            closed_groups: &[],
            tab_sets: &[],
            routines: &[],
            workspaces: &[],
            archive_after_days: 0,
            query: "",
            editing: None,
        }
    }

    #[test]
    fn labels_read_as_the_original_wrote_them() {
        assert_eq!(choice_label(0), "Never");
        assert_eq!(choice_label(1), "After a day unused");
        assert_eq!(choice_label(14), "After 14 days unused");
        assert_eq!(host_of("https://www.example.com/a"), "example.com");
        assert_eq!(host_of("file:///tmp/a.html"), "file:///tmp/a.html");
        assert_eq!(wake_label(EVENING, &TimeZone::UTC), "Thu, Dec 3, 11:09 PM");
        let every = routine_from("s", &[0, 1, 2, 3, 4, 5, 6], "09:00", None, None).unwrap();
        assert_eq!(
            routine_line(&every, Some("Work")),
            "Opens every day at 09:00 in Work"
        );
        let weekdays = routine_from("s", &[5, 1, 2, 3, 4, 9], "07:30", Some(""), None).unwrap();
        assert_eq!(weekdays.days, [1, 2, 3, 4, 5]);
        assert_eq!(weekdays.workspace, None);
        assert_eq!(routine_line(&weekdays, None), "Opens Mon–Fri at 07:30");
        assert!(routine_from("s", &[], "09:00", None, None).is_none());
        assert!(routine_from("s", &[1], "9:00", None, None).is_none());
    }

    #[test]
    fn empty_archive_offers_sets_and_the_setting() {
        let html = render(&view(), &TimeZone::UTC);
        assert!(html.contains(r#"placeholder="Save the open tabs as…""#));
        assert!(html.contains(r#"<option value="0" selected>Never</option>"#));
        assert!(html.contains(r#"<option value="30">After 30 days unused</option>"#));
        assert!(html.contains("Nothing archived yet"));
        assert!(!html.contains("Search archived tabs"));
        assert!(!html.contains("Snoozed tabs") && !html.contains("Closed tab groups"));
    }

    #[test]
    fn sets_show_their_timetable_and_editor() {
        let sets = [set("a", "Morning", 3), set("b", "Solo", 1)];
        let routines = [routine_from("a", &[6, 0], "08:15", Some("2"), None).unwrap()];
        let workspaces = [
            ("1".to_owned(), "Personal".to_owned()),
            ("2".to_owned(), "Work".to_owned()),
        ];
        let html = render(
            &ArchiveView {
                tab_sets: &sets,
                routines: &routines,
                workspaces: &workspaces,
                editing: Some("a"),
                ..view()
            },
            &TimeZone::UTC,
        );
        assert!(html.contains(">Opens weekends at 08:15 in Work</span>"));
        assert!(html.contains(">3 tabs</span>") && html.contains(">1 tab</span>"));
        assert!(html.contains(r#"aria-label="Change when Morning opens""#));
        assert!(html.contains(r#"aria-label="Set a timetable for Solo""#));
        assert!(html.contains(r#"value="6" aria-label="Saturday" class="peer sr-only" checked"#));
        assert!(html.contains(r#"value="1" aria-label="Monday" class="peer sr-only">"#));
        assert!(html.contains(r#"<option value="2" selected>Work</option>"#));
        assert!(html.contains(">Stop opening it</button>"));
        assert!(html.contains(r#"data-href="sc://archive/change?action=open-set&amp;id=a""#));
    }

    #[test]
    fn archived_tabs_group_by_day_and_filter() {
        let tabs = [
            archived("1", "Recipe", "https://www.food.test/r", EVENING),
            archived("2", "", "https://news.test/", EVENING - DAY),
        ];
        let html = render(
            &ArchiveView {
                archived: &tabs,
                ..view()
            },
            &TimeZone::UTC,
        );
        assert!(html.contains(r#"data-confirm="Clear the archive?""#));
        assert!(
            html.contains(">Thursday, December 3, 2026</h2>")
                && html.contains(">Wednesday, December 2, 2026</h2>")
        );
        assert!(html.contains(">food.test</span>"));
        assert!(html.contains(">https://news.test/</button>"));
        assert!(html.contains(r#"data-href="sc://archive/change?action=restore&amp;id=1""#));
        let found = render(
            &ArchiveView {
                archived: &tabs,
                query: "recipe",
                ..view()
            },
            &TimeZone::UTC,
        );
        assert!(found.contains(">Recipe</button>") && !found.contains("news.test"));
        assert!(
            render(
                &ArchiveView {
                    archived: &tabs,
                    query: "zzz",
                    ..view()
                },
                &TimeZone::UTC
            )
            .contains("Nothing matches that search")
        );
    }

    #[test]
    fn idle_tabs_spare_the_shown_pinned_and_last() {
        let old = EVENING - 3 * DAY;
        let tab = |url, last_active_at| IdleCandidate {
            url,
            pinned: false,
            active: false,
            in_split: false,
            audible: false,
            dev_tools: false,
            last_active_at,
        };
        let tabs = [
            tab("https://a.test/", old),
            IdleCandidate {
                active: true,
                ..tab("https://b.test/", old)
            },
            IdleCandidate {
                pinned: true,
                ..tab("https://c.test/", old)
            },
            tab("sc://settings/", old),
            tab("https://d.test/", EVENING - DAY / 2),
            tab("file:///tmp/e.html", old),
            IdleCandidate {
                audible: true,
                ..tab("https://f.test/", old)
            },
            IdleCandidate {
                dev_tools: true,
                ..tab("https://g.test/", old)
            },
        ];
        assert_eq!(idle_tabs(&tabs, 1, EVENING), [0, 5]);
        assert!(idle_tabs(&tabs, 0, EVENING).is_empty());
        assert!(idle_tabs(&tabs, 7, EVENING).is_empty());
        assert!(idle_tabs(&[tab("https://a.test/", old)], 1, EVENING).is_empty());
    }
}
