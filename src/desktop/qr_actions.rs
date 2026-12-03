use scterra::{
    navigation::is_web,
    page_tools::qr::{QrLevel, encode_qr, qr_svg},
    profile::SavedTab,
};
use url::Url;

use super::{
    BrowserWindow, Command, TabId, active_saved, active_workspace, add_tab, dispatch, pages,
};

pub fn open(window: &BrowserWindow) {
    let page = active_saved(window);
    if !is_web(&page.url) {
        return;
    }
    add_tab(
        window,
        SavedTab {
            url: pages::make_url("sc://qr/", &[("url", &page.url)]),
            workspace: active_workspace(window),
            ..SavedTab::default()
        },
        true,
    );
}

pub fn content(route: &Url) -> String {
    let address = pages::parameter(route, "url");
    if !is_web(&address) {
        return "<p>Open a website to share its address as a QR code.</p>".into();
    }
    let code = encode_qr(&address, QrLevel::M).map_or_else(
        || "<p class=\"qr-code\">This address is too long for a QR code.</p>".into(),
        |code| format!("<div class=\"qr-code\">{}</div>", qr_svg(&code)),
    );
    let link_value = pages::escape(&address);
    format!(
        "<div class=\"qr-view\">{code}<form action=\"sc://qr/change\" method=\"get\"><input readonly aria-label=\"Page address\" value=\"{link_value}\"><button type=\"submit\">Copy link</button></form></div>"
    )
}

pub fn copy(window: &BrowserWindow, tab: TabId) {
    let state = window.borrow();
    if state.active != tab {
        return;
    }
    let id = state.id;
    let Some(current) = state
        .tabs
        .iter()
        .find(|page| page.id == tab)
        .and_then(|page| Url::parse(&page.saved.url).ok())
        .filter(|url| url.scheme() == "sc" && url.host_str() == Some("qr"))
    else {
        return;
    };
    drop(state);
    let address = pages::parameter(&current, "url");
    if is_web(&address) {
        dispatch(id, Command::CopyCalculation(address));
    }
}
