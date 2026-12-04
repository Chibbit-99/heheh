//! sc://reading, as the original's `ReadingPage`, and the routes its actions take.
//! The desktop must apply its same-origin and user-gesture checks before dispatch.
use jiff::{Timestamp, tz::TimeZone};
use scterra::{
    reading_list::{ReadingItem, is_half_read, minutes_left, pick_for_minutes},
    web_ui::{
        REFRESH_ON_SHOW, Size, Variant, button_class, cx, empty_state, escape, icon, icon_button,
    },
};
use std::fmt::Write;
use url::Url;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ReadingFilter {
    #[default]
    Unread,
    All,
}

impl ReadingFilter {
    pub fn from_view(route: &Url) -> Option<Self> {
        if !reading_route(route, "/") {
            return None;
        }
        let (mut filter, mut minutes) = (None, None);
        for (key, value) in route.query_pairs() {
            match key.as_ref() {
                "show" if filter.is_none() => filter = Some(Self::parse(&value)?),
                "minutes" if minutes.is_none() => minutes = Some(parse_minutes(&value)?),
                _ => return None,
            }
        }
        Some(filter.unwrap_or_default())
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "unread" => Some(Self::Unread),
            "all" => Some(Self::All),
            _ => None,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Unread => "unread",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingActionKind {
    Open,
    MarkRead,
    MarkUnread,
    Remove,
}

impl ReadingActionKind {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "open" => Some(Self::Open),
            "mark-read" => Some(Self::MarkRead),
            "mark-unread" => Some(Self::MarkUnread),
            "remove" => Some(Self::Remove),
            _ => None,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::MarkRead => "mark-read",
            Self::MarkUnread => "mark-unread",
            Self::Remove => "remove",
        }
    }
}
#[derive(Debug, Eq, PartialEq)]
pub struct ReadingAction {
    pub kind: ReadingActionKind,
    pub id: String,
    pub filter: ReadingFilter,
}

fn reading_route(route: &Url, path: &str) -> bool {
    route.scheme() == "sc"
        && route.host_str() == Some("reading")
        && route.path() == path
        && route.username().is_empty()
        && route.password().is_none()
        && route.port().is_none()
        && route.fragment().is_none()
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

/// Resolve the opaque ID in the relevant non-private profile, then validate its saved URL afresh.
pub fn parse_action(route: &Url) -> Option<ReadingAction> {
    if !reading_route(route, "/change") {
        return None;
    }
    let (mut kind, mut id, mut filter) = (None, None, None);
    for (key, value) in route.query_pairs() {
        match key.as_ref() {
            "action" if kind.is_none() => kind = Some(ReadingActionKind::parse(&value)?),
            "id" if id.is_none() && valid_id(&value) => id = Some(value.into_owned()),
            "show" if filter.is_none() => filter = Some(ReadingFilter::parse(&value)?),
            _ => return None,
        }
    }
    Some(ReadingAction {
        kind: kind?,
        id: id?,
        filter: filter?,
    })
}
pub fn view_url(filter: ReadingFilter) -> &'static str {
    match filter {
        ReadingFilter::Unread => "sc://reading/",
        ReadingFilter::All => "sc://reading/?show=all",
    }
}
fn web_address(address: &str) -> Option<Url> {
    let url = Url::parse(address).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}
/// The times the original's "Read something in" offered, in minutes.
pub const QUICK_MINUTES: [u8; 4] = [5, 10, 15, 30];
const DEFAULT_QUICK_MINUTES: u8 = 10;

fn parse_minutes(value: &str) -> Option<u8> {
    value
        .parse()
        .ok()
        .filter(|minutes| QUICK_MINUTES.contains(minutes))
}

/// The time picked for "Read something in", from the page's address.
pub fn quick_minutes(route: &Url) -> u8 {
    route
        .query_pairs()
        .find(|(key, _)| key == "minutes")
        .and_then(|(_, value)| parse_minutes(&value))
        .unwrap_or(DEFAULT_QUICK_MINUTES)
}

fn action_url(kind: ReadingActionKind, id: &str, filter: ReadingFilter) -> String {
    let mut route = Url::parse("sc://reading/change").expect("static Reading List route");
    route.query_pairs_mut().extend_pairs([
        ("action", kind.key()),
        ("id", id),
        ("show", filter.key()),
    ]);
    route.into()
}

fn data_href(url: &str) -> String {
    format!(r#" data-href="{}""#, escape(url))
}

/// "Dec 3", as the original wrote when a page was saved.
fn saved_label(ms: i64, zone: &TimeZone) -> String {
    Timestamp::from_millisecond(ms)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(zone.clone())
        .strftime("%b %-d")
        .to_string()
}

/// A count of minutes as JavaScript wrote it: "3", "2.5".
fn minutes_text(minutes: f64) -> String {
    if minutes.fract() == 0.0 {
        format!("{minutes:.0}")
    } else {
        minutes.to_string()
    }
}

/// The line under a saved page's title.
pub fn detail_line(item: &ReadingItem, zone: &TimeZone) -> String {
    let host = web_address(&item.url)
        .as_ref()
        .and_then(Url::host_str)
        .map(|host| host.strip_prefix("www.").unwrap_or(host).to_owned())
        // Not the address itself: it may hold a password or a private file path.
        .unwrap_or_else(|| "Unavailable address".to_owned());
    let progress = if is_half_read(item) {
        let percent = (item.progress.unwrap_or_default() * 100.0).round();
        let left = minutes_left(item)
            .map(|left| format!(", about {} min left", minutes_text(left)))
            .unwrap_or_default();
        format!(" · {percent:.0}% read{left}")
    } else {
        item.minutes
            .map(|minutes| format!(" · {} min read", minutes_text(minutes)))
            .unwrap_or_default()
    };
    format!(
        "{host}{progress} · Saved {}",
        saved_label(item.added_at, zone)
    )
}

fn quick_read(out: &mut String, items: &[ReadingItem], filter: ReadingFilter, minutes: u8) {
    let timed = items
        .iter()
        .any(|item| (item.read_at.is_none() || is_half_read(item)) && item.minutes.is_some());
    if !timed {
        return;
    }
    let pick = pick_for_minutes(items, f64::from(minutes)).filter(|item| valid_id(&item.id));
    let (title, href) = pick.map_or_else(
        || (String::new(), String::new()),
        |pick| {
            let length = if is_half_read(pick) {
                format!(
                    "{} min left",
                    minutes_left(pick).map(minutes_text).unwrap_or_default()
                )
            } else {
                format!("{} min", pick.minutes.map(minutes_text).unwrap_or_default())
            };
            let name = if pick.title.is_empty() {
                &pick.url
            } else {
                &pick.title
            };
            (
                format!(r#" title="{}""#, escape(&format!("{name}, {length}"))),
                data_href(&action_url(ReadingActionKind::Open, &pick.id, filter)),
            )
        },
    );
    let _ = write!(
        out,
        r#"<form action="sc://reading/" method="get" class="flex h-7 items-center overflow-hidden rounded-md border border-border"><input type="hidden" name="show" value="{show}"><button type="button"{title}{href}{disabled} class="flex h-full items-center gap-1 px-2 text-text-muted hover:bg-surface-hover hover:text-text disabled:opacity-50">{clock}Read something in</button><select name="minutes" aria-label="Minutes to read" data-submit-on-change class="h-full border-l border-border bg-transparent px-1 text-text outline-none">"#,
        show = filter.key(),
        disabled = if pick.is_none() { " disabled" } else { "" },
        clock = icon("clock", 11, 1.75, ""),
    );
    for choice in QUICK_MINUTES {
        let _ = write!(
            out,
            r#"<option value="{choice}"{}>{choice} min</option>"#,
            if choice == minutes { " selected" } else { "" }
        );
    }
    out.push_str("</select></form>");
}

fn row(out: &mut String, item: &ReadingItem, filter: ReadingFilter, zone: &TimeZone) {
    let read = item.read_at.is_some();
    let address = web_address(&item.url);
    let title = if !item.title.trim().is_empty() {
        item.title.as_str()
    } else if address.is_some() {
        item.url.as_str()
    } else {
        "Unavailable page"
    };
    let actionable = valid_id(&item.id);
    let title_class = cx(&[
        "block max-w-full truncate text-left font-medium",
        if read { "text-text-muted" } else { "" },
    ]);
    out.push_str(r#"<li class="relative flex flex-col gap-2 overflow-hidden rounded-lg bg-surface p-3 shadow-1"><div class="flex items-center gap-3"><div class="min-w-0 flex-1">"#);
    if actionable && address.is_some() {
        let _ = write!(
            out,
            r#"<button type="button" class="{title_class}"{}>{}</button>"#,
            data_href(&action_url(ReadingActionKind::Open, &item.id, filter)),
            escape(title)
        );
    } else {
        let _ = write!(
            out,
            r#"<span class="{title_class}">{}</span>"#,
            escape(title)
        );
    }
    let _ = write!(
        out,
        r#"<div class="truncate text-xs text-text-faint">{}</div></div>"#,
        escape(&detail_line(item, zone))
    );
    let summary_id = format!("summary-{}", item.id);
    let summary = item
        .summary
        .as_deref()
        .filter(|summary| !summary.trim().is_empty());
    if summary.is_some() {
        let _ = write!(
            out,
            r#"<button type="button" aria-expanded="false" data-toggle="{}" data-open-label="Hide summary" class="{}">Summary</button>"#,
            escape(&summary_id),
            button_class(Variant::Ghost, Size::Md, "")
        );
    }
    if actionable {
        let (kind, label) = if read {
            (ReadingActionKind::MarkUnread, "Mark as unread")
        } else {
            (ReadingActionKind::MarkRead, "Mark as read")
        };
        out.push_str(&icon_button(
            label,
            None,
            true,
            "",
            &format!(
                r#" aria-pressed="{read}"{}"#,
                data_href(&action_url(kind, &item.id, filter))
            ),
            &icon("check", 12, 2.0, if read { "text-accent" } else { "" }),
        ));
        out.push_str(&icon_button(
            "Remove from reading list",
            None,
            true,
            "",
            &data_href(&action_url(ReadingActionKind::Remove, &item.id, filter)),
            &icon("x", 12, 2.0, ""),
        ));
    }
    out.push_str("</div>");
    if let Some(summary) = summary {
        let _ = write!(
            out,
            r#"<div id="{}" hidden class="flex flex-col gap-2 rounded-md border border-border px-3 py-2 text-sm">"#,
            escape(&summary_id)
        );
        for paragraph in summary.split("\n\n").filter(|part| !part.trim().is_empty()) {
            let _ = write!(
                out,
                r#"<p class="whitespace-pre-line">{}</p>"#,
                escape(paragraph.trim())
            );
        }
        out.push_str("</div>");
    }
    if is_half_read(item) {
        let fraction = item.progress.unwrap_or_default();
        let _ = write!(
            out,
            r#"<div role="progressbar" aria-label="Read so far" aria-valuenow="{:.0}" aria-valuemin="0" aria-valuemax="100" class="absolute inset-x-0 bottom-0 h-0.5 bg-surface-active"><div class="h-full bg-accent" style="width: {}%"></div></div>"#,
            (fraction * 100.0).round(),
            fraction * 100.0
        );
    }
    out.push_str("</li>");
}

/// The page under its heading, as the original's `ReadingPage`. Summarise and the digest join it
/// once the assistant is part of the Rust browser.
pub fn render(
    items: &[ReadingItem],
    filter: ReadingFilter,
    minutes: u8,
    zone: &TimeZone,
) -> String {
    // Pages are added from other tabs, so it looks again when the page comes back into view.
    if items.is_empty() {
        return format!(
            "{REFRESH_ON_SHOW}{}",
            empty_state(
                "book-marked",
                "Nothing saved yet",
                "Right-click a page and pick Add to reading list.",
                false,
            )
        );
    }
    let unread = items.iter().filter(|item| item.read_at.is_none()).count();
    let mut out = String::from(REFRESH_ON_SHOW);
    out.push_str(
        r#"<div class="flex items-center gap-1.5 text-xs"><div role="group" aria-label="Show" class="flex gap-0.5 rounded-md border border-border bg-surface p-[3px]">"#,
    );
    for (choice, label, count) in [
        (ReadingFilter::Unread, "Unread", unread),
        (ReadingFilter::All, "All", items.len()),
    ] {
        let _ = write!(
            out,
            r#"<button type="button" aria-pressed="{}"{} class="{}">{label} {count}</button>"#,
            filter == choice,
            data_href(view_url(choice)),
            cx(&[
                "flex h-7 items-center rounded-sm px-2.5 font-medium tabular-nums transition-colors",
                if filter == choice {
                    "bg-text text-surface"
                } else {
                    "text-text-muted hover:bg-surface-hover hover:text-text"
                },
            ])
        );
    }
    out.push_str(r#"</div><span class="ml-auto"></span>"#);
    quick_read(&mut out, items, filter, minutes);
    out.push_str("</div>");
    let shown: Vec<&ReadingItem> = items
        .iter()
        .filter(|item| filter == ReadingFilter::All || item.read_at.is_none())
        .collect();
    if shown.is_empty() {
        out.push_str(r#"<p class="text-text-muted">All read. Nice.</p>"#);
    }
    out.push_str(r#"<ul aria-label="Saved pages" class="flex flex-col gap-2">"#);
    for item in shown {
        row(&mut out, item, filter, zone);
    }
    out.push_str("</ul>");
    out
}
