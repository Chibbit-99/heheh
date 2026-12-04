use scterra::code_highlight::{Token, TokenKind, highlight};

fn kinds<'a>(source: &'a str, language: &str) -> Vec<(TokenKind, &'a str)> {
    highlight(source, language)
        .into_iter()
        .filter(|token| token.kind != TokenKind::Plain)
        .map(|token| (token.kind, token.text.trim()))
        .collect()
}

#[test]
fn keeps_every_character_in_order() {
    let source = "const a = \"x\" // hi\nlet b = 2";
    assert_eq!(
        highlight(source, "javascript")
            .into_iter()
            .map(|token| token.text)
            .collect::<String>(),
        source
    );
}

#[test]
fn marks_keywords_strings_numbers_comments_and_tags() {
    use TokenKind::{Attr, Comment, Keyword, Number, String, Tag};
    assert_eq!(
        kinds("const a = \"x\" // hi", "javascript"),
        [(Keyword, "const"), (String, "\"x\""), (Comment, "// hi")]
    );
    assert_eq!(
        kinds("<a href=\"x\">", "html"),
        [(Tag, "<a"), (Attr, "href"), (String, "\"x\""), (Tag, ">")]
    );
    assert_eq!(
        kinds("def f(): return 1", "python"),
        [(Keyword, "def"), (Keyword, "return"), (Number, "1")]
    );
}

#[test]
fn leaves_plain_text_and_large_files_alone() {
    assert_eq!(
        highlight("hello", "text"),
        [Token {
            kind: TokenKind::Plain,
            text: "hello"
        }]
    );
    for large in ["x".repeat(300_000), "😀".repeat(100_001)] {
        assert_eq!(
            highlight(&large, "javascript"),
            [Token {
                kind: TokenKind::Plain,
                text: &large
            }]
        );
    }
    assert_eq!(
        highlight("", "text"),
        [Token {
            kind: TokenKind::Plain,
            text: ""
        }]
    );
    assert!(highlight("", "javascript").is_empty());
}

#[test]
fn keeps_delimiters_and_joins_adjacent_tokens_of_the_same_kind() {
    use TokenKind::{Attr, Keyword, Number, Plain, String};
    let source = r#"{"name" : "日本語😀","x":-1.25e+3,"ok":true}"#;
    let parts = highlight(source, "json");
    assert_eq!(
        parts
            .iter()
            .map(|token| (token.kind, token.text))
            .collect::<Vec<_>>(),
        [
            (Plain, "{"),
            (Attr, "\"name\""),
            (Plain, " : "),
            (String, "\"日本語😀\""),
            (Plain, ","),
            (Attr, "\"x\""),
            (Plain, ":"),
            (Number, "-1.25e+3"),
            (Plain, ","),
            (Attr, "\"ok\""),
            (Plain, ":"),
            (Keyword, "true"),
            (Plain, "}")
        ]
    );
    assert_eq!(
        kinds("/* a *//* b */", "rust"),
        [(TokenKind::Comment, "/* a *//* b */")]
    );
    assert_eq!(
        kinds("p { color : #2a2; height: 5PX; }", "css"),
        [
            (Attr, "color"),
            (Number, "#2a2"),
            (Attr, "height"),
            (Number, "5PX")
        ]
    );
}

#[test]
fn supports_language_aliases_and_unfinished_source() {
    use TokenKind::{Comment, Keyword, Number, String};
    assert_eq!(
        kinds("SELECT 1 -- hi", "sql"),
        [(Keyword, "SELECT"), (Number, "1"), (Comment, "-- hi")]
    );
    assert_eq!(
        kinds("echo 'unfinished", "shell"),
        [(Keyword, "echo"), (String, "'unfinished")]
    );
    assert_eq!(
        kinds("x = \"\"\"unfinished\n", "ruby"),
        [(String, "\"\"\"unfinished")]
    );
    assert_eq!(
        kinds("/* unfinished\n", "kotlin"),
        [(Comment, "/* unfinished")]
    );
    assert_eq!(
        kinds("<!-- unfinished", "svg"),
        [(Comment, "<!-- unfinished")]
    );
    assert_eq!(
        kinds("let x = 0xFF; const y = 5e-2;", "typescript"),
        [
            (Keyword, "let"),
            (Number, "0xFF"),
            (Keyword, "const"),
            (Number, "5e-2")
        ]
    );
}

#[test]
fn does_not_rewrite_markup_or_unicode() {
    let source = "🚀<a\u{feff}href=\"https://example.test/?a=&b=1\">文</a>";
    let tokens = highlight(source, "html");
    assert_eq!(
        tokens
            .into_iter()
            .map(|token| token.text)
            .collect::<String>(),
        source
    );
    assert_eq!(kinds("<b>text</b>", "markdown"), []);
    assert_eq!(
        [
            TokenKind::Plain,
            TokenKind::Comment,
            TokenKind::String,
            TokenKind::Number,
            TokenKind::Keyword,
            TokenKind::Tag,
            TokenKind::Attr,
        ]
        .map(TokenKind::as_str),
        [
            "plain", "comment", "string", "number", "keyword", "tag", "attr"
        ]
    );
}
