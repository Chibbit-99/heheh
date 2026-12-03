use scterra::tab_group_header::{
    FOLD_DELAY, FinishRename, Header, RENAME_LABEL, presentation, toggle_collapsed,
};
use std::time::Duration;

#[test]
fn single_click_waits_220_ms_and_only_folds_once() {
    let mut header = Header::default();
    assert_eq!(FOLD_DELAY, Duration::from_millis(220));
    assert!(header.click(Duration::ZERO, 1));
    assert!(!header.poll_fold(Duration::from_millis(219)));
    assert!(header.poll_fold(FOLD_DELAY));
    assert!(!header.poll_fold(FOLD_DELAY));

    let key_activation = Duration::from_secs(1);
    assert!(header.click(key_activation, 0));
    assert!(header.poll_fold(key_activation + FOLD_DELAY));
}

#[test]
fn double_click_and_context_rename_cancel_a_pending_fold() {
    let mut header = Header::default();
    assert!(header.click(Duration::ZERO, 1));
    assert!(!header.click(Duration::from_millis(100), 2));
    header.begin_rename("Work");
    assert_eq!(header.draft(), Some("Work"));
    assert!(!header.poll_fold(Duration::from_secs(1)));

    header.finish_rename(FinishRename::Cancel);
    let later = Duration::from_secs(5);
    assert!(header.click(later, 1));
    header.begin_rename("Family");
    assert_eq!(header.draft(), Some("Family"));
    assert!(!header.poll_fold(later + FOLD_DELAY));
}

#[test]
fn rename_only_saves_a_trimmed_changed_name_once() {
    let mut header = Header::default();
    assert_eq!(RENAME_LABEL, "Group name");

    for invalid in ["   ", "\u{feff}\u{2003}", " Work "] {
        header.begin_rename("Work");
        header.set_draft(invalid);
        assert_eq!(header.finish_rename(FinishRename::Save), None);
    }

    header.begin_rename("Work");
    header.set_draft("Discard this");
    assert_eq!(header.finish_rename(FinishRename::Cancel), None);

    header.begin_rename("Work");
    header.set_draft("\u{feff}School\u{00a0}");
    assert_eq!(
        header.finish_rename(FinishRename::Save).as_deref(),
        Some("School")
    );
    assert_eq!(header.finish_rename(FinishRename::Save), None);
    assert_eq!(header.draft(), None);
}

#[test]
fn rename_limit_counts_utf16_without_splitting_unicode() {
    let mut header = Header::default();
    header.begin_rename("Work");
    let ascii = "a".repeat(59);
    header.set_draft(&format!("{ascii}🙂!"));
    assert_eq!(header.draft(), Some(ascii.as_str()));

    let emoji = "🙂".repeat(30);
    header.set_draft(&format!("{emoji}!"));
    assert_eq!(header.draft(), Some(emoji.as_str()));
}

#[test]
fn toggling_removes_all_exact_matches_or_appends_at_end() {
    let mut names = vec!["A".into(), "a".into(), "B".into(), "A".into()];
    toggle_collapsed(&mut names, "A");
    assert_eq!(names, ["a", "B"]);
    toggle_collapsed(&mut names, "A");
    assert_eq!(names, ["a", "B", "A"]);
}

#[test]
fn collapsed_preview_has_at_most_three_icons_and_correct_accessible_copy() {
    let expanded = presentation("Work", 5, false);
    assert!(expanded.expanded);
    assert_eq!(expanded.tooltip, "Work");
    assert_eq!(expanded.preview_count, 0);
    assert!(!expanded.preview_overflow);
    let one = presentation("Work", 1, true);
    assert!(!one.expanded);
    assert_eq!(one.aria_label, "Work group, 1 tab");
    assert_eq!(one.tooltip, "Work: 1 tab");
    assert_eq!(one.preview_count, 1);
    assert_eq!(
        presentation("Work", 0, true).aria_label,
        "Work group, 0 tabs"
    );
    assert!(!presentation("Work", 3, true).preview_overflow);
    let many = presentation("Work", 4, true);
    assert_eq!(many.aria_label, "Work group, 4 tabs");
    assert_eq!(many.tooltip, "Work: 4 tabs");
    assert_eq!(many.preview_count, 3);
    assert!(many.preview_overflow);
}
