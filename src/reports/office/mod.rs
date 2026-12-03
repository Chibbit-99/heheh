mod docx;
mod pptx;

use std::io::{self, Write};

use flate2::{Compression, write::DeflateEncoder};

pub use docx::report_docx;
pub use pptx::report_pptx;

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const TYPE_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const TYPE_DEFAULTS: &str = r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#;

fn xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\t'
            | '\n'
            | '\r'
            | ' '..='\u{d7ff}'
            | '\u{e000}'..='\u{fffd}'
            | '\u{10000}'..='\u{10ffff}' => escaped.push(character),
            _ => {}
        }
    }
    escaped
}

fn relationships(entries: &[(&str, &str)]) -> String {
    let entries: String = entries
        .iter()
        .enumerate()
        .map(|(index, (kind, target))| {
            let id = index + 1;
            let kind = if kind.starts_with("http://") {
                kind.to_string()
            } else {
                format!("{OFFICE_REL}/{kind}")
            };
            format!(r#"<Relationship Id="rId{id}" Type="{kind}" Target="{target}"/>"#)
        })
        .collect();
    format!(r#"{HEAD}<Relationships xmlns="{REL_NS}">{entries}</Relationships>"#)
}

fn zip_size_error(_: std::num::TryFromIntError) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "Office document exceeds ZIP size limits",
    )
}

fn zip(entries: impl IntoIterator<Item = (impl AsRef<str>, String)>) -> io::Result<Vec<u8>> {
    let mut archive = Vec::new();
    let mut directory = Vec::new();
    let mut count = 0;
    for (name, text) in entries {
        count += 1;
        let name = name.as_ref().as_bytes();
        let data = text.as_bytes();
        let offset = u32::try_from(archive.len()).map_err(zip_size_error)?;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data)?;
        let compressed = encoder.finish()?;

        let mut common = [0; 26];
        common[0..2].copy_from_slice(&20_u16.to_le_bytes()); // ZIP 2.0
        common[2..4].copy_from_slice(&0x0800_u16.to_le_bytes()); // UTF-8 names
        common[4..6].copy_from_slice(&8_u16.to_le_bytes()); // Deflate
        common[8..10].copy_from_slice(&0x0021_u16.to_le_bytes()); // January 1, 1980
        common[10..14].copy_from_slice(&crc32fast::hash(data).to_le_bytes());
        common[14..18].copy_from_slice(
            &u32::try_from(compressed.len())
                .map_err(zip_size_error)?
                .to_le_bytes(),
        );
        common[18..22].copy_from_slice(
            &u32::try_from(data.len())
                .map_err(zip_size_error)?
                .to_le_bytes(),
        );
        common[22..24].copy_from_slice(
            &u16::try_from(name.len())
                .map_err(zip_size_error)?
                .to_le_bytes(),
        );

        archive.extend_from_slice(b"PK\x03\x04");
        archive.extend_from_slice(&common);
        archive.extend_from_slice(name);
        archive.extend_from_slice(&compressed);

        directory.extend_from_slice(b"PK\x01\x02\x14\x00");
        directory.extend_from_slice(&common);
        directory.extend_from_slice(&[0; 10]);
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(name);
    }
    let count = u16::try_from(count).map_err(zip_size_error)?.to_le_bytes();
    let offset = u32::try_from(archive.len()).map_err(zip_size_error)?;
    let size = u32::try_from(directory.len()).map_err(zip_size_error)?;
    archive.extend_from_slice(&directory);
    archive.extend_from_slice(b"PK\x05\x06");
    archive.extend_from_slice(&[0; 4]); // Both disk numbers are zero.
    archive.extend_from_slice(&count);
    archive.extend_from_slice(&count);
    archive.extend_from_slice(&size.to_le_bytes());
    archive.extend_from_slice(&offset.to_le_bytes());
    archive.extend_from_slice(&[0; 2]); // No ZIP comment.
    Ok(archive)
}
