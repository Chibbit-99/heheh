//! Presentation model for `SiteControls.tsx` (`320px` site-controls popup).

use crate::page_tools::qr::{QrLevel, encode_qr, qr_path};
use crate::privacy::site_content::site_block_word;
use crate::site_font::SiteFont;
use crate::tab_tools::overlay::site_controls_height;

pub const SITE_POPUP_WIDTH: i32 = 320;
pub const SITE_POPUP_HEADER: i32 = 58;
pub const SITE_POPUP_ROW: i32 = 44;
pub const SITE_POPUP_BLOCKED_ROW: i32 = 24;
pub const SITE_POPUP_CONTENT_ROW: i32 = 42;
pub const SITE_POPUP_PERMISSION_ROW: i32 = 36;
pub const SITE_POPUP_QR: i32 = 280;
pub const SITE_POPUP_FOOTER: i32 = 48;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteCertificate {
    pub subject: String,
    pub issuer: String,
    pub valid_from_ms: i64,
    pub valid_to_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedHostRow {
    pub host: String,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteContentRowInput {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub blocked: bool,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SitePermissionRowInput {
    pub permission: String,
    pub label: String,
    pub allowed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteWorkspaceOption {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForgetRule {
    Keep,
    Quit,
    Tabs,
}

impl ForgetRule {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Quit => "quit",
            Self::Tabs => "tabs",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "keep" => Some(Self::Keep),
            "quit" => Some(Self::Quit),
            "tabs" => Some(Self::Tabs),
            _ => None,
        }
    }

    pub const fn hint(self) -> &'static str {
        match self {
            Self::Tabs => "Signs you out when its last tab closes",
            Self::Quit => "Signs you out each time scTerra closes",
            Self::Keep => "Stays signed in",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteControlsInput {
    pub site: String,
    pub url: String,
    pub secure: bool,
    pub certificate: Option<SiteCertificate>,
    pub qr_open: bool,
    /// `None` when tracking protection is turned off globally in Settings.
    pub tracking: Option<bool>,
    pub blocked: usize,
    pub blocked_open: bool,
    pub blocked_hosts: Vec<BlockedHostRow>,
    pub ai: bool,
    pub forget_on_close: bool,
    pub forget_on_tabs_close: bool,
    pub zoom_percent: u16,
    pub font: SiteFont,
    pub workspace: Option<String>,
    pub workspaces: Vec<SiteWorkspaceOption>,
    pub content_open: bool,
    pub content: Vec<SiteContentRowInput>,
    pub permissions: Vec<SitePermissionRowInput>,
    pub cookies: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QrGraphic {
    Svg {
        aria_label: String,
        view_box_size: usize,
        path: String,
    },
    TooLong(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrPanelView {
    pub graphic: QrGraphic,
    pub shown_url: String,
    pub full_url: String,
    pub copy_label: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteContentRowView {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub danger_hint: bool,
    pub switch_label: Option<String>,
    pub checked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SitePermissionRowView {
    pub permission: String,
    pub label: String,
    pub status_suffix: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteControlsView {
    pub dialog_label: String,
    pub width: i32,
    pub height: i32,
    pub site: String,
    pub secure: bool,
    pub connection_text: String,
    pub connection_tooltip: Option<String>,
    pub qr_button_label: &'static str,
    pub qr_button_title: Option<&'static str>,
    pub qr: Option<QrPanelView>,
    pub tracking_caption: String,
    pub tracking_expandable: bool,
    pub tracking_switch_checked: Option<bool>,
    pub blocked_hosts: Vec<BlockedHostRow>,
    pub ai_checked: bool,
    pub ai_hint: &'static str,
    pub forget_rule: ForgetRule,
    pub forget_hint: &'static str,
    pub zoom_label: String,
    pub font: SiteFont,
    pub font_options: [(&'static str, &'static str); 4],
    pub workspace_select: Option<(Option<String>, &'static str, Vec<SiteWorkspaceOption>)>,
    pub content_open: bool,
    pub content_summary: Option<String>,
    pub content_rows: Vec<SiteContentRowView>,
    pub permissions: Vec<SitePermissionRowView>,
    pub forget_now_badge: Option<String>,
    pub forget_now_tooltip: Option<String>,
}

pub fn format_certificate_day(unix_ms: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let Ok(ts) = jiff::Timestamp::from_millisecond(unix_ms) else {
        return String::new();
    };
    let date = ts.to_zoned(jiff::tz::TimeZone::UTC).date();
    let month = MONTHS[usize::from((date.month() - 1) as u8)];
    format!("{} {} {}", date.day(), month, date.year())
}

fn strip_web_prefix(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    rest.strip_prefix("www.").unwrap_or(rest)
}

pub fn qr_panel_view(url: &str, copied: bool) -> QrPanelView {
    let graphic = match encode_qr(url, QrLevel::M) {
        Some(code) => QrGraphic::Svg {
            aria_label: format!("QR code for {url}"),
            view_box_size: code.size + 8,
            path: qr_path(&code, 4),
        },
        None => QrGraphic::TooLong("This address is too long for a QR code."),
    };
    QrPanelView {
        graphic,
        shown_url: strip_web_prefix(url).into(),
        full_url: url.into(),
        copy_label: if copied { "Copied" } else { "Copy link" },
    }
}

pub fn site_controls_view(input: &SiteControlsInput, qr_copied: bool) -> SiteControlsView {
    let blocked_hosts_count = input
        .blocked_open
        .then_some(input.blocked_hosts.len() as i32);
    let content_dims = (!input.content.is_empty())
        .then_some((input.content.len() as i32, input.content_open));
    let height = site_controls_height(
        input.permissions.len() as i32,
        blocked_hosts_count,
        input.qr_open,
        input.workspaces.len() as i32,
        content_dims,
    );

    let (connection_text, connection_tooltip) = if input.secure {
        if let Some(cert) = &input.certificate {
            let from = format_certificate_day(cert.valid_from_ms);
            let to = format_certificate_day(cert.valid_to_ms);
            (
                format!("Secure · {}, until {to}", cert.issuer),
                Some(format!(
                    "Certificate for {}\nIssued by {}\nValid {from} to {to}",
                    cert.subject, cert.issuer
                )),
            )
        } else {
            ("Secure connection".into(), None)
        }
    } else {
        (
            "Not secure".into(),
            Some("Others on the network can see this page and what you type in it.".into()),
        )
    };

    let (qr_button_label, qr_button_title) = if input.qr_open {
        ("Back to the site’s controls", None)
    } else {
        (
            "QR code for this page",
            Some("QR code, to open this page on a phone"),
        )
    };

    let tracking_expandable = input.tracking == Some(true) && input.blocked > 0;
    let tracking_caption = match input.tracking {
        None => "Off everywhere, in Settings".into(),
        Some(true) if input.blocked > 0 => format!("{} blocked on this page", input.blocked),
        Some(true) => "Nothing blocked on this page".into(),
        Some(false) => "Off for this site".into(),
    };

    let forget_rule = if input.forget_on_tabs_close {
        ForgetRule::Tabs
    } else if input.forget_on_close {
        ForgetRule::Quit
    } else {
        ForgetRule::Keep
    };

    let workspace_select = (input.workspaces.len() > 1).then(|| {
        let hint = if input.workspace.as_deref().is_some_and(|w| !w.is_empty()) {
            "Links and addresses for it go there"
        } else {
            "Whichever workspace you’re in"
        };
        (
            input.workspace.clone(),
            hint,
            input.workspaces.clone(),
        )
    });

    let notable_blocked = |row: &SiteContentRowInput| {
        row.blocked && !row.locked && row.id != "autoplay" && row.id != "dark"
    };
    let content_summary = (!input.content_open).then(|| {
        let words: Vec<String> = input
            .content
            .iter()
            .filter(|row| notable_blocked(row))
            .map(|row| site_block_word(&row.label))
            .collect();
        (!words.is_empty()).then(|| format!("{} blocked", words.join(", ")))
    })
    .flatten();

    let content_rows = if input.content_open {
        input
            .content
            .iter()
            .map(|row| SiteContentRowView {
                id: row.id.clone(),
                label: row.label.clone(),
                hint: row.hint.clone(),
                danger_hint: notable_blocked(row),
                switch_label: (!row.locked).then(|| format!("{} on {}", row.label, input.site)),
                checked: !row.blocked,
            })
            .collect()
    } else {
        Vec::new()
    };

    let permissions = input
        .permissions
        .iter()
        .map(|item| SitePermissionRowView {
            permission: item.permission.clone(),
            label: item.label.clone(),
            status_suffix: if item.allowed {
                " · allowed"
            } else {
                " · blocked"
            },
        })
        .collect();

    let (forget_now_badge, forget_now_tooltip) = match input.cookies.filter(|&count| count > 0) {
        Some(count) => {
            let noun = if count == 1 { "cookie" } else { "cookies" };
            (
                Some(format!("{count} {noun}")),
                Some(format!(
                    "{} keeps {count} {noun}, besides its storage and cache",
                    input.site
                )),
            )
        }
        None => (None, None),
    };

    SiteControlsView {
        dialog_label: format!("Controls for {}", input.site),
        width: SITE_POPUP_WIDTH,
        height,
        site: input.site.clone(),
        secure: input.secure,
        connection_text,
        connection_tooltip,
        qr_button_label,
        qr_button_title,
        qr: input.qr_open.then(|| qr_panel_view(&input.url, qr_copied)),
        tracking_caption,
        tracking_expandable,
        tracking_switch_checked: input.tracking,
        blocked_hosts: if input.blocked_open {
            input.blocked_hosts.clone()
        } else {
            Vec::new()
        },
        ai_checked: input.ai,
        ai_hint: if input.ai {
            "Pages can be sent when you ask"
        } else {
            "Never sent to AI"
        },
        forget_rule,
        forget_hint: forget_rule.hint(),
        zoom_label: format!("{}%", input.zoom_percent),
        font: input.font,
        font_options: [
            ("default", "Site’s own"),
            ("sans", "Sans"),
            ("serif", "Serif"),
            ("mono", "Mono"),
        ],
        workspace_select,
        content_open: input.content_open,
        content_summary,
        content_rows,
        permissions,
        forget_now_badge,
        forget_now_tooltip,
    }
}
