use scterra::page_tools::find::{FindBar, FindRequest};

#[test]
fn tab_changes_hide_find_and_clear_counts_but_keep_text_and_case() {
    let mut bar = FindBar::default();
    bar.activate(1);
    bar.open_with(Some("Needle".into()));
    bar.match_case = true;
    assert!(bar.receive(1, 1, 2, 4));
    assert!(!bar.activate(2));
    assert!(!bar.open);
    assert_eq!(bar.result, None);
    assert_eq!(bar.text, "Needle");
    assert!(bar.match_case);
    bar.open_with(None);
    assert!(bar.open);
    assert_eq!(bar.text, "Needle");
}

#[test]
fn requests_wait_for_the_target_tab_and_are_consumed_once() {
    let mut bar = FindBar::default();
    bar.activate(1);
    assert!(!bar.request(FindRequest {
        tab: 3,
        text: "words from tab search".into()
    }));
    assert!(!bar.open);
    assert!(!bar.activate(2));
    assert!(!bar.open);
    assert!(bar.activate(3));
    assert!(bar.open);
    assert_eq!(bar.text, "words from tab search");
    bar.close();
    bar.activate(1);
    assert!(!bar.activate(3), "pending request was already consumed");
    assert!(!bar.open);
}

#[test]
fn requests_for_the_current_tab_open_immediately_and_same_tab_refresh_keeps_find() {
    let mut bar = FindBar::default();
    bar.activate(1);
    assert!(bar.request(FindRequest {
        tab: 1,
        text: "word".into()
    }));
    assert!(bar.open);
    assert!(bar.receive(1, 1, 1, 2));
    assert!(!bar.activate(1));
    assert!(bar.open);
    assert_eq!(bar.result, Some((1, 2)));
}

#[test]
fn closing_a_pending_target_does_not_reopen_find_later() {
    let mut bar = FindBar::default();
    bar.activate(1);
    bar.request(FindRequest {
        tab: 2,
        text: "stale words".into(),
    });
    bar.forget(2);
    assert!(!bar.activate(2));
    assert!(!bar.open);
}

#[test]
fn late_results_from_closed_background_and_empty_searches_are_ignored() {
    let mut bar = FindBar::default();
    bar.activate(1);
    bar.open_with(Some("query".into()));
    assert!(!bar.receive(2, 1, 1, 99));
    assert!(bar.receive(1, 1, 1, 3));
    bar.close();
    assert!(!bar.receive(1, 1, 2, 3));
    assert_eq!(bar.result, None);
    bar.open_with(None);
    bar.set_text(String::new());
    assert!(!bar.receive(1, 1, 3, 3));
    assert!(bar.open, "an empty query does not close the bar");
}

#[test]
fn no_matches_and_unavailable_ordinals_match_the_native_display_contract() {
    let mut bar = FindBar::default();
    bar.activate(1);
    bar.open_with(Some("absent".into()));
    assert!(bar.receive(1, 1, -1, 0));
    assert_eq!(bar.result, Some((0, 0)));
    bar.close();
    assert_eq!(bar.result, None);
    assert_eq!(bar.text, "absent");
}

#[test]
fn cef_partial_updates_keep_the_ordinal_when_the_final_callback_omits_it() {
    let mut bar = FindBar::default();
    bar.activate(1);
    bar.open_with(Some("amber".into()));
    assert!(!bar.receive(1, 10, 1, -1));
    assert!(bar.receive(1, 10, -1, 3));
    assert_eq!(bar.result, Some((1, 3)));
    assert!(bar.receive(1, 10, -1, -1));
    assert_eq!(bar.result, Some((1, 3)));
    assert!(bar.receive(1, 10, 2, -1));
    assert_eq!(bar.result, Some((2, 3)));
}

#[test]
fn cef_new_request_does_not_mix_counts_with_old_ordinals_or_accept_older_results() {
    let mut bar = FindBar::default();
    bar.activate(1);
    bar.open_with(Some("amber".into()));
    assert!(bar.receive(1, 10, 2, 3));
    bar.set_text("haystack".into());
    assert!(!bar.receive(1, 11, -1, 1));
    assert!(!bar.receive(1, 10, 3, 3));
    assert!(bar.receive(1, 11, 1, -1));
    assert_eq!(bar.result, Some((1, 1)));
    assert!(bar.receive(1, 12, -1, 0));
    assert_eq!(bar.result, Some((0, 0)));
}
