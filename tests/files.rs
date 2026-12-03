use scterra::files::{
    FileChange, FileEdit, FileTurn, PreviewKind, ReplySegment, VersionKind, apply_edits,
    conversation_files, language_of, parse_edits, preview_kind, revise_file_prompt, safe_file_name,
    shown_file_message, split_files,
};

fn file(name: &str, body: &str) -> String {
    format!("````scterra-file name=\"{name}\"\n{body}\n````")
}

fn edit_block(name: &str, find: &str, replace: &str) -> String {
    format!(
        "````scterra-edit name=\"{name}\"\n<<<<<<< FIND\n{find}\n=======\n{replace}\n>>>>>>> REPLACE\n````"
    )
}

fn edit(find: &str, replace: &str) -> FileEdit {
    FileEdit {
        find: find.into(),
        replace: replace.into(),
    }
}

#[test]
fn splits_file_and_text_preserving_shorter_inner_fences() {
    let body = "const a = 1\n```\nnot the end\n```\nconst b = 2";
    assert_eq!(
        split_files(
            &format!("Here you go.\n{}\nEnjoy.", file("app.js", body)),
            false
        ),
        vec![
            ReplySegment::Text("Here you go.".into()),
            ReplySegment::File {
                name: "app.js".into(),
                content: body.into(),
                done: true
            },
            ReplySegment::Text("Enjoy.".into()),
        ]
    );
}

#[test]
fn distinguishes_unfinished_streaming_block_from_complete_reply() {
    let text = "Making it.\n````scterra-file name=\"index.html\"\n<h1>Hi";
    assert_eq!(
        split_files(text, false)[1],
        ReplySegment::File {
            name: "index.html".into(),
            content: "<h1>Hi".into(),
            done: false
        }
    );
    assert_eq!(
        split_files(text, true)[1],
        ReplySegment::File {
            name: "index.html".into(),
            content: "<h1>Hi".into(),
            done: true
        }
    );
}

#[test]
fn extracts_multiple_complete_pairs_and_leaves_plain_text_alone() {
    assert_eq!(
        split_files(&edit_block("a.txt", "old", "new"), false),
        [ReplySegment::Edit {
            name: "a.txt".into(),
            edits: vec![edit("old", "new")],
            done: true
        }]
    );
    assert_eq!(
        split_files("Just words.", false),
        [ReplySegment::Text("Just words.".into())]
    );
    assert_eq!(
        parse_edits(
            "<<<<< FIND\na\n=====\nb\n>>>>> REPLACE\n<<<<< FIND\nx\n=====\ny\n>>>>> REPLACE\n<<<<< FIND\nz"
        ),
        vec![edit("a", "b"), edit("x", "y")]
    );
    assert_eq!(
        parse_edits("<<<<< FIND\nbefore\n=====\n>>>>> REPLACE"),
        vec![edit("before", "")]
    );
}

#[test]
fn applies_exact_edits_and_rejects_missing_repeated_or_overlapping_matches() {
    assert_eq!(
        apply_edits("a\nb\nc", &[edit("b", "B")]),
        Ok("a\nB\nc".into())
    );
    assert!(apply_edits("a", &[edit("zzz", "B")]).is_err());
    assert!(apply_edits("x x", &[edit("x", "y")]).is_err());
    assert!(apply_edits("ééé", &[edit("éé", "y")]).is_err());
    assert!(apply_edits("a", &[]).is_err());
    assert!(apply_edits("a", &[edit("", "z")]).is_err());
}

#[test]
fn applies_indented_and_loose_matches_without_inserting_twice() {
    assert_eq!(
        apply_edits(
            "<div>\n    <p>Hi</p>\n</div>",
            &[edit("  <p>Hi</p>", "    <p>Hello</p>")]
        ),
        Ok("<div>\n    <p>Hello</p>\n</div>".into())
    );
    assert_eq!(
        apply_edits(
            "a\n\tbefore \n  line  \nz",
            &[edit("before\nline\n\n", "updated")]
        ),
        Ok("a\nupdated\nz".into())
    );
    assert!(apply_edits("  q\n  q\n  q", &[edit("q\nq", "new")]).is_err());
}

#[test]
fn keeps_versions_and_failed_edits_do_not_change_the_latest_file() {
    let initial = format!("Made it.\n{}", file("index.html", "<h1>One</h1>"));
    let changed = format!(
        "Changed.\n{}\n{}",
        edit_block("index.html", "<h1>One</h1>", "<h1>Two</h1>"),
        edit_block("index.html", "missing", "x")
    );
    let history = conversation_files(&[
        FileTurn {
            role: "user",
            content: "Make a page",
        },
        FileTurn {
            role: "assistant",
            content: &initial,
        },
        FileTurn {
            role: "user",
            content: "Change it",
        },
        FileTurn {
            role: "assistant",
            content: &changed,
        },
    ]);
    let versions: Vec<_> = history
        .versions("index.html")
        .unwrap()
        .iter()
        .map(|v| (v.how, v.content.as_str(), v.turn))
        .collect();
    assert_eq!(
        versions,
        vec![
            (VersionKind::Created, "<h1>One</h1>", 1),
            (VersionKind::Edited, "<h1>Two</h1>", 3)
        ]
    );
    assert!(matches!(
        history.changes[&3].as_slice(),
        [FileChange::Applied(_), FileChange::Failed { .. }]
    ));
}

#[test]
fn names_a_plain_file_label_and_maps_preview_metadata() {
    assert_eq!(safe_file_name("../../etc/passwd"), "passwd");
    assert_eq!(safe_file_name("my game!.html"), "my-game-.html");
    assert_eq!(safe_file_name(""), "file.txt");
    assert_eq!(safe_file_name(".bashrc"), "bashrc");
    assert_eq!(safe_file_name("C:\\incoming\\é&Résumé .md"), "R-sum-.md");
    assert_eq!(safe_file_name(&"a".repeat(90)).len(), 80);
    assert_eq!(
        ["a.html", "a.svg", "a.md", "a.js", "a.py"].map(preview_kind),
        [
            Some(PreviewKind::Html),
            Some(PreviewKind::Svg),
            Some(PreviewKind::Markdown),
            Some(PreviewKind::Script),
            None
        ]
    );
    assert_eq!(language_of("file.TSX"), "typescript");
}

#[test]
fn displays_revision_message_without_including_prior_file_body() {
    assert_eq!(
        shown_file_message(&revise_file_prompt(
            "index.html",
            "<p>x</p>",
            "make it blue"
        )),
        Some("Change to index.html: make it blue".into())
    );
    assert_eq!(shown_file_message("Not a revision"), None);
}

#[test]
fn caps_proposal_content_without_cutting_unicode_and_handles_empty_content() {
    let body = "😀".repeat(200_001);
    let content = split_files(&file("x.txt", &body), false).pop().unwrap();
    let ReplySegment::File { content, done, .. } = content else {
        panic!("missing file")
    };
    assert!(done);
    assert_eq!(content.encode_utf16().count(), 400_000);
    assert_eq!(
        split_files("~~~SCTERRA-FILE PATH=empty.txt\n~~~~\n", false),
        vec![ReplySegment::File {
            name: "empty.txt".into(),
            content: String::new(),
            done: true
        }]
    );
}
