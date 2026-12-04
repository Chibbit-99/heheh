use scterra::tab_search_view::{
    PALETTE_HEIGHT, PALETTE_WIDTH, SoundBadge, TabSearchAction, TabSearchItem, format_match_count,
    step_selection, tab_search_view,
};
use scterra::tab_tools::tabs::{PutAwayKind, PutAwayTab, TabSearchRow, TabTextMatch};

fn tab(id: u64, title: &str, url: &str, last_active_at: i64) -> TabSearchRow {
    TabSearchRow {
        id,
        title: title.into(),
        url: url.into(),
        last_active_at,
        ..TabSearchRow::default()
    }
}

#[test]
fn orders_open_tabs_page_text_and_put_away_rows_and_clamps_selection() {
    let mut loud = tab(1, "Music", "https://radio.example/", 10);
    loud.audible = true;
    let mut muted = tab(2, "Article", "https://news.example/story", 50);
    muted.muted = true;
    muted.pinned = true;
    muted.workspace_name = Some("Reading".into());
    let older = tab(3, "Notes", "https://notes.example/", 20);
    let rows = [loud, muted, older];

    let text_matches = [
        TabTextMatch {
            id: 3,
            before: "some ".into(),
            matched: "cardamom".into(),
            after: " tea".into(),
            count: 1,
        },
        TabTextMatch {
            id: 2,
            before: "secret ".into(),
            matched: "cardamom".into(),
            after: " spice".into(),
            count: 120,
        },
    ];
    let put_away = [
        PutAwayTab {
            key: "closed:9".into(),
            kind: PutAwayKind::Closed,
            title: "Cardamom Cake".into(),
            url: "https://bake.example/".into(),
        },
        PutAwayTab {
            key: "archived:4".into(),
            kind: PutAwayKind::Archived,
            title: "Cardamom History".into(),
            url: "https://spice.example/".into(),
        },
    ];

    // Tab 1 matches title/url? No ("cardamom"), so 0 open-tab matches, 2 page-text matches sorted by last_active_at desc (id 2 then id 3), then 2 put-away rows.
    let view = tab_search_view("  cardamom  ", 99, &rows, &text_matches, &put_away);
    assert_eq!((view.width, view.height), (PALETTE_WIDTH, PALETTE_HEIGHT));
    assert_eq!(view.dialog_label, "Search tabs");
    assert_eq!(view.selected_index, 3);
    assert_eq!(view.first_text_index, Some(0));
    assert_eq!(view.first_away_index, Some(2));
    assert_eq!(view.empty_message, None);

    match &view.items[0] {
        TabSearchItem::Text {
            row,
            sound,
            matches_badge,
            ..
        } => {
            assert_eq!(row.id, 2);
            assert_eq!(*sound, Some(SoundBadge::Muted));
            assert_eq!(matches_badge.as_deref(), Some("99+ matches"));
        }
        other => panic!("unexpected first item: {other:?}"),
    }
    assert_eq!(
        view.items[0].action("  cardamom  "),
        TabSearchAction::PickTab {
            id: 2,
            find: Some("cardamom".into()),
        }
    );

    // Unselected put-away shows kind word; selected put-away shows "Reopen".
    match &view.items[2] {
        TabSearchItem::Away {
            aria_label,
            status_label,
            selected,
            ..
        } => {
            assert!(!selected);
            assert_eq!(aria_label, "Cardamom Cake, closed");
            assert_eq!(*status_label, "Closed");
        }
        other => panic!("unexpected third item: {other:?}"),
    }
    match &view.items[3] {
        TabSearchItem::Away {
            aria_label,
            status_label,
            selected,
            ..
        } => {
            assert!(*selected);
            assert_eq!(aria_label, "Cardamom History, archived");
            assert_eq!(*status_label, "Reopen");
        }
        other => panic!("unexpected fourth item: {other:?}"),
    }
    assert_eq!(
        view.items[3].action("cardamom"),
        TabSearchAction::ReopenPutAway {
            key: "archived:4".into()
        }
    );
}

#[test]
fn distinguishes_short_and_word_search_empty_states_and_wraps_selection() {
    assert_eq!(
        tab_search_view("xy", 0, &[], &[], &[]).empty_message,
        Some("No matching tabs.")
    );
    assert_eq!(
        tab_search_view("xyz", 0, &[], &[], &[]).empty_message,
        Some("No tab has those words.")
    );
    assert_eq!(format_match_count(1), None);
    assert_eq!(format_match_count(4).as_deref(), Some("4 matches"));
    assert_eq!(format_match_count(99).as_deref(), Some("99+ matches"));
    assert_eq!(step_selection(0, 4, -1), 3);
    assert_eq!(step_selection(3, 4, 1), 0);
    assert_eq!(step_selection(0, 0, 1), 0);
}
