use scterra::now_playing_view::{MediaControlKind, NowPlayingVariant, now_playing_view};
use scterra::tab_tools::tabs::{Playback, TabState};

fn tab(url: &str, title: &str, playback: Playback, speed: Option<f64>) -> TabState {
    TabState {
        url: url.into(),
        title: title.into(),
        media: Some(playback),
        media_speed: speed,
        ..TabState::default()
    }
}

#[test]
fn sidebar_uses_original_accessible_labels_and_playing_information() {
    let tab = tab(
        "https://www.example.test:8443/path",
        "",
        Playback::Playing,
        Some(1.25),
    );
    let view = now_playing_view(&tab, NowPlayingVariant::Sidebar, true).unwrap();
    assert_eq!(view.title, "example.test:8443");
    assert!(view.show_title);
    assert_eq!(
        view.status_line.as_deref(),
        Some("Playing · example.test:8443 · 1.25×")
    );
    assert_eq!(
        (view.toggle_icon_pixels, view.toggle_icon_stroke),
        (13, 2.0)
    );
    let labels: Vec<_> = view
        .controls
        .iter()
        .map(|c| (c.kind, c.label.as_str()))
        .collect();
    assert_eq!(
        labels,
        [
            (MediaControlKind::FocusTab, "Go to example.test:8443"),
            (MediaControlKind::Pause, "Pause example.test:8443"),
            (MediaControlKind::PictureInPicture, "Picture in picture"),
            (MediaControlKind::More, "More: speed, mute"),
        ]
    );
}

#[test]
fn rail_is_just_the_compact_toggle_but_keeps_its_accessible_title() {
    let tab = tab(
        "https://www.example.test/path",
        "Video",
        Playback::Paused,
        Some(1.0),
    );
    let view = now_playing_view(&tab, NowPlayingVariant::Rail, false).unwrap();
    assert_eq!(view.title, "Video");
    assert!(!view.show_title);
    assert_eq!(view.status_line, None);
    assert_eq!((view.toggle_icon_pixels, view.toggle_icon_stroke), (8, 3.0));
    assert_eq!(view.controls.len(), 1);
    assert_eq!(view.controls[0].kind, MediaControlKind::Play);
    assert_eq!(view.controls[0].label, "Play Video");
}

#[test]
fn toolbar_has_only_focus_and_toggle_and_its_title_tracks_compact_mode() {
    let tab = tab("https://host.test/", "Video", Playback::Paused, None);
    for compact in [false, true] {
        let view = now_playing_view(&tab, NowPlayingVariant::Toolbar, compact).unwrap();
        assert_eq!(view.show_title, !compact);
        assert_eq!(view.status_line, None);
        assert_eq!(
            (view.toggle_icon_pixels, view.toggle_icon_stroke),
            (12, 2.25)
        );
        let labels: Vec<_> = view.controls.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["Go to Video", "Play Video"]);
    }
}

#[test]
fn preserves_title_host_and_address_fallbacks() {
    let paused = tab(
        "https://www.example.test/path",
        "Video",
        Playback::Paused,
        Some(1.0),
    );
    let view = now_playing_view(&paused, NowPlayingVariant::Sidebar, false).unwrap();
    assert_eq!(
        view.status_line.as_deref(),
        Some("Paused · example.test · 1×")
    );
    let malformed = tab("not an address", "", Playback::Paused, None);
    let view = now_playing_view(&malformed, NowPlayingVariant::Sidebar, false).unwrap();
    assert_eq!(view.title, "not an address");
    assert_eq!(view.status_line.as_deref(), Some("Paused · not an address"));
    let hostless = tab("file:///tmp/fictional", "", Playback::Playing, Some(0.0));
    let view = now_playing_view(&hostless, NowPlayingVariant::Sidebar, false).unwrap();
    assert_eq!(view.title, "");
    assert_eq!(view.status_line.as_deref(), Some("Playing · "));
}

#[test]
fn returns_no_view_without_playback_and_omits_invalid_speed() {
    assert!(now_playing_view(&TabState::default(), NowPlayingVariant::Sidebar, false).is_none());
    for speed in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        let tab = tab("https://example.test/", " ", Playback::Paused, Some(speed));
        let view = now_playing_view(&tab, NowPlayingVariant::Sidebar, false).unwrap();
        assert_eq!(view.title, " ");
        assert_eq!(view.status_line.as_deref(), Some("Paused · example.test"));
    }
}
