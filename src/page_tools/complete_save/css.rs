use cssparser::{ParseError, Parser, ParserInput, Token};

pub(super) fn rewrite(text: &str, reference: impl Fn(&str) -> Option<String>) -> String {
    let mut input = ParserInput::new(text);
    let mut parser = Parser::new(&mut input);
    let mut changes = Vec::new();
    scan(&mut parser, &reference, &mut changes, 0, false);
    super::apply_changes(text, changes)
}
fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
fn scan<'i>(
    parser: &mut Parser<'i, '_>,
    reference: &impl Fn(&str) -> Option<String>,
    changes: &mut Vec<(usize, usize, String)>,
    depth: usize,
    image_set: bool,
) {
    // Bound nested CSS functions/blocks from hostile documents.
    if depth > 128 {
        return;
    }
    let mut import = false;
    loop {
        let start = parser.position().byte_index();
        let token = match parser.next_including_whitespace_and_comments() {
            Ok(token) => token.clone(),
            Err(_) => break,
        };
        match token {
            Token::WhiteSpace(_) | Token::Comment(_) => continue,
            Token::AtKeyword(name) => {
                import = name.eq_ignore_ascii_case("import");
                continue;
            }
            Token::UnquotedUrl(value) => {
                if let Some(next) = reference(&value) {
                    changes.push((
                        start,
                        parser.position().byte_index(),
                        format!("url({})", quoted(&next)),
                    ));
                }
            }
            Token::QuotedString(value) if import || image_set => {
                if let Some(next) = reference(&value) {
                    changes.push((start, parser.position().byte_index(), quoted(&next)));
                }
            }
            Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                let result: Result<String, ParseError<'i, ()>> =
                    parser.parse_nested_block(|nested| {
                        let value = nested.expect_string_cloned()?.to_string();
                        nested.expect_exhausted()?;
                        Ok(value)
                    });
                if let Ok(value) = result
                    && let Some(next) = reference(&value)
                {
                    changes.push((
                        start,
                        parser.position().byte_index(),
                        format!("url({})", quoted(&next)),
                    ));
                }
            }
            Token::Function(name) => {
                let is_image_set = name.eq_ignore_ascii_case("image-set")
                    || name.eq_ignore_ascii_case("-webkit-image-set");
                let _: Result<(), ParseError<'i, ()>> = parser.parse_nested_block(|nested| {
                    scan(nested, reference, changes, depth + 1, is_image_set);
                    Ok(())
                });
            }
            Token::ParenthesisBlock | Token::SquareBracketBlock | Token::CurlyBracketBlock => {
                let _: Result<(), ParseError<'i, ()>> = parser.parse_nested_block(|nested| {
                    scan(nested, reference, changes, depth + 1, false);
                    Ok(())
                });
            }
            _ => {}
        }
        import = false;
    }
}
