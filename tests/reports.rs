use std::fs;

use scterra::reports::{
    chat_export::{chat_file_name, chat_markdown, save_note_to_folder},
    chat_extras::Turn,
    citation_navigation::same_page,
    diff::{BlockChange, change_counts, diff_reports},
    notes::{notes_outline, parse_notes},
    presets::{preset_by_id, preset_prompt, shown_preset_message, template_from},
    projects::{ArtifactKind, MAX_PROJECT_FILE_CHARS, ProjectPatch, ProjectsStore, chat_artifacts},
    questions::{parse_questions, question_answer_message, split_question},
    quiz::{card_key, quiz_csv, quiz_worksheet_html, schedule},
    report::{
        CONTINUE_PROMPT, REPAIR_PROMPT, ReportBlock, ReportSource, repair_json, replace_report,
        replies_reports, report_html, report_markdown, report_versions, revise_report_prompt,
        settle_reply, shown_message, split_reply, stitch_reply, to_report,
    },
    report_call::ReportCallText,
    slides::{Slide, report_slides},
};
use serde_json::{Value, json};

const VALID: &str = r#"{"title":"Plan","summary":"S","theme":"brief","blocks":[{"type":"heading","text":"One"},{"type":"paragraph","text":"Two"}]}"#;
fn fenced(json: &str) -> String {
    format!("```scterra-report\n{json}\n```")
}
fn turn(role: &str, content: impl Into<String>) -> Turn {
    Turn {
        role: role.to_owned(),
        content: content.into(),
        page_title: None,
        extra: Default::default(),
    }
}
fn reply(title: &str, summary: &str) -> String {
    fenced(
        &json!({"title":title,"summary":summary,"blocks":[{"type":"paragraph","text":"Body"}]})
            .to_string(),
    )
}
fn types(report: Vec<ReportBlock>) -> Vec<String> {
    report
        .iter()
        .map(|block| {
            serde_json::to_value(block).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

#[test]
fn splits_fenced_and_bare_reports_without_eating_other_text() {
    assert_eq!(split_reply("Hello", false).before, "Hello");
    let parts = split_reply(
        &format!("Here it is.\n\n{}\n\nAnything else?", fenced(VALID)),
        false,
    );
    assert_eq!(parts.before, "Here it is.");
    assert_eq!(parts.after, "Anything else?");
    let report = parts.report.unwrap();
    assert_eq!(report.title, "Plan");
    assert_eq!(report.theme, "brief");
    let bare = split_reply(&format!("Here it is.\n{VALID}"), true);
    assert_eq!(bare.before, "Here it is.");
    assert_eq!(bare.report.unwrap().title, "Plan");
    for raw in [
        format!("```scdelta-report\n{VALID}\n```"),
        format!("```scterra-report {VALID}```"),
        format!("Intro\n```json\n{VALID}\n```"),
        format!("~~~scterra-report\n{VALID}\n~~~"),
        format!("Intro\r\n```scterra-report\r\n{VALID}\r\n```\r\n"),
        format!("  ```SCTERRA-REPORT\n{VALID}\n  ```"),
        format!("Here it is.\n{VALID}"),
    ] {
        assert_eq!(
            split_reply(&raw, true).report.unwrap().title,
            "Plan",
            "{raw}"
        );
    }
    let code = "Example:\n```json\n{\"name\":\"x\"}\n```";
    assert_eq!(split_reply(code, true).before, code);
    let faulty = fenced("{not json");
    assert_eq!(
        split_reply(&format!("Before\n\n{faulty}"), true).unread,
        Some(faulty)
    );
    let literal = fenced(
        r#"{"title":"Code","blocks":[{"type":"paragraph","text":"Run ```npm test``` first"}]}"#,
    );
    assert_eq!(
        split_reply(&format!("{literal}\n\nDone."), true).after,
        "Done."
    );
}
#[test]
fn normalizes_informal_reports_and_leaves_unknown_blocks_out() {
    let report=to_report(r#"{"report":{"title":"**Plan**","theme":"missing","sections":[{"title":"Intro","bullets":["alpha",99]}, {"title":"More","text":"Plain\n- One\n- Two","stats":[["42%","share"]]}]}}"#,false).unwrap();
    assert_eq!(report.title, "Plan");
    assert_eq!(report.theme, "clean");
    assert_eq!(
        types(report.blocks),
        ["heading", "list", "heading", "paragraph", "list", "stats"]
    );
    let report=to_report(r#"{"title":"Table","blocks":[{"type":"unknown","text":"Hide"},{"type":"table","columns":["","Option"],"rows":[{"":"An empty header","Option":true}]},{"type":"test","questions":[{"q":"Q","a":"A"}]}]}"#,false).unwrap();
    assert_eq!(types(report.blocks.clone()), ["table", "quiz"]);
    assert_eq!(
        report.blocks[0],
        ReportBlock::Table {
            headers: vec!["".into(), "Option".into()],
            rows: vec![vec!["An empty header".into(), "true".into()]]
        }
    );
}
#[test]
fn repairs_raw_quotes_wrapping_comments_and_incomplete_json() {
    let json = r#"{"a":"x, \"y\": z","b":[1,2,{"c":null}]}"#;
    assert_eq!(
        serde_json::from_str::<Value>(&repair_json(json)).unwrap(),
        serde_json::from_str::<Value>(json).unwrap()
    );
    assert_eq!(
        serde_json::from_str::<Value>(&repair_json(r#"{"a":[1,{"b":"c"#)).unwrap(),
        json!({"a":[1,{"b":"c"}]})
    );
    assert_eq!(
        serde_json::from_str::<Value>(&repair_json(r#"{"a":1,"b":"#)).unwrap(),
        json!({"a":1})
    );
    for body in [
        "{“title”:“Plan”,“blocks”:[{“type”:“paragraph”,“text”:“Go”}]}".to_owned(),
        serde_json::to_string(&json!({"title":"Plan","blocks":[{"type":"paragraph","text":"Say \"hi\""}]}).to_string()).unwrap(),
        "{\"title\":\"Plan\",\"blocks\":[{\"type\":\"paragraph\",\"text\":\"a\nb\"},],}".to_owned(),
        r#"{"title":"Plan","blocks":[{"type":"paragraph","text":"He said "yes", 5 times"},{"type":"divider"}]}"#.to_owned(),
        "{\"title\":\"Plan\", // note\n\"blocks\":[{\"type\":\"divider\"}]}".to_owned(),
    ] {
        assert_eq!(split_reply(&fenced(&body),true).report.unwrap_or_else(|| panic!("{body}")).title,"Plan");
    }
}
#[test]
fn recovers_miscounted_closers_and_every_stream_cut_after_first_block() {
    let head = r#"{"title":"Study notes","theme":"notebook","blocks":[{"type":"heading","level":2,"text":"Key terms"},{"type":"table","headers":["Term","Definition"],"rows":[["Headway","Time between services."],["Social exclusion","Being cut off."]"#;
    let tail = r#",{"type":"heading","level":2,"text":"Practice questions"},{"type":"quiz","items":[{"question":"Why?","answer":"Because."}]}]}"#;
    for ending in ["]}]}", " ]}}", "]]]} ", "]}", "]]}}"] {
        for marks in ["```", "````"] {
            let parts = split_reply(
                &format!(
                    "Here are your notes.\n\n{marks}scterra-report\n{head}{ending}{tail}\n{marks}\n\nGood luck."
                ),
                true,
            );
            assert_eq!(
                types(parts.report.unwrap().blocks),
                ["heading", "table", "heading", "quiz"],
                "{ending}"
            );
            assert_eq!(parts.after, "Good luck.");
        }
    }
    let whole=json!({"title":"T","blocks":[{"type":"paragraph","text":"First."},{"type":"stats","items":[{"value":"42%","label":"share"},{"value":"1 in 5","label":"homes"}]},{"type":"list","ordered":false,"items":["One","Two"]},{"type":"table","headers":["A","B"],"rows":[["1","2"],["3","4"]]},{"type":"quiz","items":[{"question":"Q?","answer":"A."}]}]}).to_string();
    let first = whole.find("First.\"}").unwrap() + 8;
    for end in first..=whole.len() {
        let raw = &whole[..end];
        assert_eq!(
            split_reply(&format!("Intro\n\n```scterra-report\n{raw}"), true)
                .report
                .unwrap_or_else(|| panic!("Cut at {raw}"))
                .blocks[0],
            ReportBlock::Paragraph {
                text: "First.".to_owned()
            },
            "{raw}"
        );
    }
    let raw = r#"Intro
```scterra-report
{"title":"Plan","blocks":[{"type":"paragraph","text":"One"},{"type":"list","items":["a","b"#;
    let parts = split_reply(raw, false);
    assert!(parts.writing && parts.report.is_none());
    assert_eq!(parts.draft.unwrap().blocks.len(), 2);
    assert_eq!(split_reply(raw, true).report.unwrap().blocks.len(), 2);
}

#[test]
fn preserves_report_revisions_and_continuations() {
    let turns = vec![
        turn("user", "Notes please"),
        turn("assistant", reply("Buses", "One")),
        turn("user", revise_report_prompt("Buses", "shorter")),
        turn("assistant", reply("Buses, in brief", "Two")),
        turn("user", "And one on trains"),
        turn("assistant", reply("Trains", "One")),
        turn("user", revise_report_prompt("Buses, in brief", "longer")),
        turn("assistant", reply("Buses", "Three")),
    ];
    assert_eq!(
        report_versions(&turns, "Buses")
            .iter()
            .map(|version| version.title.as_str())
            .collect::<Vec<_>>(),
        ["Buses", "Buses, in brief", "Buses"]
    );
    assert_eq!(report_versions(&turns, "Buses, in brief").len(), 3);
    assert_eq!(report_versions(&turns, "Trains").len(), 1);
    let head = "Notes.\n\n```scterra-report\n{\"title\":\"T\",\"blocks\":[{\"type\":\"paragraph\",\"text\":\"One\"},{\"type\":\"par";
    let rest = "agraph\",\"text\":\"Two\"}]}\n```";
    let mut earlier = turn("assistant", head);
    earlier.page_title = Some("Source".to_owned());
    earlier.extra.insert("sources".into(), json!([1]));
    earlier.extra.insert("shared".into(), json!("earlier"));
    let mut continuation = turn("assistant", rest);
    continuation.extra.insert("shared".into(), json!("later"));
    let (settled, repair) =
        settle_reply(vec![earlier, turn("user", CONTINUE_PROMPT), continuation]);
    assert!(!repair);
    assert_eq!(settled.len(), 1);
    assert_eq!(settled[0].page_title.as_deref(), Some("Source"));
    assert_eq!(settled[0].extra["sources"], json!([1]));
    assert_eq!(settled[0].extra["shared"], json!("later"));
    let serialized = serde_json::to_value(&settled[0]).unwrap();
    assert_eq!(serialized["sources"], json!([1]));
    assert_eq!(
        serde_json::from_value::<Turn>(serialized).unwrap(),
        settled[0]
    );
    assert_eq!(
        split_reply(&settled[0].content, true)
            .report
            .unwrap()
            .blocks,
        [
            ReportBlock::Paragraph { text: "One".into() },
            ReportBlock::Paragraph { text: "Two".into() }
        ]
    );
    assert_eq!(
        stitch_reply(
            "The quick brown fox jumps over",
            " fox jumps over the lazy dog"
        ),
        "The quick brown fox jumps over the lazy dog"
    );
    assert!(settle_reply(vec![turn("assistant", fenced("nothing here"))]).1);
    let (settled, repair) = settle_reply(vec![
        turn("assistant", fenced("nothing here")),
        turn("user", REPAIR_PROMPT),
        turn("assistant", reply("Fixed", "")),
    ]);
    assert!(!repair);
    assert_eq!(replies_reports(&settled[0].content)[0].title, "Fixed");
    assert_eq!(shown_message(CONTINUE_PROMPT), "Continue");
    assert_eq!(shown_message(REPAIR_PROMPT), "Write that report again");
    let before = reply("First", "Original");
    let after = reply("Last", "Original");
    let old = split_reply(&after, true).report.unwrap();
    let new = split_reply(&reply("Last", "Edited"), true).report.unwrap();
    let replaced = replace_report(&format!("{before}\n\n{after}"), &old, &new).unwrap();
    assert_eq!(
        replies_reports(&replaced)
            .iter()
            .map(|report| report.summary.as_str())
            .collect::<Vec<_>>(),
        ["Original", "Edited"]
    );
}

#[test]
fn formats_report_html_markdown_slides_quizzes_and_notes() {
    let mut report=to_report(r#"{"title":"T <&>","summary":"S","blocks":[{"type":"heading","level":2,"text":"One"},{"type":"paragraph","text":"Body"},{"type":"quiz","items":[{"question":"Plain?","answer":"Yes"},{"question":"Why, \"really\"?","answer":"Line one\nLine two"}]}]}"#,false).unwrap();
    report.sources = Some(vec![ReportSource {
        n: 4,
        title: String::new(),
        url: "https://www.example.test/path".to_owned(),
    }]);
    let html = report_html(&report, ".x{color:red}");
    assert!(html.contains("<title>T &lt;&amp;&gt;</title>"));
    assert!(html.contains("<li value=\"4\"><span>example.test</span>"));
    assert!(html.contains("<details><summary>Plain?</summary><p>Yes</p></details>"));
    let markdown = report_markdown(&report);
    assert!(markdown.contains("1. **Plain?**\n   Answer: Yes"));
    assert!(markdown.contains("4. example.test <https://www.example.test/path>"));
    let slides = report_slides(&report);
    assert!(
        matches!(&slides[..],[Slide::Title {..},Slide::Text {title,..},Slide::Text {..}] if title=="One")
    );
    assert_eq!(
        quiz_csv(&report),
        "Plain?,Yes\r\n\"Why, \"\"really\"\"?\",\"Line one\nLine two\"\r\n"
    );
    assert!(quiz_worksheet_html(&report, "").contains("<h2>Answers</h2>"));
    assert_eq!(card_key("  Same \n Question? "), card_key("same question?"));
    let shown = schedule(None, true, 10);
    assert_eq!(shown.due, 86_400_010);
    assert_eq!(schedule(Some(&shown), false, 20).due, 20);
    let (outline, count) = notes_outline(&report);
    assert_eq!(count, 3);
    assert!(outline.contains("Slide 2\nOne\nBody"));
    assert_eq!(
        parse_notes(
            r#"```json
["**Speak**", "Next",]
```"#,
            3
        ),
        ["Speak", "Next", ""]
    );
}

#[test]
fn compares_drafts_and_displays_presets() {
    let make = |texts: &[&str]| {
        to_report(&json!({"title":"T","blocks":texts.iter().map(|text| json!({"type":"paragraph","text":text})).collect::<Vec<_>>()} ).to_string(),false).unwrap()
    };
    let diff = diff_reports(&make(&["a", "b", "c"]), &make(&["a", "B", "c", "d"]));
    assert_eq!(
        diff.changes,
        [
            None,
            Some(BlockChange::Removed),
            Some(BlockChange::Added),
            None,
            Some(BlockChange::Added)
        ]
    );
    assert_eq!(change_counts(&diff.changes).added, 2);
    assert_eq!(change_counts(&diff.changes).removed, 1);
    assert_eq!(
        diff.blocks
            .iter()
            .map(|block| match block {
                ReportBlock::Paragraph { text } => text.as_str(),
                _ => panic!("expected paragraph"),
            })
            .collect::<Vec<_>>(),
        ["a", "b", "B", "c", "d"]
    );
    let study = preset_by_id("study").unwrap();
    assert_eq!(
        shown_preset_message(&preset_prompt(study, "Study notes: Slide 1", false)).as_deref(),
        Some("Study notes: Slide 1")
    );
    assert_eq!(
        shown_message(&preset_prompt(study, "Buses", false)),
        "Study notes: Buses"
    );
    assert_eq!(
        shown_preset_message(&preset_prompt(study, "Buses", false)).as_deref(),
        Some("Study notes: Buses")
    );
    let template = template_from(&make(&["Private body text"]), "Template", 42);
    assert!(template.shape.contains("Open with a paragraph."));
    assert!(!template.shape.contains("Private body text"));
}

#[test]
fn reports_from_tool_calls_are_streamed_in_separate_fences() {
    let mut call = ReportCallText::default();
    let a = call.delta(0, r#"{"title":"A","#) + &call.delta(0, r#""blocks":[{"type":"divider"}]}"#);
    let b = call.delta(1, r#"{"title":"B","blocks":[{"type":"divider"}]}"#);
    let whole = call.whole(&json!({"title":"B"}));
    assert!(whole.is_empty());
    let text = a + &b + call.end();
    assert_eq!(
        replies_reports(&text)
            .iter()
            .map(|report| report.title.as_str())
            .collect::<Vec<_>>(),
        ["A", "B"]
    );
    let mut call = ReportCallText::default();
    let whole = call.whole(&json!({"title":"Plan","blocks":[{"type":"divider"}]}));
    assert_eq!(
        split_reply(&(whole + call.end()), true)
            .report
            .unwrap()
            .title,
        "Plan"
    );
    assert!(ReportCallText::default().end().is_empty());
    assert!(ReportCallText::default().whole(&Value::Null).is_empty());
}

#[test]
fn asks_browser_questions_and_exports_them_as_markdown() {
    let parsed=parse_questions(&json!({"questions":[{"question":"Which?","header":"Pick","options":["A",{"label":"B","description":"The second"},"A"],"multiSelect":true}]})).unwrap();
    assert_eq!(parsed[0].options.len(), 2);
    assert!(parsed[0].multi_select);
    assert_eq!(
        question_answer_message(&parsed, Some(&[vec!["B".to_owned()]])),
        "B"
    );
    assert!(parse_questions(&json!([{"question":""},5])).is_none());
    let raw = "I can plan either.\n\n```scterra-question\n{\"questions\":[{\"question\":\"Which trip?\",\"options\":[\"Weekend\",\"Week\"]}]}\n```";
    assert_eq!(split_question(raw).text, "I can plan either.");
    assert!(split_question(&raw[..raw.len() - 4]).writing);
    let turns = vec![
        turn("user", "Trip / What?"),
        turn("assistant", format!("{}\n\n{raw}", fenced(VALID))),
    ];
    assert_eq!(chat_file_name(&turns), "Trip What.md");
    let markdown = chat_markdown(&turns, "December 3, 2026 at 4:45 PM");
    assert!(markdown.contains("# Plan"));
    assert!(markdown.contains("**Which trip?**\n- Weekend\n- Week"));
    assert!(!markdown.contains("scterra-question"));
    let folder = tempfile::tempdir().unwrap();
    let date = jiff::civil::Date::new(2026, 12, 3).unwrap();
    let first = save_note_to_folder(folder.path(), "one", "Note", date).unwrap();
    let second = save_note_to_folder(folder.path(), "two", "Note", date).unwrap();
    assert_eq!(first.file_name().unwrap(), "2026-12-03 Note.md");
    assert_eq!(second.file_name().unwrap(), "2026-12-03 Note (2).md");
    assert_eq!(fs::read_to_string(first).unwrap(), "one");
}

#[test]
fn projects_persist_metadata_and_only_accept_bounded_text() {
    let folder = tempfile::tempdir().unwrap();
    let db = folder.path().join("projects.json");
    let mut store = ProjectsStore::open(&db, 1).unwrap();
    let first = store.create("  Kitchen\nrenovation ", 10).unwrap();
    let second = store.create("", 11).unwrap();
    assert_eq!(second.name, "Untitled project");
    let patch: ProjectPatch = serde_json::from_value(
        json!({"name":42,"instructions":"Use metric.","description":"The\nnew kitchen"}),
    )
    .unwrap();
    let updated = store.update(&first.id, &patch, 12).unwrap();
    assert_eq!(updated.name, "Kitchen renovation");
    assert_eq!(updated.description, "The new kitchen");
    assert_eq!(store.list()[0].id, first.id);
    let brief = folder.path().join("brief.md");
    let photo = folder.path().join("photo.png");
    let huge = folder.path().join("huge.txt");
    fs::write(&brief, "# Brief\nKeep it short.").unwrap();
    fs::write(&photo, b"\x89PNG\0\0\0\x01").unwrap();
    fs::write(&huge, "x".repeat(MAX_PROJECT_FILE_CHARS + 1)).unwrap();
    let mut result = store
        .add_files(
            &first.id,
            &[
                brief.clone(),
                photo,
                huge,
                folder.path().join("missing.txt"),
            ],
            13,
        )
        .unwrap();
    result.skipped.sort();
    assert_eq!(result.skipped, ["huge.txt", "missing.txt", "photo.png"]);
    assert!(
        result
            .project
            .prompt()
            .contains("<file name=\"brief.md\">\n# Brief")
    );
    assert!(
        result
            .project
            .prompt()
            .contains("<instructions>\nUse metric.")
    );
    fs::write(&brief, "Second version").unwrap();
    assert_eq!(
        store
            .add_files(&first.id, &[brief], 14)
            .unwrap()
            .project
            .files[0]
            .content,
        "Second version"
    );
    let mut restored = ProjectsStore::open(db, 20).unwrap();
    assert_eq!(restored.get(&first.id).unwrap().files.len(), 1);
    assert!(
        restored
            .remove_file(&first.id, "brief.md", 21)
            .unwrap()
            .files
            .is_empty()
    );
    restored.delete(&second.id).unwrap();
    assert_eq!(restored.list().len(), 1);
    assert!(
        restored
            .update("nope", &ProjectPatch::default(), 22)
            .is_err()
    );
}
#[test]
fn projects_keep_newest_reports_and_files_from_chat() {
    let turns = [
        turn("user", "plan it"),
        turn("assistant", reply("Lisbon plan", "First go")),
        turn("assistant", reply("Lisbon plan", "Second go")),
        turn(
            "assistant",
            "Here:\n````scterra-file name=\"index.html\"\n<h1>Hi there</h1>\n````",
        ),
    ];
    let found = chat_artifacts("c1", "Trip", 5, &turns, Some("p1"));
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].preview, "Second go");
    assert_eq!(found[0].project.as_deref(), Some("p1"));
    assert_eq!(found[0].chat_id.as_deref(), Some("c1"));
    assert_eq!(found[0].chat_title.as_deref(), Some("Trip"));
    assert_eq!(found[1].kind, ArtifactKind::File);
    assert_eq!(found[1].title, "index.html");
    assert_eq!(found[1].preview, "<h1>Hi there</h1>");
}

#[test]
fn citation_navigation_reuses_a_page_when_only_position_changed() {
    assert!(same_page(
        "https://example.test/watch?v=one&t=1#foo",
        "https://example.test/watch?v=one&t=12#bar"
    ));
    assert!(!same_page(
        "https://example.test/watch?v=one",
        "https://example.test/watch?v=two"
    ));
    assert!(!same_page(
        "https://example.test/watch?v=one",
        "https://example.test/watch-other?v=one"
    ));
    assert!(!same_page("https://example.test/watch", "fail"));
}

#[test]
fn diagnostic_log_scrubs_private_details_and_requires_opt_in() {
    use scterra::reports::diagnostics::{CrashKind, ReportEnvironment, ReportPayload, Reporter};
    let mut logger = Reporter::default();
    let environment = ReportEnvironment {
        version: "1".into(),
        electron: "2".into(),
        platform: "linux".into(),
        arch: "x64".into(),
    };
    assert!(logger.start(1).is_none());
    assert!(logger.usage_payload(1, false, &environment).is_none());
    let entry = logger.record(
        2,
        CrashKind::Exception,
        "TypeError",
        Some("TypeError: secret\n    at f (/home/alex/x/a.js:1:1)"),
    );
    assert_eq!(entry.stack.as_deref(), Some("at f (a.js:1:1)"));
    assert_eq!(logger.list(), std::slice::from_ref(&entry));
    assert!(ReportPayload::crash(&entry, false, &environment).is_none());
    let sent =
        serde_json::to_value(ReportPayload::crash(&entry, true, &environment).unwrap()).unwrap();
    assert_eq!(
        sent,
        json!({"type":"crash","version":"1","electron":"2","platform":"linux","arch":"x64","kind":"exception","reason":"TypeError","stack":"at f (a.js:1:1)"})
    );
    assert!(logger.usage_payload(2, true, &environment).is_some());
    assert!(logger.usage_payload(3, true, &environment).is_none());
    let mut next: Reporter =
        serde_json::from_value(serde_json::to_value(&logger).unwrap()).unwrap();
    assert_eq!(next.start(4).unwrap().reason, "unclean-exit");
    next.finish();
    assert!(next.start(5).is_none());
}

#[test]
fn diagnostic_log_keeps_fifty_newest_and_clears() {
    use scterra::reports::diagnostics::{CrashKind, Reporter, scrub_stack};
    // Windows paths, file URLs and the eight-frame limit match the original.
    assert_eq!(
        scrub_stack(Some(
            "Error: x\n    at f (C:\\Users\\alex\\a.js:1:1)\n    at g (file:///home/alex/b.js:2:2)"
        ))
        .as_deref(),
        Some("at f (a.js:1:1)\nat g (b.js:2:2)")
    );
    assert_eq!(scrub_stack(Some("Error: only a message")), None);
    assert_eq!(scrub_stack(None), None);
    let many = (0..10)
        .map(|i| format!("    at f{i} (/tmp/a.js:{i}:1)"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        scrub_stack(Some(&many)).unwrap().lines().count(),
        8,
        "keeps at most eight frames"
    );
    let mut logger = Reporter::default();
    for i in 0..60 {
        logger.record(i, CrashKind::Page, &format!("crash {i}"), None);
    }
    assert_eq!(logger.list().len(), 50);
    assert_eq!(logger.list()[0].reason, "crash 59");
    assert_eq!(logger.list()[49].reason, "crash 10");
    logger.clear();
    assert!(logger.list().is_empty());
    // A clean start after finish records nothing.
    assert!(logger.start(100).is_none());
    logger.finish();
    assert!(logger.start(101).is_none());
}

#[test]
#[cfg(feature = "desktop")]
fn recap_handoff_only_uses_allowed_history_and_unread_items() {
    use jiff::tz::TimeZone;
    use scterra::{
        recap::{RecapReadingItem, RecapSpan, RecapVisit},
        reports::recap_flow::prepare_recap,
    };
    let mut prompt = String::new();
    let now = 120_000_000;
    let blocked = vec!["private.test".into()];
    assert!(prepare_recap(
        now,
        RecapSpan::Yesterday,
        &TimeZone::UTC,
        &blocked,
        |range, limit| {
            assert_eq!((range.after, range.before), (0, 86_400_000));
            assert_eq!(limit, 480);
            vec![
                RecapVisit {
                    title: "Allowed",
                    url: "https://allowed.test/",
                    last_visit: 1000,
                },
                RecapVisit {
                    title: "Private",
                    url: "https://private.test/",
                    last_visit: 2000,
                },
            ]
        },
        || vec![
            RecapReadingItem {
                title: "Private unread",
                url: "https://private.test/unread"
            },
            RecapReadingItem {
                title: "Allowed unread",
                url: "https://allowed.test/unread"
            }
        ],
        |pending| prompt = pending
    ));
    assert!(prompt.contains("Allowed unread"));
    assert!(!prompt.contains("private.test"));
    assert!(!prepare_recap(
        now,
        RecapSpan::Yesterday,
        &TimeZone::UTC,
        &blocked,
        |_, _| vec![],
        || panic!("No unread needed"),
        |_| panic!("No recap available")
    ));
}

#[test]
fn report_export_validates_renderer_input_and_metadata() {
    use scterra::reports::export::{ReportExport, ReportSave};
    assert!(ReportSave::read(&[json!("Example"), json!("exe"), json!("bad")]).is_none());
    let body=json!({
        "title":"Slides", "blocks":[{"type":"divider"}], "speakerNotes":true,
        "sources":[{"n":1,"title":"One","url":"https://example.test/page"},{"n":2,"url":"file:///path"}]
    }).to_string();
    let args = [json!("Talk / 1!"), json!("pptx"), json!(body)];
    let request = ReportSave::read(&args).unwrap();
    assert_eq!(request.default_filename(), "Talk  1.pptx");
    let Some(ReportExport::Slides {
        report,
        notes: true,
    }) = request.payload()
    else {
        panic!("Expected slides and notes")
    };
    assert_eq!(report.sources.unwrap().len(), 1);
}

#[test]
fn original_browser_question_suite_handles_bare_incomplete_and_malformed_blocks() {
    let bare = parse_questions(&json!("Tabs or spaces?")).unwrap();
    assert_eq!(bare[0].question, "Tabs or spaces?");
    assert_eq!(bare[0].header, "Tabs or");
    assert!(bare[0].options.is_empty());
    assert!(!bare[0].multi_select);
    let many = (0..9).map(|i| json!(format!("Q{i}?"))).collect::<Vec<_>>();
    assert_eq!(parse_questions(&json!(many)).unwrap().len(), 4);
    let reply = "I can plan either.\n\n```scterra-question\n{\"questions\":[{\"question\":\"Which trip?\",\"options\":[\"Weekend\",\"Week\"]}]}\n```";
    let parsed = split_question(reply);
    assert_eq!(parsed.text, "I can plan either.");
    assert_eq!(
        parsed.questions.unwrap()[0]
            .options
            .iter()
            .map(|option| option.label.as_str())
            .collect::<Vec<_>>(),
        ["Weekend", "Week"]
    );
    let pending = split_question(&reply[..reply.len() - 4]);
    assert_eq!(pending.text, "I can plan either.");
    assert!(pending.questions.is_none() && pending.writing);
    let broken = "Hm.\n```scterra-question\n{nope\n```";
    let parts = split_question(broken);
    assert_eq!(parts.text, broken);
    assert!(parts.questions.is_none() && !parts.writing);
    let parts = split_question("Plain answer.");
    assert_eq!(parts.text, "Plain answer.");
    assert!(parts.questions.is_none() && !parts.writing);
    let qs = parse_questions(&json!([
        {"question":"Trip?", "header":"Trip", "options":["Weekend"]},
        {"question":"Budget?", "header":"Budget", "options":["Low"]}
    ]))
    .unwrap();
    assert_eq!(
        question_answer_message(&qs, Some(&[vec!["Weekend".into()], vec![]])),
        "**Trip:** Weekend\n**Budget:** your call"
    );
    assert_eq!(
        question_answer_message(
            &qs[..1],
            Some(&[vec!["Weekend".into(), "Somewhere warm".into()]])
        ),
        "Weekend, Somewhere warm"
    );
    assert!(question_answer_message(&qs, None).contains("Go with what you think is best"));
}

#[test]
fn original_project_prompt_fixture_quotes_file_names_and_counts_knowledge() {
    use scterra::reports::projects::{Project, ProjectFile};
    let mut project = Project {
        id: "p1".into(),
        name: "Kitchen".into(),
        description: String::new(),
        instructions: "Answer in metric.".into(),
        files: vec![ProjectFile {
            name: "plan \"v2\".md".into(),
            content: "Bench 2.4 m".into(),
            added_at: 1,
        }],
        created_at: 0,
        updated_at: 0,
    };
    let prompt = project.prompt();
    assert!(prompt.contains("project \"Kitchen\""));
    assert!(prompt.contains("<instructions>\nAnswer in metric.\n</instructions>"));
    assert!(prompt.contains("<file name=\"plan 'v2'.md\">\nBench 2.4 m\n</file>"));
    project.name = "Empty".into();
    project.instructions = "  ".into();
    project.files.clear();
    assert!(!project.prompt().contains("<instructions>"));
    project.files = vec![
        ProjectFile {
            name: "a".into(),
            content: "abc".into(),
            added_at: 1,
        },
        ProjectFile {
            name: "b".into(),
            content: "de".into(),
            added_at: 1,
        },
    ];
    assert_eq!(project.knowledge_chars(), 5);
}

#[test]
fn release055_recovers_original_report_shapes_and_live_drafts() {
    let curly = split_reply(
        &fenced("{“title”:“Plan”,“blocks”:[{“type”:“paragraph”,“text”:“Go”}]}"),
        true,
    )
    .report
    .unwrap();
    assert_eq!(curly.blocks, [ReportBlock::Paragraph { text: "Go".into() }]);
    let inner =
        json!({"title":"Plan","blocks":[{"type":"paragraph","text":"Say \"hi\""}]}).to_string();
    let wrapped = split_reply(&fenced(&serde_json::to_string(&inner).unwrap()), true)
        .report
        .unwrap();
    assert_eq!(
        wrapped.blocks,
        [ReportBlock::Paragraph {
            text: "Say \"hi\"".into()
        }]
    );
    let arbitrary_first_key = "Here.\n```json\n{\"type\":\"report\",\"id\":7,\"title\":\"Plan\",\"blocks\":[{\"type\":\"divider\"}]}\n```";
    assert_eq!(
        split_reply(arbitrary_first_key, true).report.unwrap().title,
        "Plan"
    );
    assert!(
        split_reply(
            "```json\n{\"name\":\"pkg\",\"scripts\":{\"test\":\"vitest\"}}\n```",
            true
        )
        .report
        .is_none()
    );
    let broken = r#"{"title":"T","blocks":[{"type":"paragraph","text":"He said "yes", 5 times"},{"type":"divider"}]}"#;
    let parsed = split_reply(&fenced(broken), true).report.unwrap();
    assert_eq!(
        parsed.blocks,
        [
            ReportBlock::Paragraph {
                text: "He said \"yes\", 5 times".into()
            },
            ReportBlock::Divider
        ]
    );
    let whole = r#"{"title":"Plan","summary":"S","blocks":[{"type":"paragraph","text":"First."},{"type":"list","items":["a","b"]}]}"#;
    let cut = whole.find("\"list\"").unwrap() + 20;
    let parts = split_reply(
        &format!("Intro\n\n```scterra-report\n{}", &whole[..cut]),
        false,
    );
    assert_eq!(parts.before, "Intro");
    assert!(parts.writing && parts.report.is_none());
    let draft = parts.draft.unwrap();
    assert_eq!(draft.title, "Plan");
    assert_eq!(
        draft.blocks,
        [
            ReportBlock::Paragraph {
                text: "First.".into()
            },
            ReportBlock::List {
                items: vec!["a".into()],
                ordered: false
            }
        ]
    );
    assert!(split_reply(&fenced(whole), true).draft.is_none());
    let early = split_reply("```scterra-report\n{\"title\":\"Plan\",\"blo", false);
    assert!(early.writing && early.report.is_none() && early.draft.is_none());
}

#[test]
fn release055_continuation_repair_and_identical_diffs() {
    let head = "Notes.\n\n```scterra-report\n{\"title\":\"T\",\"blocks\":[{\"type\":\"paragraph\",\"text\":\"One\"},{\"type\":\"par";
    let rest = "agraph\",\"text\":\"Two\"}]}\n```";
    assert_eq!(
        stitch_reply(head, &format!("```scterra-report\n{rest}")),
        format!("{head}{rest}")
    );
    assert_eq!(stitch_reply("One. ", "Two."), "One. Two.");
    let broken = fenced("nothing here");
    let twice = fenced("still nothing");
    let (settled, repair) = settle_reply(vec![
        turn("user", "Notes"),
        turn("assistant", &broken),
        turn("user", REPAIR_PROMPT),
        turn("assistant", &twice),
    ]);
    assert!(!repair);
    assert_eq!(settled.len(), 2);
    assert_eq!(settled[1].content, twice);
    let (settled, _) = settle_reply(vec![
        turn("user", "Notes"),
        turn("assistant", head),
        turn("user", CONTINUE_PROMPT),
        turn("assistant", ""),
    ]);
    assert_eq!(settled.len(), 2);
    assert_eq!(settled[1].content, head);
    assert!(!settle_reply(vec![turn("user", "Hi"), turn("assistant", "Hello")]).1);
    let report = to_report(
        &json!({"title":"T","blocks":[{"type":"paragraph","text":"a"}]}).to_string(),
        false,
    )
    .unwrap();
    let counts = change_counts(&diff_reports(&report, &report).changes);
    assert_eq!((counts.added, counts.removed), (0, 0));
}

#[test]
fn release055_original_slides_fixture() {
    let notes = to_report(&json!({"title":"T","summary":"S","theme":"clean","blocks":[
        {"type":"heading","level":2,"text":"One"},
        {"type":"paragraph","text":"Body"},
        {"type":"quiz","items":[{"question":"Plain?","answer":"Yes"},{"question":"Why, \"really\"?","answer":"Line one\nLine two"}]}
    ]}).to_string(), false).unwrap();
    assert!(
        matches!(&report_slides(&notes)[..], [Slide::Title {title, ..}, Slide::Text {title: section, ..}] if title == "T" && section == "One")
    );
    assert_eq!(
        quiz_csv(&notes),
        "Plain?,Yes\r\n\"Why, \"\"really\"\"?\",\"Line one\nLine two\"\r\n"
    );
}

#[test]
fn original_report_normalization_fixtures() {
    let report = to_report(
        &json!({"blocks":[
            {"type":"h3","content":"Head"}, {"type":"text","content":"Body"},
            {"type":"numbered_list","items":[{"text":"One"}]}, {"type":"note","text":"Careful"},
            {"type":"table","columns":["A","B"],"rows":[{"A":1,"B":"x"}]}
        ]})
        .to_string(),
        false,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([
            {"type":"heading","text":"Head","level":3}, {"type":"paragraph","text":"Body"},
            {"type":"list","items":["One"],"ordered":true}, {"type":"callout","text":"Careful"},
            {"type":"table","headers":["A","B"],"rows":[["1","x"]]}
        ])
    );
    let report = to_report(r#"{"blocks":[{"type":"html","text":"<script>"},{"type":"paragraph","text":"A **bold** and `code` word","style":"color:red"}],"css":"x"}"#, false).unwrap();
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([{"type":"paragraph","text":"A bold and code word"}])
    );
    let report = to_report(r#"{"theme":"neon","blocks":[{"type":"divider"}]}"#, false).unwrap();
    assert_eq!(report.title, "Report");
    assert_eq!(report.theme, "clean");
    assert!(to_report(r#"{"blocks":[{"type":"nope"}]}"#, false).is_none());
    assert!(to_report("nope", false).is_none());
    let report = to_report(r#"{"blocks":[{"type":"list","items":["a",2,""]},{"type":"table","headers":["h"],"rows":[["c",1],"x"]}]}"#, false).unwrap();
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([
            {"type":"list","items":["a","2"],"ordered":false},
            {"type":"table","headers":["h"],"rows":[["c","1"]]}
        ])
    );
}

#[test]
fn original_nested_report_shapes_and_rich_blocks() {
    let report = to_report(&json!({"title":"T","blocks":[
        {"type":"section","title":"Key concepts","blocks":[{"heading":"Access","text":"Reaching places."}]},
        {"headers":["Term","Meaning"],"rows":[["Headway","Time between buses"]]}
    ]}).to_string(), false).unwrap();
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([
            {"type":"heading","text":"Key concepts","level":2},
            {"type":"heading","text":"Access","level":3},
            {"type":"paragraph","text":"Reaching places."},
            {"type":"table","headers":["Term","Meaning"],"rows":[["Headway","Time between buses"]]}
        ])
    );
    let report = to_report(
        &json!({"kind":"SWOT analysis","title":"T","theme":"modern","blocks":[
            {"type":"stats","items":[{"value":"42%","label":"share"},["3","stores"]]},
            {"type":"milestones","items":[{"date":"2024","event":"Launch"}]},
            {"type":"pros_cons","pros":["Fast"],"cons":[{"text":"Pricey"}]},
            {"type":"swot","items":[{"title":"Strengths","text":"Brand"}]},
            {"type":"steps","items":["Just text"]}, {"type":"stats","items":[]}
        ]})
        .to_string(),
        false,
    )
    .unwrap();
    assert_eq!(report.kind.as_deref(), Some("SWOT analysis"));
    assert_eq!(report.theme, "modern");
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([
            {"type":"stats","items":[{"value":"42%","label":"share"},{"value":"3","label":"stores"}]},
            {"type":"timeline","items":[{"when":"2024","text":"Launch"}]},
            {"type":"proscons","pros":["Fast"],"cons":["Pricey"]},
            {"type":"cards","items":[{"title":"Strengths","text":"Brand"}]},
            {"type":"steps","items":[{"title":"","text":"Just text"}]}
        ])
    );
}

#[test]
fn original_report_alternate_shapes_keep_content_in_reading_order() {
    let slides = json!({"title":"Study Notes: Limited Public Transport","summary":"Notes.","theme":"notebook","slides":[
        {"title":"Slide 1: Define the issue","content":[{"type":"callout","text":"Big idea"},{"type":"paragraph","text":"Definition"}]},
        {"title":"Slide 2: In the chosen location","points":["Bus every 40 minutes","No trains"],"stats":[{"value":"38%","label":"have no stop nearby"}]}
    ]});
    let report = split_reply(
        &format!("Here is your study notes report.\n\n```json\n{slides}\n```"),
        true,
    )
    .report
    .unwrap();
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([
            {"type":"heading","text":"Slide 1: Define the issue","level":2},
            {"type":"callout","text":"Big idea"}, {"type":"paragraph","text":"Definition"},
            {"type":"heading","text":"Slide 2: In the chosen location","level":2},
            {"type":"list","items":["Bus every 40 minutes","No trains"],"ordered":false},
            {"type":"stats","items":[{"value":"38%","label":"have no stop nearby"}]}
        ])
    );
    let keyed = json!({"report":{"title":"T","key_ideas":["One","Two"],"whenItBegan":"It grew.\n- In 1990\n- Again in 2010"}});
    let report = split_reply(&format!("```json\n{keyed}\n```"), true)
        .report
        .unwrap();
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([
            {"type":"heading","text":"Key ideas","level":2}, {"type":"list","items":["One","Two"],"ordered":false},
            {"type":"heading","text":"When it began","level":2}, {"type":"paragraph","text":"It grew."},
            {"type":"list","items":["In 1990","Again in 2010"],"ordered":false}
        ])
    );
    let report = to_report(&json!({"title":"T","concepts":[{"title":"Access","text":"a"},{"title":"Equity","text":"b"}]}).to_string(), false).unwrap();
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([
            {"type":"heading","text":"Concepts","level":2}, {"type":"cards","items":[{"title":"Access","text":"a"},{"title":"Equity","text":"b"}]}
        ])
    );
    let report = to_report(
        r#"{"blocks":[{"type":"html","text":"<b>"},{"type":"section","text":"Intro"}]}"#,
        false,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(report.blocks).unwrap(),
        json!([{"type":"heading","text":"Intro","level":2}])
    );
}

#[test]
fn original_report_export_and_multireport_edit_fixtures() {
    let report = to_report(&json!({"title":"Plan","summary":"Short.","theme":"clean","blocks":[
        {"type":"heading","level":3,"text":"Steps"}, {"type":"list","ordered":true,"items":["One","Two"]},
        {"type":"table","headers":["A|B"],"rows":[["line\nbreak"]]}, {"type":"callout","text":"Careful"},
        {"type":"spacer"}, {"type":"divider"}
    ]}).to_string(), false).unwrap();
    assert_eq!(
        report_markdown(&report),
        "# Plan\n\nShort.\n\n### Steps\n\n1. One\n2. Two\n\n| A\\|B |\n| --- |\n| line break |\n\n> Careful\n\n---\n"
    );
    let report = to_report(&json!({"title":"<script>alert(1)</script>","summary":"A & B","blocks":[{"type":"paragraph","text":"<img src=x onerror=alert(1)>"}]}).to_string(), false).unwrap();
    let html = report_html(&report, "");
    assert!(!html.contains("<script>"));
    assert!(!html.contains("<img"));
    assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
    assert!(html.contains("A &amp; B"));
    assert!(html.contains("default-src 'none'"));
    let one = to_report(
        r#"{"title":"One","blocks":[{"type":"paragraph","text":"a"}]}"#,
        false,
    )
    .unwrap();
    let two = to_report(
        r#"{"title":"Two","blocks":[{"type":"paragraph","text":"b"}]}"#,
        false,
    )
    .unwrap();
    let edited = to_report(
        r#"{"title":"Two","blocks":[{"type":"paragraph","text":"changed"}]}"#,
        false,
    )
    .unwrap();
    let input = format!(
        "Intro\n\n{}\n\nMiddle\n\n{}\n\nEnd",
        fenced(&serde_json::to_string(&one).unwrap()),
        fenced(&serde_json::to_string(&two).unwrap())
    );
    let next = replace_report(&input, &two, &edited).unwrap();
    let first = split_reply(&next, true);
    assert_eq!(first.before, "Intro");
    assert_eq!(first.report, Some(one.clone()));
    let second = split_reply(&first.after, true);
    assert_eq!(
        (second.before.as_str(), second.after.as_str()),
        ("Middle", "End")
    );
    assert_eq!(second.report, Some(edited));
    assert!(replace_report("No report here", &one, &two).is_none());
}

#[test]
fn original_report_stream_and_invalid_json_boundaries() {
    let plain = split_reply("Hello", false);
    assert_eq!(
        (plain.before.as_str(), plain.after.as_str(), plain.writing),
        ("Hello", "", false)
    );
    assert!(plain.report.is_none());
    let raw = "Intro\n```scterra-report\n{\"title\":\"Pl";
    let parts = split_reply(raw, false);
    assert_eq!(parts.before, "Intro");
    assert!(parts.writing && parts.report.is_none());
    let code = "Config:\n```json\n{\"title\": nope}\n```";
    let parts = split_reply(code, true);
    assert_eq!(parts.before, code);
    assert!(parts.report.is_none() && !parts.writing);
    let cut = "Intro\n```scterra-report\n{\"title\":\"Plan\",\"blocks\":[{\"type\":\"paragraph\",\"text\":\"One\"},{\"type\":\"list\",\"items\":[\"a\",\"b";
    let parts = split_reply(cut, true);
    assert!(!parts.writing);
    assert_eq!(
        parts.report.unwrap().blocks,
        [
            ReportBlock::Paragraph { text: "One".into() },
            ReportBlock::List {
                items: vec!["a".into(), "b".into()],
                ordered: false
            },
        ]
    );
    assert!(!split_reply("```scterra-report\n", true).writing);
    let quote = fenced(r#"{"title":"Plan","blocks":[{"type":"paragraph","text":"say "hi" now"}]}"#);
    assert_eq!(split_reply(&quote, true).report.unwrap().title, "Plan");
    let apostrophe = fenced("{\"title\":\"It\\'s\",\"blocks\":[{\"type\":\"divider\"}]}");
    assert_eq!(split_reply(&apostrophe, true).report.unwrap().title, "It's");
}

#[test]
fn original_miscounted_brackets_preserve_tables_and_following_text() {
    let head = r#"{"title":"Study notes","theme":"notebook","blocks":[{"type":"heading","level":2,"text":"Key terms"},{"type":"table","headers":["Term","Definition"],"rows":[["Headway","Time between services."],["Social exclusion","Being cut off."]"#;
    let tail = r#",{"type":"heading","level":2,"text":"Practice questions"},{"type":"quiz","items":[{"question":"Why?","answer":"Because."}]}]}"#;
    let all = ["heading", "table", "heading", "quiz"];
    for (closers, marks) in [
        ("]}]}", "```"),
        ("]}}", "````"),
        ("]]]}", "```"),
        ("]}", "````"),
        ("]]}}", "```"),
    ] {
        let text = format!(
            "Here are your notes.\n\n{marks}scterra-report\n{head}{closers}{tail}\n{marks}\n\nGood luck."
        );
        let parts = split_reply(&text, true);
        assert_eq!(parts.before, "Here are your notes.");
        assert_eq!(parts.after, "Good luck.");
        let report = parts.report.unwrap();
        assert_eq!(types(report.blocks.clone()), all);
        assert_eq!(
            serde_json::to_value(&report.blocks[1]).unwrap()["rows"],
            json!([
                ["Headway", "Time between services."],
                ["Social exclusion", "Being cut off."]
            ])
        );
    }
    for text in [
        format!("Notes:\n\n{head}]}}]}}{tail}"),
        format!("Notes:\n\n```json\n{head}]}}}}{tail}\n```"),
    ] {
        assert_eq!(types(split_reply(&text, true).report.unwrap().blocks), all);
    }
    let arriving = format!("```scterra-report\n{head}]}}]}}{}", &tail[..40]);
    let pending = split_reply(&arriving, false);
    assert!(pending.writing && pending.report.is_none());
    assert_eq!(
        types(split_reply(&arriving, true).report.unwrap().blocks),
        ["heading", "table", "heading"]
    );
    let early = "```scterra-report\n{\"title\":\"T\",\"blocks\":[{\"type\":\"list\",\"items\":[\"a\"]}]},{\"type\":\"paragraph\",\"text\":\"Kept\"}]}\n```";
    assert_eq!(
        types(split_reply(early, true).report.unwrap().blocks),
        ["list", "paragraph"]
    );
    let nested = "```scterra-report\n```json\n{\"title\":\"T\",\"blocks\":[{\"type\":\"divider\"}]}\n```\n```\nDone.";
    let parts = split_reply(nested, true);
    assert_eq!(parts.after, "Done.");
    assert_eq!(parts.report.unwrap().title, "T");
    let quoted = fenced(
        r#"{"title":"T","blocks":[{"type":"paragraph","text":"Known as "transport deserts", these areas"},{"type":"divider"}]}"#,
    );
    assert_eq!(
        split_reply(&quoted, true).report.unwrap().blocks,
        [
            ReportBlock::Paragraph {
                text: "Known as \"transport deserts\", these areas".into()
            },
            ReportBlock::Divider,
        ]
    );
}

#[test]
fn original_report_presets_versions_quiz_and_sources() {
    use scterra::reports::{presets::REPORT_PRESETS, report::THEMES};
    let draft = |text: &str, title: &str| {
        format!(
            "Intro.\n{}",
            fenced(&json!({"title":title,"blocks":[{"type":"paragraph","text":text}]}).to_string())
        )
    };
    let turns = vec![
        turn("user", "Plan it"),
        turn("assistant", draft("One", "Plan")),
        turn("user", revise_report_prompt("Plan", "Shorter")),
        turn("assistant", draft("Two", "Plan")),
        turn("assistant", draft("Other", "Something else")),
    ];
    assert_eq!(
        report_versions(&turns, "Plan")
            .iter()
            .map(|r| r.blocks[0].clone())
            .collect::<Vec<_>>(),
        [
            ReportBlock::Paragraph { text: "One".into() },
            ReportBlock::Paragraph { text: "Two".into() }
        ]
    );
    assert_eq!(
        shown_message(&turns[2].content),
        "Change to “Plan”: Shorter"
    );
    assert_eq!(shown_message("A normal question"), "A normal question");
    let table = to_report(
        r#"{"blocks":[{"type":"table","headers":["","A","B"],"rows":[["x","1","2"]]}]}"#,
        false,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&table.blocks[0]).unwrap()["headers"],
        json!(["", "A", "B"])
    );
    let swot = preset_by_id("swot").unwrap();
    assert_eq!(
        shown_message(&preset_prompt(swot, "Our bakery", false)),
        "SWOT analysis: Our bakery"
    );
    assert_eq!(
        shown_message(&preset_prompt(swot, "", true)),
        "SWOT analysis: this page"
    );
    assert!(
        REPORT_PRESETS
            .iter()
            .all(|preset| THEMES.iter().any(|theme| theme.0 == preset.theme))
    );
    let quiz = to_report(r#"{"title":"T","blocks":[{"type":"flashcards","items":[{"q":"Capital of France?","a":"Paris"}]}]}"#, false).unwrap();
    assert_eq!(
        serde_json::to_value(&quiz.blocks).unwrap(),
        json!([{"type":"quiz","items":[{"question":"Capital of France?","answer":"Paris"}]}])
    );
    assert!(
        report_html(&quiz, "")
            .contains("<details><summary>Capital of France?</summary><p>Paris</p></details>")
    );
    assert!(report_markdown(&quiz).contains("Answer: Paris"));
    let mut report = to_report(
        r#"{"title":"T","blocks":[{"type":"paragraph","text":"A claim [1]"}]}"#,
        false,
    )
    .unwrap();
    report.sources = Some(vec![ReportSource {
        n: 1,
        title: "Bus <times>".into(),
        url: "https://example.com/bus".into(),
    }]);
    assert!(
        report_html(&report, "")
            .contains("<h2>Sources</h2><ol><li value=\"1\"><span>Bus &lt;times&gt;</span>")
    );
    assert!(
        report_markdown(&report).contains("## Sources\n\n1. Bus <times> <https://example.com/bus>")
    );
    let rich = to_report(r#"{"kind":"<b>","title":"T","blocks":[{"type":"cards","items":[{"title":"<script>","text":"x"}]}]}"#, false).unwrap();
    let html = report_html(&rich, "");
    assert!(!html.contains("<script>"));
    assert!(html.contains("&lt;script&gt;"));
}
