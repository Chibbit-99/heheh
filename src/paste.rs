/// Tidies pasted plain text for the same message-box behavior as the original.
/// Code-like pastes retain entities. This is not an HTML sanitizer: render the
/// result as text, never markup.
pub fn clean_pasted(text: &str) -> String {
    let decoded;
    let text = if looks_like_code(text) {
        text
    } else {
        decoded = decode_entities(text);
        &decoded
    };

    let mut chars = text
        .chars()
        .filter(|&ch| !matches!(ch, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}'))
        .map(|ch| if ch == '\u{a0}' { ' ' } else { ch })
        .peekable();
    let mut out = String::with_capacity(text.len());
    let mut line_end = 0;
    let mut newlines = 0;
    while let Some(ch) = chars.next() {
        match ch {
            '\r' | '\n' => {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.truncate(line_end);
                if newlines < 2 {
                    out.push('\n');
                    newlines += 1;
                    line_end = out.len();
                }
            }
            ' ' | '\t' => out.push(ch),
            _ => {
                out.push(ch);
                line_end = out.len();
                newlines = 0;
            }
        }
    }
    out
}

fn looks_like_code(text: &str) -> bool {
    text.contains("```")
        || text.match_indices('<').any(|(index, _)| {
            let rest = &text[index + 1..];
            let rest = rest.strip_prefix('/').unwrap_or(rest);
            let mut rest = rest.chars();
            if !rest.next().is_some_and(|ch| ch.is_ascii_alphabetic()) {
                return false;
            }
            rest.find(|&ch| !(ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-')))
                .is_some_and(|ch| {
                    ch == '>' || ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}')
                })
        })
}

fn decode_entities(mut text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    while let Some(amp) = text.find('&') {
        out.push_str(&text[..amp]);
        text = &text[amp + 1..];
        // The original grammar has at most eight ASCII bytes before ';'.
        let end = text.as_bytes().iter().take(9).position(|&ch| ch == b';');
        if let Some((end, decoded)) = end.and_then(|end| {
            text.get(..end)
                .and_then(decode_entity)
                .map(|decoded| (end, decoded))
        }) {
            out.push(decoded);
            text = &text[end + 1..];
        } else {
            out.push('&');
        }
    }
    out.push_str(text);
    out
}

fn decode_entity(entity: &str) -> Option<char> {
    let entity = entity.to_ascii_lowercase();
    let (digits, radix, limit) = if let Some(digits) = entity.strip_prefix("#x") {
        (digits, 16, 6)
    } else if let Some(digits) = entity.strip_prefix('#') {
        (digits, 10, 7)
    } else {
        return Some(match entity.as_str() {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "nbsp" => ' ',
            "ndash" => '–',
            "mdash" => '—',
            "hellip" => '…',
            "lsquo" => '‘',
            "rsquo" => '’',
            "ldquo" => '“',
            "rdquo" => '”',
            "copy" => '©',
            "reg" => '®',
            "trade" => '™',
            "middot" => '·',
            "bull" => '•',
            _ => return None,
        });
    };
    if digits.is_empty()
        || digits.len() > limit
        || !digits.bytes().all(|ch| {
            if radix == 16 {
                ch.is_ascii_hexdigit()
            } else {
                ch.is_ascii_digit()
            }
        })
    {
        return None;
    }
    let code = u32::from_str_radix(digits, radix).ok()?;
    (code != 0).then(|| char::from_u32(code)).flatten()
}
