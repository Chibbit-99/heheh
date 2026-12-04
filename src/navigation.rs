use std::borrow::Cow;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use url::{Host, Url};

pub const NEW_TAB: &str = "sc://newtab/";
const QUERY: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~')
    .remove(b'!')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b'*');

// Wikipedia is retained as a legacy Rust profile choice alongside the six
// engines from the original browser; saved templates remain valid on upgrade.
pub const SEARCH_ENGINES: [(&str, &str); 7] = [
    ("Google", "https://www.google.com/search?q=%s"),
    ("DuckDuckGo", "https://duckduckgo.com/?q=%s"),
    ("Bing", "https://www.bing.com/search?q=%s"),
    ("Brave Search", "https://search.brave.com/search?q=%s"),
    ("Startpage", "https://www.startpage.com/do/search?q=%s"),
    ("Ecosia", "https://www.ecosia.org/search?q=%s"),
    (
        "Wikipedia",
        "https://en.wikipedia.org/w/index.php?search=%s",
    ),
];

const KEYWORDS: [(&str, &str); 5] = [
    ("yt", "https://www.youtube.com/results?search_query=%s"),
    ("wiki", "https://en.wikipedia.org/w/index.php?search=%s"),
    ("gh", "https://github.com/search?q=%s"),
    ("maps", "https://www.google.com/maps/search/%s"),
    ("ddg", "https://duckduckgo.com/?q=%s"),
];

pub const SIGN_IN_HOSTS: [&str; 2] = ["accounts.google.com", "accounts.youtube.com"];
pub const MAX_SEARCH_KEYWORDS: usize = 40;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct SearchKeyword {
    pub keyword: String,
    pub name: String,
    pub template: String,
}

impl SearchKeyword {
    pub fn valid(&self) -> bool {
        is_keyword_word(&self.keyword)
            && !self.name.trim().is_empty()
            && self.name.encode_utf16().count() <= 60
            && valid_search_template(&self.template)
    }
}

pub fn is_keyword_word(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() <= 20
        && bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
        && !word.rsplit_once('.').is_some_and(|(_, suffix)| {
            suffix.len() >= 2 && suffix.bytes().all(|byte| byte.is_ascii_alphabetic())
        })
}

pub fn valid_search_keywords(keywords: &[SearchKeyword]) -> bool {
    let mut seen = std::collections::HashSet::new();
    keywords.len() <= MAX_SEARCH_KEYWORDS
        && keywords
            .iter()
            .all(|keyword| keyword.valid() && seen.insert(keyword.keyword.to_ascii_lowercase()))
}

pub fn default_search_keywords() -> Vec<SearchKeyword> {
    KEYWORDS
        .into_iter()
        .zip([
            "YouTube",
            "Wikipedia",
            "GitHub",
            "Google Maps",
            "DuckDuckGo",
        ])
        .map(|((keyword, template), name)| SearchKeyword {
            keyword: keyword.into(),
            name: name.into(),
            template: template.into(),
        })
        .collect()
}

pub fn keyword_named<'a>(input: &str, keywords: &'a [SearchKeyword]) -> Option<&'a SearchKeyword> {
    keywords
        .iter()
        .find(|keyword| keyword.keyword.eq_ignore_ascii_case(input.trim()))
}

pub fn keyword_search<'a, 'input>(
    input: &'input str,
    keywords: &'a [SearchKeyword],
) -> Option<(&'a SearchKeyword, &'input str, String)> {
    let (word, rest) = input.trim().split_once(char::is_whitespace)?;
    let query = rest.trim();
    let keyword = keyword_named(word, keywords)?;
    (!query.is_empty()).then(|| (keyword, query, search(&keyword.template, query)))
}

const SHELL_SCHEMES: &[&str] = &[
    "http",
    "https",
    "ws",
    "wss",
    "ftp",
    "ftps",
    "sftp",
    "file",
    "sc",
    "about",
    "view-source",
    "chrome",
    "chrome-extension",
    "chrome-untrusted",
    "devtools",
    "javascript",
    "vbscript",
    "data",
    "blob",
    "filesystem",
    "jar",
    "res",
    "mhtml",
    "shell",
    "hcp",
    "smb",
    "cifs",
    "nfs",
    "afp",
    "dav",
    "ssh",
    "telnet",
    "ms-msdt",
    "ms-search",
    "search-ms",
    "search",
    "ms-officecmd",
    "ms-cxh",
    "ms-cxh-full",
    "ms-excel",
    "ms-word",
    "ms-powerpoint",
];

pub fn app_scheme(address: &str) -> Option<String> {
    let (scheme, _) = address.split_once(':')?;
    if scheme.len() > 40
        || !scheme
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
        || !scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'))
        || address.chars().any(char::is_whitespace)
    {
        return None;
    }
    let scheme = scheme.to_ascii_lowercase();
    (!SHELL_SCHEMES.contains(&scheme.as_str())).then_some(scheme)
}

pub fn is_typed_app_address(input: &str) -> bool {
    app_scheme(input).is_some_and(|scheme| {
        matches!(scheme.as_str(), "mailto" | "tel" | "sms" | "magnet")
            || input[scheme.len()..].starts_with("://")
    })
}

pub fn is_javascript_address(input: &str) -> bool {
    let input = input.trim();
    input
        .get(..11)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("javascript:"))
        && input[11..]
            .chars()
            .next()
            .is_some_and(|character| !character.is_whitespace())
}

pub fn javascript_code(input: &str) -> Cow<'_, str> {
    let code = input.trim().get(11..).unwrap_or_default();
    if code.bytes().enumerate().any(|(index, byte)| {
        byte == b'%'
            && !code
                .as_bytes()
                .get(index + 1..index + 3)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
    }) {
        return Cow::Borrowed(code);
    }
    percent_decode_str(code)
        .decode_utf8()
        .unwrap_or(Cow::Borrowed(code))
}

pub fn is_web(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

pub fn is_internal(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| url.scheme() == "sc")
}

pub fn is_new_tab(address: &str) -> bool {
    matches!(address, "sc://newtab" | NEW_TAB)
}

pub const ERROR_PAGE: &str = "sc://error/";
pub const READER_PAGE: &str = "sc://reader/";
pub const BLOCKED_PAGE: &str = "sc://blocked/";
pub const PDF_PAGE: &str = "sc://pdf/";

pub fn error_page(failed: &str, reason: &str, fallback: Option<&str>) -> String {
    let mut url = Url::parse(ERROR_PAGE).expect("internal error URL");
    let mut query = url.query_pairs_mut();
    query
        .append_pair("url", failed)
        .append_pair("reason", reason);
    if let Some(fallback) = fallback {
        query.append_pair("http", fallback);
    }
    drop(query);
    url.into()
}

/// Maps Chromium error codes from `internal/error.ts` to plain-English explanations
/// and returns `(explanation_or_raw_reason, matched_error_code)`.
pub fn describe_load_error(reason: &str) -> (&str, Option<&str>) {
    let trimmed = reason.trim();
    let candidate = trimmed.strip_prefix("net::").unwrap_or(trimmed);
    if !candidate.starts_with("ERR_")
        || candidate.len() <= 4
        || !candidate[4..]
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte == b'_')
    {
        return (reason, None);
    }
    let words = match candidate {
        "ERR_NAME_NOT_RESOLVED" => {
            Some("The site's address couldn't be found. Check it for a typo, or try again later.")
        }
        "ERR_INTERNET_DISCONNECTED" => Some("You're not connected to the internet."),
        "ERR_NETWORK_CHANGED" => Some("Your network changed while the page was loading."),
        "ERR_CONNECTION_REFUSED" => Some("The site refused to connect. It may be down for now."),
        "ERR_CONNECTION_RESET" => Some("The connection to the site was cut off."),
        "ERR_CONNECTION_CLOSED" => Some("The site closed the connection without sending the page."),
        "ERR_EMPTY_RESPONSE" => Some("The site sent nothing back."),
        "ERR_CONNECTION_TIMED_OUT" | "ERR_TIMED_OUT" => Some("The site took too long to answer."),
        "ERR_ADDRESS_UNREACHABLE" => Some("The site can't be reached from this network."),
        "ERR_PROXY_CONNECTION_FAILED" => {
            Some("The proxy or VPN isn't answering. Check it, or turn it off and try again.")
        }
        "ERR_TUNNEL_CONNECTION_FAILED" => Some("The proxy or VPN couldn't reach the site."),
        "ERR_SSL_PROTOCOL_ERROR" => Some("The site's secure connection failed."),
        "ERR_TOO_MANY_REDIRECTS" => Some("The site keeps sending the browser round in a loop."),
        "ERR_UNSAFE_PORT" => Some("This address uses a port that browsers block for safety."),
        "ERR_FILE_NOT_FOUND" => Some("That file isn't there any more."),
        "ERR_ACCESS_DENIED" => Some("scTerra isn't allowed to open that file."),
        code if code.starts_with("ERR_CERT_") => {
            Some("The site's security certificate can't be trusted, so scTerra didn't open it.")
        }
        _ => None,
    };
    match words {
        Some(words) => (words, Some(candidate)),
        None => (reason, None),
    }
}

/// Resolves command-line startup arguments following `urlsFromArgv` in `index.ts`:
/// accepts `http:`, `https:`, and `file:` URLs as-is, and converts existing local
/// `.html`, `.htm`, `.xhtml`, `.svg`, and `.pdf` paths to `file://` URLs.
pub fn urls_from_args<I, S>(args: I, base_dir: &std::path::Path) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    use std::path::{Component, Path, PathBuf};

    let mut urls = Vec::new();
    for entry in args {
        let arg = entry.as_ref();
        if arg.starts_with('-') {
            continue;
        }
        if Url::parse(arg).is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "file")) {
            urls.push(arg.to_owned());
            continue;
        }
        let lower = arg.to_ascii_lowercase();
        if ![".html", ".htm", ".xhtml", ".svg", ".pdf"]
            .iter()
            .any(|ext| lower.ends_with(ext))
        {
            continue;
        }
        let joined = if Path::new(arg).is_absolute() {
            PathBuf::from(arg)
        } else {
            base_dir.join(arg)
        };
        let mut resolved = PathBuf::new();
        for component in joined.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    let _ = resolved.pop();
                }
                other => resolved.push(other.as_os_str()),
            }
        }
        if resolved.exists()
            && let Ok(file_url) = Url::from_file_path(&resolved)
        {
            urls.push(file_url.into());
        }
    }
    urls
}

pub fn is_reader(address: &str) -> bool {
    address.starts_with(READER_PAGE)
}

pub fn effective_address(address: &str) -> Cow<'_, str> {
    if [ERROR_PAGE, READER_PAGE, BLOCKED_PAGE, PDF_PAGE]
        .iter()
        .any(|base| address.starts_with(base))
        && let Ok(url) = Url::parse(address)
        && let Some((_, effective)) = url.query_pairs().find(|(key, _)| key == "url")
    {
        return Cow::Owned(effective.into_owned());
    }
    Cow::Borrowed(address)
}

pub fn display_address(address: &str) -> Cow<'_, str> {
    let effective = effective_address(address);
    if is_new_tab(&effective) || effective == "about:blank" {
        Cow::Borrowed("")
    } else {
        effective
    }
}

pub fn openable(address: &str) -> bool {
    address == "about:blank"
        || Url::parse(address).is_ok_and(|url| {
            matches!(url.scheme(), "http" | "https" | "sc" | "file")
                || (url.scheme() == "view-source" && is_web(url.path()))
        })
}

pub fn valid_search_template(template: &str) -> bool {
    template.contains("%s")
        && template.len() <= 2048
        && !template.chars().any(char::is_whitespace)
        && is_web(&template.replacen("%s", "search", 1))
}

pub(crate) fn search(template: &str, query: &str) -> String {
    template.replacen("%s", &utf8_percent_encode(query, QUERY).to_string(), 1)
}

pub fn resolve(input: &str, template: &str) -> String {
    resolve_with_keywords(input, template, &default_search_keywords())
}

pub fn resolve_with_keywords(input: &str, template: &str, keywords: &[SearchKeyword]) -> String {
    let input = input.trim();
    if input.is_empty() {
        return NEW_TAB.into();
    }
    if is_javascript_address(input) || is_typed_app_address(input) {
        return input.into();
    }
    if let Some((_, _, target)) = keyword_search(input, keywords) {
        return target;
    }
    if !input.chars().any(char::is_whitespace) {
        if let Some((scheme, _)) = input.split_once(':')
            && matches!(
                scheme.to_ascii_lowercase().as_str(),
                "http" | "https" | "file" | "sc" | "about" | "view-source" | "chrome-extension"
            )
        {
            return input.into();
        }
        if !input.starts_with('/')
            && !input.contains('@')
            && let Ok(url) = Url::parse(&format!("http://{input}"))
        {
            match url.host() {
                Some(Host::Ipv4(_) | Host::Ipv6(_)) | Some(Host::Domain("localhost")) => {
                    return format!("http://{input}");
                }
                Some(Host::Domain(host)) if host.trim_end_matches('.').contains('.') => {
                    return format!("https://{input}");
                }
                _ => {}
            }
        }
    }
    let template = if valid_search_template(template) {
        template
    } else {
        SEARCH_ENGINES[0].1
    };
    search(template, input)
}

const TRACKING_KEYS: &[&str] = &[
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "igshid",
    "igsh",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "__hssc",
    "__hstc",
    "__hsfp",
    "hsctatracking",
    "mkt_tok",
    "vero_id",
    "vero_conv",
    "oly_anon_id",
    "oly_enc_id",
    "_openstat",
    "wickedid",
    "rb_clickid",
    "s_cid",
    "ref_src",
    "ref_url",
    "srsltid",
    "epik",
    "irclickid",
    "sc_cid",
];

pub fn clean_address(address: &str) -> String {
    let Ok(url) = Url::parse(address) else {
        return address.into();
    };
    if !matches!(url.scheme(), "https" | "http") || url.query().is_none() {
        return address.into();
    }
    let (before_fragment, fragment) = address
        .split_once('#')
        .map_or((address, ""), |(before, _)| {
            (before, &address[before.len()..])
        });
    let Some((base, query)) = before_fragment.split_once('?') else {
        return address.into();
    };
    let share_host = url.host_str().is_some_and(|host| {
        ["youtube.com", "youtu.be", "spotify.com"]
            .iter()
            .any(|domain| {
                host == *domain
                    || host
                        .strip_suffix(domain)
                        .is_some_and(|part| part.ends_with('.'))
            })
    });
    let parts: Vec<_> = query.split('&').collect();
    let retained: Vec<_> = parts
        .iter()
        .copied()
        .filter(|part| {
            let name = part.split('=').next().unwrap_or_default().replace('+', " ");
            let Ok(name) = percent_decode_str(&name).decode_utf8() else {
                return true;
            };
            let name = name.to_ascii_lowercase();
            !(name.starts_with("utm_")
                || TRACKING_KEYS.contains(&name.as_str())
                || (share_host && name == "si"))
        })
        .collect();
    if retained.len() == parts.len() {
        return address.into();
    }
    let query = retained
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("&");
    if query.is_empty() {
        format!("{base}{fragment}")
    } else {
        format!("{base}?{query}{fragment}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_hosts_keywords_and_searches() {
        let cases = [
            ("", NEW_TAB),
            (" localhost:3000/test ", "http://localhost:3000/test"),
            ("127.0.0.1:81", "http://127.0.0.1:81"),
            ("[::1]:4000", "http://[::1]:4000"),
            ("example.com/path?x=1", "https://example.com/path?x=1"),
            ("sc://settings", "sc://settings"),
            (
                "YT birds & cats",
                "https://www.youtube.com/results?search_query=birds%20%26%20cats",
            ),
            (
                "résumé pdf",
                "https://www.google.com/search?q=r%C3%A9sum%C3%A9%20pdf",
            ),
            (
                "localhost:65536",
                "https://www.google.com/search?q=localhost%3A65536",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(resolve(input, SEARCH_ENGINES[0].1), expected, "{input}");
        }
    }

    #[test]
    fn tracking_removal_preserves_signed_values_and_the_fragment() {
        assert_eq!(
            clean_address(
                "https://music.youtube.com/watch?%75tm_campaign=a&v=x%20y&si=1#x?utm_source=b"
            ),
            "https://music.youtube.com/watch?v=x%20y#x?utm_source=b"
        );
        let unchanged = "https://notyoutube.com/?si=keep&x=1+#a";
        assert_eq!(clean_address(unchanged), unchanged);
        assert_eq!(
            clean_address("https://example.com/#view?fbclid=x"),
            "https://example.com/#view?fbclid=x"
        );
    }

    #[test]
    fn checks_untrusted_templates_and_protocols() {
        assert!(!valid_search_template("javascript:alert('%s')"));
        assert!(!openable("view-source:file:///etc/passwd"));
        assert!(!openable("javascript:alert(1)"));
        assert!(openable("view-source:https://example.org/"));
    }
}
