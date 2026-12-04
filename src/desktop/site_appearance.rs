use std::fmt::Write;

use cef::{CefString, Frame, ImplBrowser, ImplBrowserView, ImplFrame};
use scterra::{
    site_font::{SiteFont, site_font_of, with_site_font},
    site_tweaks::{MAX_SITE_CSS, SiteAppearance, belongs_to_site, site_of, typed_site},
};
use url::Url;

use super::{BrowserWindow, SharedProfile, TabId, flush, load_tab, pages, profile_windows};

pub(super) const PAGE: &str = "sc://site-appearance/";
const CHANGE: &str = "sc://site-appearance/change";

pub(super) fn render(route: &Url, settings: &SiteAppearance) -> String {
    let edit = pages::parameter(route, "edit");
    let site = typed_site(&edit);
    let mut body = String::new();
    let failed = pages::parameter(route, "error") == "1";
    if !edit.is_empty() && site.is_none() {
        body.push_str("<p role=\"alert\">Enter a site, like example.com.</p>");
    } else if failed {
        body.push_str("<p role=\"alert\">Check the CSS or selector length and syntax.</p>");
    }
    if let Some(site) = site {
        render_editor(&mut body, &site, settings);
    }

    let sites = settings.sites();
    if !sites.is_empty() {
        body.push_str("<ul>");
        for site in sites {
            let edit = pages::make_url(PAGE, &[("edit", site)]);
            let hidden = settings.hidden_count(site);
            let css = settings.css(site);
            let mut hint = Vec::new();
            if hidden > 0 {
                let unit = if hidden == 1 { "part" } else { "parts" };
                hint.push(format!("{hidden} hidden {unit}"));
            }
            if !css.is_empty() {
                hint.push("Own CSS".to_owned());
            }
            let show = if hidden > 0 {
                let show = pages::make_url(CHANGE, &[("site", site), ("action", "show")]);
                format!(r#"<a href="{}">Show all</a>"#, pages::escape(&show))
            } else {
                String::new()
            };
            let _ = write!(
                body,
                r#"<li><div><strong>{}</strong><small>{}</small></div><div class="site-appearance-actions"><a href="{}">{}</a>{show}</div></li>"#,
                pages::escape(site),
                hint.join(" · "),
                pages::escape(&edit),
                if css.is_empty() {
                    "Add CSS"
                } else {
                    "Edit CSS"
                },
            );
        }
        body.push_str("</ul>");
    }
    let _ = write!(
        body,
        r#"<form action="{PAGE}" method="get"><input name="edit" aria-label="Site" placeholder="example.com" maxlength="2048" required><button>Add site</button></form>"#
    );
    body
}

fn render_editor(body: &mut String, site: &str, settings: &SiteAppearance) {
    let css = settings.css(site);
    let font = site_font_of(css);
    let mut options = String::new();
    for (choice, label) in [
        (SiteFont::Default, "Site default"),
        (SiteFont::Sans, "Sans serif"),
        (SiteFont::Serif, "Serif"),
        (SiteFont::Mono, "Monospace"),
    ] {
        let selected = if choice == font { " selected" } else { "" };
        let _ = write!(
            options,
            r#"<option value="{}"{selected}>{label}</option>"#,
            choice.as_str()
        );
    }
    let site = pages::escape(site);
    let css = pages::escape(&with_site_font(css, SiteFont::Default));
    let _ = write!(
        body,
        r#"<h2>{site}</h2>
<form class="site-appearance-editor" action="{CHANGE}" method="get">
<input type="hidden" name="site" value="{site}">
<input type="hidden" name="action" value="save">
<label for="site-css">Custom CSS</label>
<textarea id="site-css" name="css" rows="6" spellcheck="false" maxlength="{MAX_SITE_CSS}" autofocus>
{css}</textarea>
<label for="site-font">Font</label>
<select id="site-font" name="font">{options}</select>
<div class="site-appearance-actions"><button>Save</button><a href="{PAGE}">Cancel</a></div>
</form>
<form action="{CHANGE}" method="get">
<input type="hidden" name="site" value="{site}">
<input type="hidden" name="action" value="hide">
<input name="selector" aria-label="CSS selector to hide" placeholder=".newsletter-popup" maxlength="1000" required>
<button>Hide matching elements</button>
</form>"#
    );
}

pub(super) fn change(window: &BrowserWindow, id: TabId, route: &Url) {
    let Some(site) = typed_site(&pages::parameter(route, "site")) else {
        load_tab(window, id, &pages::make_url(PAGE, &[("error", "1")]));
        return;
    };
    let profile = window.borrow().profile.clone();
    let appearance = profile.lock().ok().and_then(|mut profile| {
        let settings = &mut profile.data.settings.site_appearance;
        let changed = match pages::parameter(route, "action").as_str() {
            "save" => SiteFont::parse(&pages::parameter(route, "font")).is_some_and(|font| {
                let css = pages::parameter(route, "css").replace("\r\n", "\n");
                let css = with_site_font(&css, font);
                settings.save_css(&site, css)
            }),
            "hide" => settings.hide_selector(&site, &pages::parameter(route, "selector")),
            "show" => {
                settings.show_all(&site);
                true
            }
            _ => false,
        };
        if !changed {
            return None;
        }
        let appearance = settings.clone();
        profile.changed();
        flush(&mut profile);
        Some(appearance)
    });
    if let Some(appearance) = appearance {
        update_tabs(&profile, &site, &appearance);
        load_tab(window, id, PAGE);
    } else {
        load_tab(
            window,
            id,
            &pages::make_url(PAGE, &[("edit", &site), ("error", "1")]),
        );
    }
}

pub(super) fn picked(
    window: &BrowserWindow,
    tab: TabId,
    epoch: u64,
    address: &str,
    selector: &str,
) {
    let current =
        window.borrow().tabs.iter().any(|item| {
            item.id == tab && item.document_epoch == epoch && item.saved.url == address
        });
    if !current || !scterra::site_tweaks::is_safe_selector(selector) {
        return;
    }
    let Some(site) = site_of(address) else { return };
    let profile = window.borrow().profile.clone();
    let appearance = {
        let Ok(mut profile) = profile.lock() else {
            return;
        };
        if !profile
            .data
            .settings
            .site_appearance
            .hide_selector(&site, selector)
        {
            return;
        }
        profile.changed();
        flush(&mut profile);
        profile.data.settings.site_appearance.clone()
    };
    update_tabs(&profile, &site, &appearance);
}

pub(super) fn update_tabs(profile: &SharedProfile, site: &str, settings: &SiteAppearance) {
    for window in profile_windows(profile) {
        let views: Vec<_> = window
            .borrow()
            .tabs
            .iter()
            .filter_map(|tab| tab.view.clone())
            .collect();
        for view in views {
            if let Some(frame) = view.browser().and_then(|browser| browser.main_frame()) {
                let url = CefString::from(&frame.url()).to_string();
                if site_of(&url).is_some_and(|host| belongs_to_site(&host, site)) {
                    apply(&frame, &url, settings, true);
                }
            }
        }
    }
}

pub(super) fn apply(frame: &Frame, url: &str, settings: &SiteAppearance, allow_clear: bool) {
    let Some(css) = settings.css_for_page(url) else {
        return;
    };
    if css.is_empty() && !allow_clear {
        return;
    }
    if super::site_styles::apply(frame, &css) {
        return;
    }
    // Best-effort fallback when a closing browser cannot attach DevTools.
    let Some(script) = stylesheet_script(url, &css) else {
        return;
    };
    frame.execute_java_script(Some(&CefString::from(script.as_str())), None, 0);
}

fn stylesheet_script(address: &str, css: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let origin = serde_json::to_string(&url.origin().ascii_serialization()).ok()?;
    let css = serde_json::to_string(css).ok()?;
    // Pass user CSS as data. Only the browser-created sheet is changed or removed.
    Some(format!(
        r#"(() => {{
            if (location.origin !== {origin}) return;
            const css = {css};
            const key = Symbol.for("org.scterra.site-appearance");
            const previous = document[key];
            if (!css) {{
                if (previous) document.adoptedStyleSheets = document.adoptedStyleSheets.filter(sheet => sheet !== previous);
                delete document[key];
                return;
            }}
            const sheet = previous ?? new CSSStyleSheet();
            sheet.replaceSync(css);
            if (!document.adoptedStyleSheets.includes(sheet)) document.adoptedStyleSheets.push(sheet);
            document[key] = sheet;
        }})();"#
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textarea_content_is_escaped_and_does_not_inject_markup() {
        let mut settings = SiteAppearance::default();
        settings.save_css(
            "example.com",
            with_site_font("</textarea><img src=x onerror=y>", SiteFont::Serif),
        );
        let route = Url::parse("sc://site-appearance/?edit=www.example.com").unwrap();
        let html = render(&route, &settings);
        assert!(html.contains("&lt;/textarea&gt;&lt;img src=x onerror=y&gt;"));
        assert!(html.contains(r#"<option value="serif" selected>"#));
        assert!(!html.contains("<img"));
    }

    #[test]
    fn the_sheet_is_scoped_to_the_site_and_css_is_quoted() {
        assert!(stylesheet_script("sc://settings/", "p {}").is_none());
        let css = "p::before { content: \"; throw 1; //\"; }";
        let script = stylesheet_script("https://example.com/a#b", css).unwrap();
        assert!(script.contains(r#"location.origin !== "https://example.com""#));
        assert!(script.contains(&format!(
            "const css = {};",
            serde_json::to_string(css).unwrap()
        )));
    }
}
