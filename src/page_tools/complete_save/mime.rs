use super::{MAX_DECODED, MAX_PARTS, MAX_SNAPSHOT, Resource, invalid};
use base64::Engine;
use std::{collections::BTreeMap, io};
use url::Url;

fn headers(text: &str) -> io::Result<(BTreeMap<String, String>, &str)> {
    let (raw, body) = text
        .split_once("\r\n\r\n")
        .or_else(|| text.split_once("\n\n"))
        .ok_or_else(invalid)?;
    if raw.len() > 64 * 1024 {
        return Err(invalid());
    }
    let mut entries = BTreeMap::<String, String>::new();
    let mut last = String::new();
    for line in raw.lines() {
        if line.starts_with([' ', '\t']) {
            entries
                .get_mut(&last)
                .ok_or_else(invalid)?
                .push_str(&format!(" {}", line.trim()));
        } else {
            let (name, value) = line.split_once(':').ok_or_else(invalid)?;
            last = name.trim().to_ascii_lowercase();
            if entries
                .insert(last.clone(), value.trim().to_owned())
                .is_some()
            {
                return Err(invalid());
            }
        }
    }
    Ok((entries, body))
}

pub(super) fn parse(snapshot: &str) -> io::Result<Vec<Resource>> {
    if snapshot.len() > MAX_SNAPSHOT {
        return Err(invalid());
    }
    let (top, body) = headers(snapshot)?;
    let content_type = top.get("content-type").ok_or_else(invalid)?;
    if !content_type
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("multipart/related"))
    {
        return Err(invalid());
    }
    let boundary = content_type
        .split(';')
        .skip(1)
        .find_map(|parameter| {
            let (key, value) = parameter.trim().split_once('=')?;
            key.eq_ignore_ascii_case("boundary")
                .then(|| value.trim().trim_matches('"'))
        })
        .filter(|boundary| !boundary.is_empty() && boundary.len() <= 200 && boundary.is_ascii())
        .ok_or_else(invalid)?;
    let marker = format!("--{boundary}");
    let end_marker = format!("{marker}--");
    let mut ranges = Vec::new();
    let mut start = None;
    let mut offset = 0;
    let mut closed = false;
    for line in body.split_inclusive('\n') {
        let value = line.trim_end_matches(['\r', '\n', ' ', '\t']);
        if value == marker || value == end_marker {
            if let Some(start) = start.take() {
                ranges.push((start, offset));
            }
            if ranges.len() > MAX_PARTS {
                return Err(invalid());
            }
            if value == end_marker {
                closed = true;
                break;
            }
            start = Some(offset + line.len());
        }
        offset += line.len();
    }
    if !closed || ranges.is_empty() {
        return Err(invalid());
    }
    let mut parts = Vec::new();
    let mut total = 0usize;
    for (start, end) in ranges {
        let part = &body[start..end];
        let part = part
            .strip_suffix("\r\n")
            .or_else(|| part.strip_suffix('\n'))
            .unwrap_or(part);
        let (headers, body) = headers(part)?;
        let location = headers
            .get("content-location")
            .and_then(|address| Url::parse(address).ok())
            .ok_or_else(invalid)?;
        let kind = headers
            .get("content-type")
            .and_then(|value| value.split(';').next())
            .ok_or_else(invalid)?
            .trim()
            .to_ascii_lowercase();
        // Page.captureSnapshot emits UTF-8 text. Refuse legacy text encodings
        // rather than silently corrupting them while rewriting resource URLs.
        if matches!(kind.as_str(), "text/html" | "text/css")
            && headers.get("content-type").is_some_and(|value| {
                value.split(';').skip(1).any(|part| {
                    part.trim().split_once('=').is_some_and(|(key, value)| {
                        key.trim().eq_ignore_ascii_case("charset")
                            && !matches!(
                                value.trim().trim_matches('"').to_ascii_lowercase().as_str(),
                                "utf-8" | "utf8" | "us-ascii"
                            )
                    })
                })
            })
        {
            return Err(invalid());
        }
        let bytes = match headers
            .get("content-transfer-encoding")
            .map(|encoding| encoding.to_ascii_lowercase())
            .as_deref()
        {
            Some("base64") => base64::engine::general_purpose::STANDARD
                .decode(
                    body.bytes()
                        .filter(|byte| !byte.is_ascii_whitespace())
                        .collect::<Vec<_>>(),
                )
                .map_err(|_| invalid())?,
            Some("quoted-printable") => quoted_printable(body.as_bytes())?,
            Some("7bit" | "8bit" | "binary") | None => body.as_bytes().to_vec(),
            _ => return Err(invalid()),
        };
        total = total.checked_add(bytes.len()).ok_or_else(invalid)?;
        if total > MAX_DECODED {
            return Err(invalid());
        }
        let id = headers.get("content-id").map(|id| {
            id.trim()
                .trim_start_matches('<')
                .trim_end_matches('>')
                .to_owned()
        });
        parts.push(Resource {
            location,
            id,
            kind,
            bytes,
        });
    }
    Ok(parts)
}

fn quoted_printable(body: &[u8]) -> io::Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut i = 0;
    while i < body.len() {
        if body[i] != b'=' {
            output.push(body[i]);
            i += 1;
            continue;
        }
        if body.get(i + 1..i + 3) == Some(b"\r\n") {
            i += 3;
            continue;
        }
        if body.get(i + 1) == Some(&b'\n') {
            i += 2;
            continue;
        }
        let digit = |byte: u8| (byte as char).to_digit(16).map(|digit| digit as u8);
        let high = body
            .get(i + 1)
            .and_then(|byte| digit(*byte))
            .ok_or_else(invalid)?;
        let low = body
            .get(i + 2)
            .and_then(|byte| digit(*byte))
            .ok_or_else(invalid)?;
        output.push(high * 16 + low);
        i += 3;
    }
    Ok(output)
}
