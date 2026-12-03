//! Presentation for one caller-selected background media tab.
//! No tab selection, timers, playback actions, rendering, or network.

use crate::tab_tools::tabs::{Playback, TabState};
use url::Url;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NowPlayingVariant {
    Sidebar,
    Rail,
    Toolbar,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MediaControlKind {
    FocusTab,
    Play,
    Pause,
    PictureInPicture,
    More,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MediaControlLabel {
    pub kind: MediaControlKind,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NowPlayingView {
    pub title: String,
    pub show_title: bool,
    pub status_line: Option<String>,
    pub controls: Vec<MediaControlLabel>,
    pub toggle_icon_pixels: u8,
    pub toggle_icon_stroke: f32,
}

fn display_host(address: &str) -> String {
    let Ok(url) = Url::parse(address) else {
        return address.into();
    };
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.into(),
    }
}

/// Build plain labels and variant metadata from an already-selected tab.
/// A tab with no playback state has nothing to present. The caller remains
/// responsible for rendering the labels as text and enabling genuine actions.
pub fn now_playing_view(
    tab: &TabState,
    variant: NowPlayingVariant,
    compact: bool,
) -> Option<NowPlayingView> {
    let (verb, status, toggle) = match tab.media? {
        Playback::Playing => ("Pause", "Playing", MediaControlKind::Pause),
        Playback::Paused => ("Play", "Paused", MediaControlKind::Play),
    };
    let host = display_host(&tab.url);
    let title = if tab.title.is_empty() {
        &host
    } else {
        &tab.title
    };
    let mut controls = Vec::with_capacity(4);
    if variant != NowPlayingVariant::Rail {
        controls.push(MediaControlLabel {
            kind: MediaControlKind::FocusTab,
            label: format!("Go to {title}"),
        });
    }
    controls.push(MediaControlLabel {
        kind: toggle,
        label: format!("{verb} {title}"),
    });
    let status_line = if variant == NowPlayingVariant::Sidebar {
        controls.push(MediaControlLabel {
            kind: MediaControlKind::PictureInPicture,
            label: "Picture in picture".into(),
        });
        controls.push(MediaControlLabel {
            kind: MediaControlKind::More,
            label: "More: speed, mute".into(),
        });
        let mut line = format!("{status} · {host}");
        if let Some(speed) = tab
            .media_speed
            .filter(|speed| speed.is_finite() && *speed > 0.0)
        {
            use std::fmt::Write;
            let _ = write!(line, " · {speed}×");
        }
        Some(line)
    } else {
        None
    };
    let (show_title, toggle_icon_pixels, toggle_icon_stroke) = match variant {
        NowPlayingVariant::Sidebar => (true, 13, 2.0),
        NowPlayingVariant::Rail => (false, 8, 3.0),
        NowPlayingVariant::Toolbar => (!compact, 12, 2.25),
    };
    Some(NowPlayingView {
        title: title.clone(),
        show_title,
        status_line,
        controls,
        toggle_icon_pixels,
        toggle_icon_stroke,
    })
}
