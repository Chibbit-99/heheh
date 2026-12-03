use scterra::memory::{
    MAX_MEMORY_CHARS, MAX_MEMORY_NOTES, MemoryNote, memory_prompt, remember_command,
};
use serde_json::json;

#[test]
fn prompt_is_empty_without_notes_and_keeps_each_note_on_one_line() {
    assert_eq!(memory_prompt::<&str>(&[]), "");
    assert!(memory_prompt(&["likes\ntabs"]).contains("- likes tabs"));
    assert_eq!(
        memory_prompt(&[" first\r\n\tline\u{feff}", "second\u{0085}raw"]),
        "\n\nThe person asked you to remember these notes. Use them when they're relevant, and don't mention them otherwise:\n-  first line \n- second\u{0085}raw"
    );
}

#[test]
fn remember_requires_the_exact_slash_command_and_nonempty_text() {
    assert_eq!(
        remember_command(" /remember I use pnpm "),
        Some("I use pnpm")
    );
    assert_eq!(
        remember_command("\u{feff}/ReMeMbEr\u{00a0}two\nlines\t"),
        Some("two\nlines")
    );
    for invalid in [
        "remember this",
        "/remember",
        "/remember   ",
        "/remembering something",
        "/remember\u{0085}not a separator",
        "prefix /remember note",
    ] {
        assert_eq!(remember_command(invalid), None, "{invalid}");
    }
}

#[test]
fn local_note_preserves_the_original_wire_contract_and_limits() {
    let saved = json!({ "id": "memory-1", "text": "User note", "createdAt": 1_234 });
    let note: MemoryNote = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(note.created_at, 1_234);
    assert!(memory_prompt(std::slice::from_ref(&note)).ends_with("- User note"));
    assert_eq!(serde_json::to_value(note).unwrap(), saved);
    assert_eq!(MAX_MEMORY_NOTES, 100);
    assert_eq!(MAX_MEMORY_CHARS, 500);
}
