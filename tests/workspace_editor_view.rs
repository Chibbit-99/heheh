use scterra::tab_tools::schedule::WorkspaceSchedule;
use scterra::workspace_editor_view::{
    WORKSPACE_DAYS, WORKSPACE_NAME_MAX_LENGTH, WorkspaceEditorDraft, WorkspaceSavePayload,
};

#[test]
fn new_and_existing_workspace_drafts_validate_name_focus_and_schedule() {
    assert_eq!(WORKSPACE_DAYS[0], (1, "M", "Monday"));
    assert_eq!(WORKSPACE_DAYS[6], (0, "S", "Sunday"));

    let mut create = WorkspaceEditorDraft::new_workspace();
    let initial = create.view();
    assert_eq!(initial.dialog_label, "New workspace");
    assert_eq!(initial.submit_label, "Create");
    assert!(!initial.submit_enabled);
    assert_eq!(initial.max_length, WORKSPACE_NAME_MAX_LENGTH);
    assert_eq!(initial.schedule_tab_index, -1);
    assert!(!initial.can_remove);

    create.name = "  Study  ".into();
    create.focus = true;
    assert!(create.view().submit_enabled);
    assert_eq!(
        create.save_payload(),
        Some(WorkspaceSavePayload {
            id: None,
            name: "  Study  ".into(),
            focus: true,
            schedule: None,
        })
    );

    // Enabling schedule validates non-empty days and distinct from/to times.
    create.scheduled = true;
    assert_eq!(create.view().schedule_tab_index, 0);
    assert!(create.view().submit_enabled);
    create.set_to("09:00");
    assert!(!create.schedule_ready());
    assert_eq!(create.save_payload(), None);
    create.set_to("17:30");
    for day in [1, 2, 3, 4, 5] {
        create.toggle_day(day);
    }
    assert!(create.schedule.days.is_empty());
    assert!(!create.schedule_ready());
    create.toggle_day(6);
    create.toggle_day(0);
    assert!(create.schedule_ready());

    let edit = WorkspaceEditorDraft::existing(
        3,
        "Weekend",
        false,
        Some(WorkspaceSchedule {
            days: vec![6, 0],
            from: "10:00".into(),
            to: "18:00".into(),
        }),
        true,
    );
    let edit_view = edit.view();
    assert_eq!(edit_view.dialog_label, "Edit workspace");
    assert_eq!(edit_view.submit_label, "Save");
    assert!(edit_view.can_remove);
    assert!(edit_view.days[5].pressed);
    assert!(edit_view.days[6].pressed);
    assert!(!edit_view.days[0].pressed);
}
