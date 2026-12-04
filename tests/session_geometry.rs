use scterra::profile::{Profile, SavedTab, Session, WindowBounds};

fn bounds(x: i32, y: i32, width: i32, height: i32) -> WindowBounds {
    WindowBounds {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn monitor_fitting_preserves_valid_negative_monitor_positions() {
    let area = bounds(-1920, -200, 1920, 1080);
    let wanted = bounds(-1800, -100, 900, 700);
    assert_eq!(wanted.fit_to(area), wanted);
}

#[test]
fn removed_monitors_and_oversized_windows_are_brought_onscreen() {
    let area = bounds(0, 0, 1280, 1024);
    assert_eq!(
        bounds(-9000, 9000, 900, 700).fit_to(area),
        bounds(0, 324, 900, 700)
    );
    assert_eq!(
        bounds(i32::MAX, i32::MIN, i32::MAX, i32::MAX).fit_to(area),
        area
    );
    assert_eq!(bounds(20, 20, -2, 0).fit_to(area), bounds(20, 20, 540, 360));
    assert_eq!(
        bounds(1000, 1000, 800, 600).fit_to(bounds(0, 0, 320, 200)),
        bounds(0, 0, 320, 200)
    );
    let fitted =
        bounds(i32::MAX, i32::MIN, 600, 400).fit_to(bounds(i32::MAX - 100, i32::MIN, 800, 600));
    assert_eq!(fitted.width, 600);
    assert_eq!(fitted.height, 400);
}

#[test]
fn real_reload_keeps_normal_bounds_maximized_state_and_split_ratio_independently() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    let session = Session {
        tabs: vec![SavedTab::default(), SavedTab::default()],
        active: 1,
        split: Some([0, 1]),
        size: Some([900, 700]),
        bounds: Some(bounds(-1800, 40, 900, 700)),
        maximized: true,
        split_ratio: Some(0.7),
    };
    profile.data.windows.push(session.clone());
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.windows, [session]);
}

#[test]
fn old_size_only_profiles_still_load_and_invalid_geometry_is_not_restored() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("profile.json"),
        r#"{"windows":[
        {"tabs":[{}],"size":[800,600]},
        {"tabs":[{}],"size":[-1,0],"bounds":{"x":0,"y":0,"width":-1,"height":600},"split_ratio":4}
    ]}"#,
    )
    .unwrap();
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.windows[0].size, Some([800, 600]));
    assert_eq!(profile.data.windows[0].bounds, None);
    assert!(!profile.data.windows[0].maximized);
    assert_eq!(profile.data.windows[1].size, None);
    assert_eq!(profile.data.windows[1].bounds, None);
    assert_eq!(profile.data.windows[1].split_ratio, Some(0.8));
}

#[test]
fn starting_without_tab_restore_keeps_placement_but_not_old_tabs_or_split_selection() {
    let session = Session {
        tabs: vec![SavedTab::default(), SavedTab::default()],
        active: 1,
        split: Some([0, 1]),
        bounds: Some(bounds(40, 60, 900, 700)),
        size: Some([900, 700]),
        maximized: true,
        split_ratio: Some(0.7),
    };
    let fresh = session.window_only();
    assert!(fresh.tabs.is_empty());
    assert_eq!(fresh.active, 0);
    assert_eq!(fresh.split, None);
    assert_eq!(fresh.bounds, session.bounds);
    assert_eq!(fresh.size, session.size);
    assert_eq!(fresh.maximized, session.maximized);
    assert_eq!(fresh.split_ratio, session.split_ratio);
}
