use std::fmt::Write;

use qrcodegen::{QrCode as Encoded, QrCodeEcc, QrSegment, Version};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum QrLevel {
    L,
    #[default]
    M,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QrCode {
    pub version: u8,
    pub level: QrLevel,
    pub mask: u8,
    pub size: usize,
    pub modules: Vec<Vec<bool>>,
}

pub fn encode_qr(text: &str, preferred: QrLevel) -> Option<QrCode> {
    if text.len() > 2_953 {
        return None;
    }
    let segments = [QrSegment::make_bytes(text.as_bytes())];
    let encode = |level| {
        let ecc = match level {
            QrLevel::L => QrCodeEcc::Low,
            QrLevel::M => QrCodeEcc::Medium,
        };
        let code = Encoded::encode_segments_advanced(
            &segments,
            ecc,
            Version::MIN,
            Version::MAX,
            None,
            false,
        )
        .ok()?;
        let size = code.size() as usize;
        let modules = (0..code.size())
            .map(|y| (0..code.size()).map(|x| code.get_module(x, y)).collect())
            .collect();
        Some(QrCode {
            version: code.version().value(),
            level,
            mask: code.mask().value(),
            size,
            modules,
        })
    };
    encode(preferred).or_else(|| {
        (preferred == QrLevel::M)
            .then(|| encode(QrLevel::L))
            .flatten()
    })
}

pub fn qr_path(code: &QrCode, margin: u32) -> String {
    let margin = margin as usize;
    let mut path = String::new();
    for (y, row) in code.modules.iter().enumerate() {
        let mut x = 0;
        while x < row.len() {
            if !row[x] {
                x += 1;
                continue;
            }
            let end = row[x..]
                .iter()
                .position(|&dark| !dark)
                .map_or(row.len(), |run| x + run);
            let _ = write!(
                path,
                "M{} {}h{}v1h-{}z",
                x + margin,
                y + margin,
                end - x,
                end - x
            );
            x = end;
        }
    }
    path
}

pub fn qr_svg(code: &QrCode) -> String {
    let path = qr_path(code, 4);
    let viewport = code.size + 8;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-label="QR code" viewBox="0 0 {viewport} {viewport}" shape-rendering="crispEdges"><rect width="{viewport}" height="{viewport}" fill="#fff"/><path fill="#000" d="{path}"/></svg>"##
    )
}
