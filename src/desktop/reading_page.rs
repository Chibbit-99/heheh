//! Script-free Reading List fragment and route contract.
//! The desktop must apply its same-origin and user-gesture checks before dispatch.
use scterra::reading_list::ReadingItem;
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
        let mut pairs = route.query_pairs();
        let filter = match pairs.next() {
            None => Self::Unread,
            Some((key, value)) if key == "show" => Self::parse(&value)?,
            _ => return None,
        };
        pairs.next().is_none().then_some(filter)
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
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}
fn web_address(address: &str) -> Option<Url> {
    let url = Url::parse(address).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}
fn action_link(
    out: &mut String,
    kind: ReadingActionKind,
    id: &str,
    filter: ReadingFilter,
    label: &str,
    accessible_name: &str,
) {
    let mut route = Url::parse("sc://reading/change").expect("static Reading List route");
    route.query_pairs_mut().extend_pairs([
        ("action", kind.key()),
        ("id", id),
        ("show", filter.key()),
    ]);
    let _ = write!(
        out,
        "<a href=\"{}\" aria-label=\"{}\">{}</a>",
        escape(route.as_str()),
        escape(accessible_name),
        escape(label)
    );
}

/// Render only markup inside the existing protected internal-page shell.
pub fn render(items: &[ReadingItem], filter: ReadingFilter) -> String {
    if items.is_empty() {
        return "<p>Nothing saved yet. Right-click a page and pick Add to reading list.</p>".into();
    }
    let unread = items.iter().filter(|item| item.read_at.is_none()).count();
    let mut out = String::from("<nav aria-label=\"Reading List filters\">");
    for (choice, label, count) in [
        (ReadingFilter::Unread, "Unread", unread),
        (ReadingFilter::All, "All", items.len()),
    ] {
        let current = if filter == choice {
            " aria-current=\"page\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "<a href=\"{}\"{current}>{label} {count}</a> ",
            view_url(choice)
        );
    }
    out.push_str("</nav>");
    if filter == ReadingFilter::Unread && unread == 0 {
        out.push_str("<p>All read. Nice.</p>");
        return out;
    }
    out.push_str("<ul aria-label=\"Saved pages\">");
    for item in items
        .iter()
        .filter(|item| filter == ReadingFilter::All || item.read_at.is_none())
    {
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
        out.push_str("<li><div>");
        if actionable && address.is_some() {
            action_link(
                &mut out,
                ReadingActionKind::Open,
                &item.id,
                filter,
                title,
                &format!("Open {title}"),
            );
        } else {
            let _ = write!(out, "<span>{}</span>", escape(title));
        }
        let host = address
            .as_ref()
            .and_then(Url::host_str)
            .map(|p| p.strip_prefix("www.").unwrap_or(p))
            .unwrap_or("Unavailable address");
        let status = if read { "Read" } else { "Unread" };
        let _ = write!(out, "<small>{} · {status}</small></div>", escape(host));
        if actionable {
            let (action, label) = if read {
                (ReadingActionKind::MarkUnread, "Mark as unread")
            } else {
                (ReadingActionKind::MarkRead, "Mark as read")
            };
            action_link(&mut out, action, &item.id, filter, label, label);
            action_link(
                &mut out,
                ReadingActionKind::Remove,
                &item.id,
                filter,
                "Remove",
                "Remove from reading list",
            );
        }
        out.push_str("</li>");
    }
    out.push_str("</ul>");
    out
}
