use jiff::tz::TimeZone;
use url::Url;

use crate::recap::{
    MAX_RECAP_PAGES, RecapRange, RecapReadingItem, RecapSpan, RecapVisit, recap_prompt_in,
    recap_range_in,
};

fn allowed(address: &str, disabled_hosts: &[String]) -> bool {
    Url::parse(address).is_ok_and(|url| {
        let host = url.host_str().unwrap_or_default();
        let host = match url.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        };
        !disabled_hosts.contains(&host)
    })
}

pub fn prepare_recap<'a>(
    now: i64,
    span: RecapSpan,
    zone: &TimeZone,
    disabled_hosts: &[String],
    history_between: impl FnOnce(RecapRange, usize) -> Vec<RecapVisit<'a>>,
    unread: impl FnOnce() -> Vec<RecapReadingItem<'a>>,
    set_pending_prompt: impl FnOnce(String),
) -> bool {
    let Some(range) = recap_range_in(span, now, zone) else {
        return false;
    };
    let visits: Vec<_> = history_between(range, MAX_RECAP_PAGES * 4)
        .into_iter()
        .filter(|visit| allowed(visit.url, disabled_hosts))
        .collect();
    if visits.is_empty() {
        return false;
    }
    let unread: Vec<_> = unread()
        .into_iter()
        .filter(|item| allowed(item.url, disabled_hosts))
        .collect();
    set_pending_prompt(recap_prompt_in(span, &visits, &unread, zone));
    true
}
