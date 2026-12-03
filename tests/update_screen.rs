use scterra::{
    release_selection::{UpdatePhase, UpdateState},
    update_screen::{CSS, render},
};

fn state(phase: UpdatePhase, version: Option<&str>) -> UpdateState {
    UpdateState {
        phase,
        version: version.map(str::to_owned),
        ..UpdateState::default()
    }
}

#[test]
fn the_overlay_appears_for_installing_only() {
    assert!(render(None).is_none());
    for phase in [
        UpdatePhase::Idle,
        UpdatePhase::Checking,
        UpdatePhase::Current,
        UpdatePhase::Available,
        UpdatePhase::Downloading,
        UpdatePhase::Ready,
        UpdatePhase::Manual,
        UpdatePhase::Error,
    ] {
        assert!(render(Some(&state(phase, Some("1.2.3")))).is_none());
    }
    assert!(render(Some(&state(UpdatePhase::Installing, None))).is_some());
}

#[test]
fn installing_uses_original_copy_and_one_status_region() {
    let html = render(Some(&state(UpdatePhase::Installing, Some("1.2.3")))).unwrap();
    assert_eq!(html.matches(r#"role="status""#).count(), 1);
    assert!(html.contains(r#"class="sc-spinner sc-spinner--large" aria-hidden="true""#));
    assert!(html.contains(">Updating scTerra to 1.2.3</p>"));
    assert!(html.contains("It reopens by itself when it's finished."));
    assert!(CSS.contains("position:absolute; inset:0"));
}

#[test]
fn missing_or_empty_versions_are_omitted_and_supplied_versions_are_escaped() {
    for version in [None, Some("")] {
        let html = render(Some(&state(UpdatePhase::Installing, version))).unwrap();
        assert!(html.contains(">Updating scTerra</p>"));
    }
    let html = render(Some(&state(UpdatePhase::Installing, Some("1<&>\"'")))).unwrap();
    assert!(html.contains("Updating scTerra to 1&lt;&amp;&gt;&quot;&#39;"));
}
