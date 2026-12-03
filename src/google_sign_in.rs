//! Request-header policy for Google sign-in and the Chrome Web Store.
//! Browser request hooks must supply the original runtime user agent and referrer.

use std::sync::LazyLock;
use url::Url;

use crate::navigation::SIGN_IN_HOSTS;

pub fn is_google_sign_in(address: &str) -> bool {
    let test_mode = std::env::var("SCB_E2E").is_ok_and(|value| !value.is_empty());
    let test_host = std::env::var("SCB_SIGN_IN_HOST").ok();
    is_google_sign_in_with_test_host(address, test_mode, test_host.as_deref())
}

/// The original substitutes one hostname when an end-to-end stand-in is configured.
pub fn is_google_sign_in_with_test_host(
    address: &str,
    test_mode: bool,
    test_host: Option<&str>,
) -> bool {
    Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .is_some_and(
            |host| match test_host.filter(|host| test_mode && !host.is_empty()) {
                Some(test_host) => host == test_host,
                None => SIGN_IN_HOSTS.contains(&host.as_str()),
            },
        )
}

fn is_web_store(address: &str) -> bool {
    Url::parse(address)
        .ok()
        .is_some_and(|url| url.host_str() == Some("chromewebstore.google.com"))
}

/// Remove scTerra product tokens while retaining the actual Chromium runtime identity.
pub fn clean_runtime_user_agent(user_agent: &str) -> String {
    static PRODUCT: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)\s(?:scTerra|scDelta|scBrowser|@scbrowser/desktop)/\S+")
            .expect("static user-agent pattern")
    });
    PRODUCT.replace_all(user_agent, "").into_owned()
}

/// Apply the original precedence: privacy signal, sign-in identity, then store brands.
pub fn request_headers(
    mut headers: Vec<(String, String)>,
    address: &str,
    referrer: &str,
    main_frame: bool,
    privacy_signal: bool,
    runtime_user_agent: &str,
    chrome_major: &str,
) -> Vec<(String, String)> {
    fn set(headers: &mut Vec<(String, String)>, name: &str, value: String) {
        headers.retain(|(key, _)| !key.eq_ignore_ascii_case(name));
        headers.push((name.into(), value));
    }
    if privacy_signal
        && Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
    {
        set(&mut headers, "Sec-GPC", "1".into());
    }
    if is_google_sign_in(address) || (!main_frame && is_google_sign_in(referrer)) {
        set(
            &mut headers,
            "User-Agent",
            clean_runtime_user_agent(runtime_user_agent),
        );
    } else if is_web_store(address) || is_web_store(referrer) {
        set(
            &mut headers,
            "sec-ch-ua",
            format!(
                "\"Chromium\";v=\"{chrome_major}\", \"Google Chrome\";v=\"{chrome_major}\", \"Not_A Brand\";v=\"24\""
            ),
        );
    }
    headers
}
