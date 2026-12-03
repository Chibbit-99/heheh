use scterra::flags_page_view::{FlagsPageView, flags_page_view};

fn checked_ids(view: &FlagsPageView) -> Vec<&'static str> {
    view.groups
        .iter()
        .flat_map(|group| &group.rows)
        .filter_map(|row| row.checked.then_some(row.id))
        .collect()
}

#[test]
fn projects_the_original_groups_in_catalog_order() {
    let page = flags_page_view(&[], false);
    assert_eq!(page.groups[0].heading, None);
    assert_eq!(page.groups[1].heading, Some("Just for fun"));
    let ids = |group: usize| {
        page.groups[group]
            .rows
            .iter()
            .map(|row| row.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(0),
        ["no-gpu", "no-smooth-scrolling", "force-dark-pages"]
    );
    assert_eq!(
        ids(1),
        [
            "site-colours",
            "day-cycle",
            "aurora",
            "retro-screen",
            "wobbly-tabs",
            "clicky-keys",
            "download-sparkles",
            "snowfall",
            "starry-night",
            "rainbow-loading",
            "disco-accent",
            "neon-address-bar",
            "squishy-buttons",
            "typewriter",
        ]
    );
}

#[test]
fn copies_the_original_warning_name_and_description_as_plain_data() {
    let page = flags_page_view(&[], false);
    assert_eq!(
        page.notice,
        "Experimental switches. They may cause problems, and take effect after a restart."
    );
    let first = &page.groups[0].rows[0];
    assert_eq!(first.name, "Turn off hardware acceleration");
    assert_eq!(
        first.description,
        "Try this if pages flicker or the window draws incorrectly."
    );
    assert_eq!(page.groups[1].rows[0].name, "Site colours");
}

#[test]
fn checked_state_is_exact_membership_not_saved_order_or_multiplicity() {
    let page = flags_page_view(&["disco-accent", "no-gpu", "disco-accent", "future"], false);
    assert_eq!(checked_ids(&page), ["no-gpu", "disco-accent"]);
    assert_eq!(page.groups[0].rows.len(), 3);
    assert_eq!(page.groups[1].rows.len(), 14);
    assert!(checked_ids(&flags_page_view(&["NO-GPU", ""], false)).is_empty());
}

#[test]
fn restart_indication_depends_on_page_changes_not_the_enabled_set() {
    assert_eq!(flags_page_view(&["day-cycle"], false).restart_label, None);
    let changed_back = flags_page_view(&[], true);
    assert!(checked_ids(&changed_back).is_empty());
    assert_eq!(changed_back.restart_label, Some("Restart now"));
    assert_eq!(
        flags_page_view(&["no-gpu"], true).restart_label,
        Some("Restart now")
    );
}
