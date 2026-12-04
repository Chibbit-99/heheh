//! A small, honest UI for the image-blocking rule already enforced by CEF.
//! Other site-content controls are not presented until they are enforced.

use std::fmt::Write;

use url::Url;

use crate::{
    privacy::site_content::{MAX_SITE_CONTENT, SiteContentBlock, SiteContentRules, set_site_block},
    site_tweaks::{is_site_host, site_of},
    web_ui::escape,
};

pub const PAGE: &str = "sc://site-images/";
const CHANGE: &str = "sc://site-images/change";

/// Accept a host or a web address, normalizing it as the site matcher does.
fn typed_site(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    let address = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    site_of(&address).filter(|site| is_site_host(site))
}

/// Apply a user-submitted rule without modifying unrelated site-content rules.
pub fn change(rules: &mut SiteContentRules, site: &str, action: &str) -> Result<(), &'static str> {
    let site = typed_site(site).ok_or("Enter a valid website or address.")?;
    let blocked = match action {
        "block" => true,
        "allow" => false,
        _ => return Err("Choose whether to block or allow images."),
    };
    if blocked && !rules.contains_key(&site) && rules.len() >= MAX_SITE_CONTENT {
        return Err("The site rule limit has been reached.");
    }
    set_site_block(rules, &site, SiteContentBlock::Images, blocked);
    Ok(())
}

pub fn render(route: &Url, rules: &SiteContentRules) -> String {
    let error = route
        .query_pairs()
        .any(|(key, value)| key == "error" && value == "1");
    let mut body = String::from(
        "<p>Block images on a site and its subdomains. Removing a rule does not override a parent site's block. Changes affect new image requests; reload an open page to apply them fully.</p>",
    );
    if error {
        body.push_str("<p role=\"alert\">Check the site and choice, or remove a rule if the limit has been reached.</p>");
    }
    let _ = write!(
        body,
        r#"<form class="site-images-editor" action="{CHANGE}" method="get">
<label for="site">Website or address</label>
<input id="site" name="site" placeholder="example.com" maxlength="2048" required autofocus>
<label for="action">Images</label>
<select id="action" name="action"><option value="block">Block</option><option value="allow">Remove rule</option></select>
<button>Save</button></form>"#
    );
    let mut sites = rules
        .iter()
        .filter(|(_, blocks)| blocks.contains(&SiteContentBlock::Images))
        .peekable();
    if sites.peek().is_none() {
        body.push_str("<p>No sites are blocking images.</p>");
    } else {
        body.push_str("<h2>Sites blocking images</h2><ul>");
        for (site, _) in sites {
            let _ = write!(body, "<li>{}</li>", escape(site));
        }
        body.push_str("</ul>");
    }
    body
}
