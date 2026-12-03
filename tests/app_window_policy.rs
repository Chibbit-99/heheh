use scterra::app_window_policy::{AppWindowBar, Control, Intent, TabSnapshot};

fn tab(id: u64, back: bool, forward: bool, loading: bool) -> TabSnapshot<'static> {
    TabSnapshot {
        id,
        title: "Example window",
        can_go_back: back,
        can_go_forward: forward,
        is_loading: loading,
    }
}

#[test]
fn no_active_tab_disables_navigation_but_keeps_full_browser_action() {
    let view = AppWindowBar::new(None);
    assert_eq!(view.title(), None);
    assert_eq!(
        view.controls().map(|c| (c.control, c.enabled)),
        [
            (Control::Back, false),
            (Control::Forward, false),
            (Control::Reload, false),
            (Control::OpenInBrowser, true),
        ]
    );
    assert_eq!(view.select(Control::Back, None), None);
    assert_eq!(view.select(Control::Reload, None), None);
    assert_eq!(
        view.select(Control::OpenInBrowser, None),
        Some(Intent::OpenInBrowser)
    );
}

#[test]
fn loading_uses_stop_and_preserves_navigation_shortcuts_and_title() {
    let active = tab(7, true, false, true);
    let view = AppWindowBar::new(Some(active));
    assert_eq!(view.title(), Some("Example window"));
    assert_eq!(
        view.controls().map(|c| (c.label, c.shortcut, c.enabled)),
        [
            ("Back", Some("Alt ←"), true),
            ("Forward", Some("Alt →"), false),
            ("Stop", None, true),
            ("Open in scTerra", None, true),
        ]
    );
    assert_eq!(
        view.select(Control::Back, Some(active)),
        Some(Intent::Back(7))
    );
    assert_eq!(
        view.select(Control::Stop, Some(active)),
        Some(Intent::Stop(7))
    );
    assert_eq!(view.select(Control::Reload, Some(active)), None);
    assert_eq!(view.select(Control::Forward, Some(active)), None);
}

#[test]
fn a_loaded_page_offers_reload_and_binds_actions_to_the_current_tab() {
    let active = tab(23, false, true, false);
    let view = AppWindowBar::new(Some(active));
    assert_eq!(view.controls()[2].control, Control::Reload);
    assert_eq!(view.controls()[2].shortcut, Some("Ctrl R"));
    assert_eq!(
        view.select(Control::Forward, Some(active)),
        Some(Intent::Forward(23))
    );
    assert_eq!(
        view.select(Control::Reload, Some(active)),
        Some(Intent::Reload(23))
    );
    assert_eq!(view.select(Control::Stop, Some(active)), None);
    assert_eq!(
        view.select(Control::OpenInBrowser, Some(active)),
        Some(Intent::OpenInBrowser)
    );
}

#[test]
fn stale_or_disabled_rendered_controls_do_not_select_navigation() {
    let view = AppWindowBar::new(Some(tab(5, true, false, false)));
    assert_eq!(
        view.select(Control::Reload, Some(tab(6, true, false, false))),
        None
    );
    assert_eq!(
        view.select(Control::Reload, Some(tab(5, true, false, true))),
        None
    );
    assert_eq!(
        view.select(Control::Back, Some(tab(5, false, false, false))),
        None
    );
    assert_eq!(
        view.select(Control::Forward, Some(tab(5, true, true, false))),
        None
    );
    assert_eq!(view.select(Control::Back, None), None);
}
