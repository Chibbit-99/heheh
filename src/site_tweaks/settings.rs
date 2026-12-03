use std::collections::{BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use url::Url;

use super::{
    MAX_HIDDEN_PER_SITE, MAX_SITE_CSS, MAX_TWEAKED_SITES, is_safe_selector, is_site_host,
    js_whitespace, site_base, site_of, site_tweak_css,
};

/// Keep styles in edit order so overlapping parent-site and subdomain rules
/// cascade the same way as the original browser.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct SiteAppearance {
    css: Vec<(String, String)>,
    hidden: Vec<(String, Vec<String>)>,
}

pub fn typed_site(input: &str) -> Option<String> {
    let input = input.trim_matches(js_whitespace);
    let with_scheme;
    let has_scheme = input.split_once("://").is_some_and(|(scheme, _)| {
        let mut bytes = scheme.bytes();
        bytes
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || b"+.-".contains(&byte))
    });
    let address = if has_scheme {
        input
    } else {
        with_scheme = format!("https://{input}");
        &with_scheme
    };
    let url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = site_base(url.host_str()?);
    (is_site_host(&host) && host.contains('.')).then_some(host)
}

impl SiteAppearance {
    pub fn sites(&self) -> BTreeSet<&str> {
        self.css
            .iter()
            .map(|(site, _)| site.as_str())
            .chain(self.hidden.iter().map(|(site, _)| site.as_str()))
            .collect()
    }

    pub fn css(&self, site: &str) -> &str {
        self.css
            .iter()
            .find(|(host, _)| host == site)
            .map_or("", |(_, css)| css)
    }

    pub fn hidden_count(&self, site: &str) -> usize {
        self.hidden
            .iter()
            .find(|(host, _)| host == site)
            .map_or(0, |(_, selectors)| selectors.len())
    }

    pub fn save_css(&mut self, site: &str, css: String) -> bool {
        if !is_site_host(site) || !valid_css(&css) {
            return false;
        }
        let clear = css.trim_matches(js_whitespace).is_empty();
        if let Some(index) = self.css.iter().position(|(host, _)| host == site) {
            self.css.remove(index);
        } else if !clear && self.css.len() >= MAX_TWEAKED_SITES {
            return false;
        }
        if !clear {
            self.css.push((site.to_owned(), css));
        }
        true
    }

    pub fn hide_selector(&mut self, site: &str, selector: &str) -> bool {
        let selector = selector.trim_matches(js_whitespace);
        if !is_site_host(site) || !is_safe_selector(selector) {
            return false;
        }
        if let Some((_, selectors)) = self.hidden.iter_mut().find(|(host, _)| host == site) {
            if selectors.iter().any(|existing| existing == selector) {
                return true;
            }
            if selectors.len() >= MAX_HIDDEN_PER_SITE {
                return false;
            }
            selectors.push(selector.to_owned());
        } else {
            if self.hidden.len() >= MAX_TWEAKED_SITES {
                return false;
            }
            self.hidden
                .push((site.to_owned(), vec![selector.to_owned()]));
        }
        true
    }

    pub fn show_all(&mut self, site: &str) {
        self.hidden.retain(|(host, _)| host != site);
    }

    pub fn css_for_page(&self, address: &str) -> Option<String> {
        let host = site_of(address)?;
        let groups: Vec<_> = self
            .hidden
            .iter()
            .map(|(site, selectors)| {
                (
                    site.as_str(),
                    selectors.iter().map(String::as_str).collect::<Vec<_>>(),
                )
            })
            .collect();
        let hidden: Vec<_> = groups
            .iter()
            .map(|(site, selectors)| (*site, selectors.as_slice()))
            .collect();
        let css: Vec<_> = self
            .css
            .iter()
            .map(|(site, css)| (site.as_str(), css.as_str()))
            .collect();
        Some(site_tweak_css(&host, &hidden, &css))
    }

    pub(crate) fn validate(&mut self) {
        let mut sites = HashSet::new();
        self.css.retain(|(site, css)| {
            is_site_host(site)
                && valid_css(css)
                && !css.trim_matches(js_whitespace).is_empty()
                && sites.insert(site.clone())
        });
        self.css.truncate(MAX_TWEAKED_SITES);
        sites.clear();
        self.hidden.retain_mut(|(site, selectors)| {
            let mut unique = HashSet::new();
            selectors
                .retain(|selector| is_safe_selector(selector) && unique.insert(selector.clone()));
            selectors.truncate(MAX_HIDDEN_PER_SITE);
            is_site_host(site) && !selectors.is_empty() && sites.insert(site.clone())
        });
        self.hidden.truncate(MAX_TWEAKED_SITES);
    }
}

fn valid_css(css: &str) -> bool {
    css.encode_utf16().take(MAX_SITE_CSS + 1).count() <= MAX_SITE_CSS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_stay_scoped_and_preserve_cascade_order_through_reload() {
        let mut styles = SiteAppearance::default();
        assert_eq!(
            typed_site(" https://www.Example.test/path "),
            Some("example.test".into())
        );
        assert_eq!(typed_site("sc://settings/"), None);
        assert_eq!(
            typed_site("example.test/path?url=https://other.test"),
            Some("example.test".into())
        );
        assert!(styles.save_css("example.test", "p { color: blue; }".into()));
        assert!(styles.save_css("sub.example.test", "p { color: red; }".into()));
        assert!(styles.hide_selector("example.test", " .banner "));
        assert!(styles.hide_selector("example.test", ".banner"));
        assert!(!styles.hide_selector("example.test", "p { color: black; }"));
        assert_eq!(styles.hidden_count("example.test"), 1);
        assert!(styles.save_css("example.test", "p { color: green; }".into()));
        assert!(!styles.save_css("example.test", "🤍".repeat(MAX_SITE_CSS / 2 + 1)));
        let saved = serde_json::to_string(&styles).unwrap();
        let mut styles: SiteAppearance = serde_json::from_str(&saved).unwrap();
        styles.validate();
        assert_eq!(
            styles
                .css_for_page("https://sub.example.test/page")
                .unwrap(),
            ".banner { display: none !important; }\np { color: red; }\np { color: green; }"
        );
        assert_eq!(
            styles.css_for_page("https://other.test"),
            Some(String::new())
        );
        assert_eq!(styles.css_for_page("sc://settings/"), None);
        styles.show_all("example.test");
        assert!(styles.save_css("example.test", String::new()));
        assert_eq!(
            styles.css_for_page("https://example.test"),
            Some(String::new())
        );
    }
}
