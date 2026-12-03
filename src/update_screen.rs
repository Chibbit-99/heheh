//! Script-free installation overlay. The caller owns update events and lifecycle.

use crate::{
    release_selection::{UpdatePhase, UpdateState},
    spinner,
};

/// A consuming surface loads this together with `spinner::CSS`.
pub const CSS: &str = r#"
.sc-update-screen { position:absolute; inset:0; z-index:50; display:flex; flex-direction:column;
    align-items:center; justify-content:center; gap:.75rem; text-align:center;
    background:var(--sc-surface); -webkit-app-region:drag; }
.sc-update-screen p { margin:0; }
.sc-update-screen__title { font-weight:500; }
.sc-update-screen__help { color:var(--sc-text-muted); font-size:var(--sc-text-xs); }
"#;

pub fn render(state: Option<&UpdateState>) -> Option<String> {
    let state = state.filter(|value| value.phase == UpdatePhase::Installing)?;
    let mut html = String::from(r#"<div class="sc-update-screen" role="status">"#);
    html.push_str(spinner::decorative_large());
    html.push_str(r#"<p class="sc-update-screen__title">Updating scTerra"#);
    if let Some(version) = state.version.as_deref().filter(|value| !value.is_empty()) {
        html.push_str(" to ");
        spinner::push_escaped(&mut html, version);
    }
    html.push_str(r#"</p><p class="sc-update-screen__help">It reopens by itself when it's finished.</p></div>"#);
    Some(html)
}
