use std::collections::{BTreeMap, VecDeque};

use super::{
    permissions::web_origin,
    site_content::{MAX_NOTIFICATION_TEXT, MAX_SITE_NOTIFICATIONS, SiteNotification},
    site_tweaks::site_of,
};

const PER_ORIGIN_PER_MINUTE: usize = 10;
const MINUTE_MS: u64 = 60_000;

#[derive(Default)]
pub struct SiteNotifications {
    notifications: VecDeque<SiteNotification>,
    recent: BTreeMap<String, Vec<u64>>,
    next_id: u64,
}

impl SiteNotifications {
    pub fn record(
        &mut self,
        address: &str,
        title: &str,
        body: &str,
        tab_id: Option<u64>,
        hold: bool,
        now_ms: u64,
    ) -> bool {
        let Some((site, origin)) = site_of(address).zip(web_origin(address)) else {
            return false;
        };
        self.recent.retain(|_, times| {
            times.retain(|time| now_ms.saturating_sub(*time) < MINUTE_MS);
            !times.is_empty()
        });
        let times = self.recent.entry(origin.clone()).or_default();
        if times.len() >= PER_ORIGIN_PER_MINUTE {
            return hold;
        }
        times.push(now_ms);
        let title = clipped(title);
        self.next_id += 1;
        self.notifications.push_front(SiteNotification {
            id: self.next_id,
            origin,
            title: if title.is_empty() {
                site.clone()
            } else {
                title
            },
            site,
            body: clipped(body),
            at: now_ms,
            tab_id,
            held: hold,
            read: false,
        });
        self.notifications.truncate(MAX_SITE_NOTIFICATIONS);
        hold
    }

    pub fn all(&self) -> impl Iterator<Item = &SiteNotification> {
        self.notifications.iter()
    }

    pub fn unread(&self) -> usize {
        self.notifications.iter().filter(|one| !one.read).count()
    }

    pub fn mark_read(&mut self) {
        for notification in &mut self.notifications {
            notification.read = true;
        }
    }

    pub fn clear(&mut self) {
        self.notifications.clear();
    }

    pub fn forget_tab(&mut self, tab_id: u64) {
        for notification in &mut self.notifications {
            if notification.tab_id == Some(tab_id) {
                notification.tab_id = None;
            }
        }
    }
}

fn clipped(value: &str) -> String {
    // The original collapses whitespace then slices by UTF-16 code units;
    // keep whole characters so surrogate pairs are never split.
    let collapsed = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut length = 0;
    collapsed
        .chars()
        .take_while(|ch| {
            length += ch.len_utf16();
            length <= MAX_NOTIFICATION_TEXT
        })
        .collect()
}

pub fn notification_label(notification: &SiteNotification, now_ms: u64) -> String {
    let minutes = now_ms
        .saturating_sub(notification.at)
        .saturating_add(MINUTE_MS / 2)
        / MINUTE_MS;
    let when = match minutes {
        0 => "now".into(),
        1..60 => format!("{minutes} min"),
        60..1440 => format!("{} h", (minutes + 30) / 60),
        _ => format!("{} d", (minutes + 720) / 1440),
    };
    let text = if notification.body.is_empty() {
        notification.title.clone()
    } else {
        format!("{}: {}", notification.title, notification.body)
    };
    // The original measures by UTF-16 code units; keep whole characters.
    let short = if text.encode_utf16().count() > 60 {
        let mut length = 0;
        let truncated: String = text
            .chars()
            .take_while(|ch| {
                length += ch.len_utf16();
                length <= 59
            })
            .collect();
        format!("{truncated}…")
    } else {
        text
    };
    let held = if notification.held { ", held" } else { "" };
    format!("{} · {short} ({when}{held})", notification.site)
}

/// Match the original preload's deliberately narrow secure-origin gate.
/// LAN/private HTTP addresses are not secure notification contexts.
pub fn secure_notification_address(address: &str) -> bool {
    url::Url::parse(address).is_ok_and(|url| {
        url.scheme() == "https"
            || (url.scheme() == "http"
                && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
    })
}

/// Only an exact, already-granted secure origin may contribute inbox entries.
/// Frame URLs come from CEF, never from the message payload.
pub fn permitted_notification_source(
    address: &str,
    permissions: &super::permissions::PermissionStore,
) -> bool {
    secure_notification_address(address)
        && web_origin(address)
            .is_some_and(|origin| permissions.get(&origin, "notifications") == Some(true))
}

/// A profile's memory-only inbox. Window-local tab numbers are never used as
/// global identities: entries carry bounded source tokens resolved at activation.
#[derive(Default)]
pub struct NotificationInbox {
    entries: SiteNotifications,
    sources: BTreeMap<u64, (u64, u64)>,
    next_source: u64,
}

impl NotificationInbox {
    pub fn record(
        &mut self,
        target: (u64, u64),
        address: &str,
        title: &str,
        body: &str,
        held: bool,
        now: u64,
    ) {
        let source = self
            .sources
            .iter()
            .find(|(_, source_target)| **source_target == target)
            .map(|(&token, _)| token);
        let source = match source {
            Some(source) => source,
            None => {
                let Some(next) = self.next_source.checked_add(1) else {
                    return;
                };
                self.next_source = next;
                self.sources.insert(next, target);
                next
            }
        };
        self.entries
            .record(address, title, body, Some(source), held, now);
        self.sources
            .retain(|token, _| self.entries.all().any(|entry| entry.tab_id == Some(*token)));
    }

    pub fn all(&self) -> impl Iterator<Item = &SiteNotification> {
        self.entries.all()
    }
    pub fn unread(&self) -> usize {
        self.entries.unread()
    }
    pub fn mark_read(&mut self) {
        self.entries.mark_read();
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.sources.clear();
    }
    pub fn target(&self, notification: u64) -> Option<(u64, u64)> {
        self.entries
            .all()
            .find(|entry| entry.id == notification)?
            .tab_id
            .and_then(|source| self.sources.get(&source).copied())
    }
    pub fn forget_tab(&mut self, window: u64, tab: u64) {
        self.sources.retain(|&source, target| {
            if *target == (window, tab) {
                self.entries.forget_tab(source);
                false
            } else {
                true
            }
        });
    }
    pub fn forget_window(&mut self, window: u64) {
        self.sources.retain(|&source, target| {
            if target.0 == window {
                self.entries.forget_tab(source);
                false
            } else {
                true
            }
        });
    }
}
