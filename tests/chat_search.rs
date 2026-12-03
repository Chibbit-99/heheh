use scterra::chat_search::{
    BrowserChatText, CHAT_SEARCH_MAX_CANDIDATES, CHAT_TITLE_UNITS, browser_chat_title,
    search_browser_chats,
};
use scterra::reports::report::revise_report_prompt;

#[test]
fn titles_use_visible_user_text_and_original_fallbacks() {
    assert_eq!(browser_chat_title(None), "Chat");
    assert_eq!(browser_chat_title(Some("")), "Chat");
    assert_eq!(browser_chat_title(Some("\u{00A0}")), "");
    assert_eq!(
        browser_chat_title(Some("  My\u{FEFF} plan\n tonight \t")),
        "My plan tonight"
    );

    let prompt = revise_report_prompt("Fictional report", "Shorten the overview");
    let title = browser_chat_title(Some(&prompt));
    assert_eq!(title, "Change to “Fictional report”: Shorten the overview");
    assert!(!title.contains("Rewrite the report"));
}

#[test]
fn title_limit_is_utf16_safe() {
    assert_eq!(
        browser_chat_title(Some(&"😀".repeat(50)))
            .encode_utf16()
            .count(),
        CHAT_TITLE_UNITS
    );
    let title = format!("{}😀rest", "x".repeat(79));
    assert_eq!(browser_chat_title(Some(&title)), "x".repeat(79));
}

#[test]
fn requires_every_word_across_turns_and_keeps_input_order() {
    let chats = [
        BrowserChatText {
            id: "newer",
            turn_contents: &["Move the Blue BOOK", "later we search this CAFÉ"],
        },
        BrowserChatText {
            id: "café book blue",
            turn_contents: &["Café opens", "need blue but not the first term"],
        },
        BrowserChatText {
            id: "older",
            turn_contents: &["blue book", "Fictional café"],
        },
    ];
    assert_eq!(
        search_browser_chats(" Café blue BOOK ", &chats),
        ["newer", "older"]
    );
    assert!(search_browser_chats("a Z", &chats).is_empty());
    assert!(search_browser_chats(" \u{FEFF}\n", &chats).is_empty());
}

#[test]
fn uses_javascript_word_lengths_and_limits_to_first_eight() {
    let chats = [BrowserChatText {
        id: "1",
        turn_contents: &["red blue green gray pink brown orange black 😀"],
    }];
    assert_eq!(
        search_browser_chats(
            "r red blue green gray pink brown orange black purple",
            &chats
        ),
        ["1"]
    );
    assert_eq!(search_browser_chats("😀", &chats), ["1"]);
    assert!(search_browser_chats("É", &chats).is_empty());
    assert!(search_browser_chats("red\u{0085}blue", &chats).is_empty());
}

#[test]
fn prefilter_limit_counts_only_longest_word_hits_and_ties_keep_first() {
    let decoy = BrowserChatText {
        id: "decoy",
        turn_contents: &["glass"],
    };
    let matching = BrowserChatText {
        id: "full",
        turn_contents: &["glass rooms"],
    };
    let mut chats = vec![decoy; CHAT_SEARCH_MAX_CANDIDATES];
    chats.push(matching);
    assert!(search_browser_chats("glass rooms", &chats).is_empty());
    assert_eq!(search_browser_chats("rooms glass", &chats), ["full"]);
}
