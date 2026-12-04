use scterra::{
    assistant::{ChatMessage, Role, shared::SavedTurn},
    library::Chats,
    profile::Profile,
    reports::presets::{preset_by_id, preset_prompt},
};

fn turn(role: Role, content: impl Into<String>) -> SavedTurn {
    SavedTurn {
        message: ChatMessage::text(role, content),
        page_title: None,
        source: None,
        truncated: false,
        sources: Vec::new(),
    }
}

#[test]
fn titles_a_preset_chat_by_the_topic_not_the_hidden_instructions() {
    let mut chats = Chats::default();
    let prompt = preset_prompt(preset_by_id("swot").unwrap(), "Our bakery", false);
    chats.save("p", vec![turn(Role::User, prompt)], 1);
    assert_eq!(chats.list()[0].title, "SWOT analysis: Our bakery");
}

#[test]
fn saves_updates_lists_newest_first_deletes_and_clears() {
    let mut chats = Chats::default();
    let turns = vec![
        turn(Role::User, "A very long first question ".repeat(10)),
        turn(Role::Assistant, "Answer"),
    ];
    chats.save("a", turns.clone(), 1);
    chats.save("b", turns.clone(), 2);
    let mut updated = turns;
    updated.push(turn(Role::User, "More"));
    chats.save("a", updated, 3);
    assert_eq!(
        chats
            .list()
            .iter()
            .map(|chat| chat.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert!(chats.list()[0].title.encode_utf16().count() <= 80);
    assert_eq!(chats.get("a").unwrap().turns.len(), 3);
    assert!(chats.delete("a"));
    assert!(chats.get("a").is_none());
    assert!(!chats.delete("missing"));
    chats.clear();
    assert!(chats.list().is_empty());
}

#[test]
fn real_profile_reloads_preserve_displayed_turns_and_private_profiles_do_not_inherit_chats() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    let mut turns = vec![
        turn(Role::User, "Visible question"),
        turn(Role::Assistant, "Visible answer"),
    ];
    turns[0].page_title = Some("The visible page title".into());
    profile
        .data
        .library
        .chats
        .save("conversation", turns.clone(), 10);
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    let saved = profile.data.library.chats.get("conversation").unwrap();
    assert_eq!(saved.turns, turns);
    assert_eq!(saved.summary.updated_at, 10);
    assert_eq!(saved.summary.title, "Visible question");
    assert!(
        Profile::private(&profile.data)
            .data
            .library
            .chats
            .list()
            .is_empty()
    );
    profile.data.library.chats.delete("conversation");
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    assert!(
        Profile::open(directory.path().into())
            .unwrap()
            .data
            .library
            .chats
            .list()
            .is_empty()
    );
}

#[test]
fn old_profiles_default_to_an_empty_chat_store() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("profile.json"),
        r#"{"library":{"values":{"n":1}}}"#,
    )
    .unwrap();
    let profile = Profile::open(directory.path().into()).unwrap();
    assert!(profile.data.library.chats.list().is_empty());
    assert_eq!(
        profile.data.library.values.get("n"),
        Some(&serde_json::json!(1))
    );
}

#[test]
fn listings_are_bounded_without_deleting_older_chats() {
    let mut chats = Chats::default();
    for n in 0..205 {
        chats.save(&n.to_string(), vec![turn(Role::User, "Question")], n);
    }
    assert_eq!(chats.list().len(), 200);
    assert_eq!(chats.list()[0].id, "204");
    assert!(chats.get("0").is_some());
}

#[test]
fn titles_handle_missing_requests_whitespace_and_utf16_limits() {
    let mut chats = Chats::default();
    chats.save("no-user", vec![turn(Role::Assistant, "An answer")], 1);
    assert_eq!(chats.get("no-user").unwrap().summary.title, "Chat");
    chats.save(
        "spacing",
        vec![turn(Role::User, " \n First\tquestion  ")],
        2,
    );
    assert_eq!(
        chats.get("spacing").unwrap().summary.title,
        "First question"
    );
    chats.save("unicode", vec![turn(Role::User, "🦀".repeat(50))], 3);
    let title = &chats.get("unicode").unwrap().summary.title;
    assert_eq!(title.encode_utf16().count(), 80);
}

#[test]
fn searches_message_text_not_ids_page_titles_or_citation_metadata() {
    let mut chats = Chats::default();
    let mut visible = turn(Role::User, "one searchable phrase");
    visible.page_title = Some("secret metadata title".into());
    chats.save("metadata-id", vec![visible], 1);
    chats.save(
        "new",
        vec![turn(Role::User, "another searchable phrase")],
        2,
    );
    assert_eq!(chats.search("searchable phrase"), ["new", "metadata-id"]);
    assert!(chats.search("secret metadata").is_empty());
    assert!(chats.search("metadata-id").is_empty());
    assert!(chats.search("s").is_empty());
    assert!(chats.search("   ").is_empty());
}

#[test]
fn clearing_chat_history_survives_restart_without_removing_bookmarks() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    profile.toggle_bookmark("https://example.test/", "Keep this bookmark");
    profile
        .data
        .library
        .chats
        .save("a", vec![turn(Role::User, "First conversation")], 1);
    profile
        .data
        .library
        .chats
        .save("b", vec![turn(Role::User, "Second conversation")], 2);
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.library.chats.list().len(), 2);
    profile.data.library.chats.clear();
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert!(profile.data.library.chats.list().is_empty());
    assert_eq!(profile.data.bookmarks[0].title, "Keep this bookmark");
}

#[test]
fn search_prefilter_limit_applies_to_candidates_not_the_listing_limit() {
    let mut chats = Chats::default();
    chats.save("old", vec![turn(Role::User, "needle unique")], 0);
    for n in 1..=205 {
        chats.save(
            &n.to_string(),
            vec![turn(Role::User, "An unrelated discussion")],
            n,
        );
    }
    assert!(!chats.list().iter().any(|chat| chat.id == "old"));
    assert_eq!(chats.search("needle unique"), ["old"]);
    for n in 1..=205 {
        chats.save(
            &n.to_string(),
            vec![turn(Role::User, "needle without the second term")],
            n,
        );
    }
    assert!(
        chats.search("needle unique").is_empty(),
        "at most 200 newest candidates are searched"
    );
}
