//! Pure policy for extending browser-session cookies into saved cookies.
//!
//! Policy only: the desktop does not yet call these helpers from a native
//! cookie-change observer. Conversion tests do not verify browser retention.
//! A native adapter must observe explicit session-cookie writes (including
//! script and HTTP-only cookies) and replace them without undoing a site
//! update or deletion; scanning cookie snapshots is not equivalent.

/// The SameSite values Chromium exposes for cookies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SameSite {
    Unspecified,
    NoRestriction,
    Lax,
    Strict,
}

/// Cookie fields needed to reproduce the original Electron conversion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionCookie {
    pub domain: Option<String>,
    pub name: String,
    pub value: String,
    pub path: Option<String>,
    pub secure: Option<bool>,
    pub http_only: Option<bool>,
    pub host_only: bool,
    pub same_site: Option<SameSite>,
}

/// Persistent replacement passed to the browser cookie store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersistentCookie {
    pub url: String,
    pub name: String,
    pub value: String,
    /// Omitted for host-only cookies so they do not start matching subdomains.
    pub domain: Option<String>,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<SameSite>,
    /// Unix timestamp in seconds.
    pub expiration_date: u64,
}

pub const KEEP_DAYS: u64 = 30;
const SECONDS_PER_DAY: u64 = 86_400;

/// Whether a cookie-change event is eligible for session extension.
pub fn should_extend_session_cookie(
    removed: bool,
    session: bool,
    explicit_change: bool,
    enabled: bool,
) -> bool {
    !removed && session && explicit_change && enabled
}

/// Converts a session cookie to a persistent cookie expiring in 30 days.
pub fn persistent_cookie(cookie: &SessionCookie, now_ms: u64) -> Option<PersistentCookie> {
    let domain = cookie.domain.as_deref()?;
    let host = domain.strip_prefix('.').unwrap_or(domain);
    if host.is_empty() {
        return None;
    }
    let secure = cookie.secure.unwrap_or(false);
    let path = cookie.path.as_deref().unwrap_or("/");
    Some(PersistentCookie {
        url: format!("{}://{host}{path}", if secure { "https" } else { "http" }),
        name: cookie.name.clone(),
        value: cookie.value.clone(),
        domain: (!cookie.host_only).then(|| domain.to_owned()),
        path: path.to_owned(),
        secure,
        http_only: cookie.http_only.unwrap_or(false),
        same_site: cookie
            .same_site
            .filter(|value| *value != SameSite::Unspecified),
        expiration_date: now_ms / 1_000 + KEEP_DAYS * SECONDS_PER_DAY,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_cookie() -> SessionCookie {
        SessionCookie {
            domain: Some("accounts.example.com".into()),
            name: "sid".into(),
            value: "abc".into(),
            path: Some("/".into()),
            secure: Some(true),
            http_only: Some(true),
            host_only: true,
            same_site: Some(SameSite::Lax),
        }
    }

    #[test]
    fn keeps_host_only_cookies_on_their_host() {
        let cookie = persistent_cookie(&base_cookie(), 1_000_000).unwrap();
        assert_eq!(cookie.url, "https://accounts.example.com/");
        assert_eq!(cookie.domain, None);
        assert_eq!(cookie.expiration_date, 1_000 + 30 * 86_400);
        assert_eq!(cookie.same_site, Some(SameSite::Lax));
    }

    #[test]
    fn preserves_domain_cookies_and_omits_unspecified_same_site() {
        let mut source = base_cookie();
        source.domain = Some(".example.com".into());
        source.host_only = false;
        source.secure = Some(false);
        source.same_site = Some(SameSite::Unspecified);
        let cookie = persistent_cookie(&source, 0).unwrap();
        assert_eq!(cookie.url, "http://example.com/");
        assert_eq!(cookie.domain.as_deref(), Some(".example.com"));
        assert_eq!(cookie.same_site, None);
    }

    #[test]
    fn skips_missing_or_empty_domains_and_checks_event_conditions() {
        let mut source = base_cookie();
        source.domain = None;
        assert_eq!(persistent_cookie(&source, 0), None);
        source.domain = Some(String::new());
        assert_eq!(persistent_cookie(&source, 0), None);
        assert!(should_extend_session_cookie(false, true, true, true));
        assert!(!should_extend_session_cookie(true, true, true, true));
        assert!(!should_extend_session_cookie(false, false, true, true));
        assert!(!should_extend_session_cookie(false, true, false, true));
        assert!(!should_extend_session_cookie(false, true, true, false));
    }
}
