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

/// CEF's renderer callback installs the store's client-hint view before page scripts run.
#[cfg(feature = "desktop")]
pub mod renderer {
    use cef::*;

    const STORE_BRANDS: &str = r#"(() => {
        if (location.hostname !== 'chromewebstore.google.com') return;
        const full = '__SCTERRA_CHROMIUM_VERSION__';
        const major = full.split('.')[0];
        const brands = [
            {brand: 'Chromium', version: major},
            {brand: 'Google Chrome', version: major},
            {brand: 'Not_A Brand', version: '24'}
        ];
        const fullVersionList = brands.map(({brand}) => ({brand, version: brand === 'Not_A Brand' ? '24.0.0.0' : full}));
        const real = navigator.userAgentData;
        const data = {
            brands, mobile: false, platform: real?.platform ?? '',
            getHighEntropyValues: async hints => ({...(real ? await real.getHighEntropyValues(hints) : {}), brands, mobile: false, fullVersionList, uaFullVersion: full}),
            toJSON: () => ({brands, mobile: false, platform: real?.platform ?? ''})
        };
        Object.defineProperty(Navigator.prototype, 'userAgentData', {get: () => data, configurable: true});
    })();"#;

    pub fn handler() -> RenderProcessHandler {
        StoreBrands::new()
    }

    wrap_render_process_handler! {
        struct StoreBrands;
        impl RenderProcessHandler {
            fn on_browser_created(&self, browser: Option<&mut Browser>, extra: Option<&mut DictionaryValue>) {
                if let Some(browser) = browser { crate::privacy::notification_renderer::created(browser, extra.as_deref()); }
            }
            fn on_browser_destroyed(&self, browser: Option<&mut Browser>) {
                if let Some(browser) = browser { crate::privacy::notification_renderer::destroyed(browser); }
            }
            fn on_process_message_received(&self, browser: Option<&mut Browser>, _frame: Option<&mut Frame>, source: ProcessId, message: Option<&mut ProcessMessage>) -> i32 {
                match (browser, message) {
                    (Some(browser), Some(message)) => crate::privacy::notification_renderer::update(browser, source, message),
                    _ => 0,
                }
            }
            fn on_context_created(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, context: Option<&mut V8Context>) {
                let Some(context) = context else { return };
                if context.enter() == 0 { return; }
                let mut result = None;
                let mut exception = None;
                let version = format!("{}.{}.{}.{}", sys::CHROME_VERSION_MAJOR, sys::CHROME_VERSION_MINOR, sys::CHROME_VERSION_BUILD, sys::CHROME_VERSION_PATCH);
                let script = STORE_BRANDS.replace("__SCTERRA_CHROMIUM_VERSION__", &version);
                context.eval(Some(&CefString::from(script.as_str())), None, 0, Some(&mut result), Some(&mut exception));
                if let (Some(browser), Some(frame)) = (browser, frame) {
                    crate::privacy::notification_renderer::install(browser, frame, context);
                }
                context.exit();
            }
        }
    }
}
