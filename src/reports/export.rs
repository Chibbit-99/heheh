use std::{fs, io, path::Path, sync::LazyLock};

use regex::Regex;
use serde_json::Value;

use super::{
    office::{report_docx, report_pptx},
    report::{Report, ReportFormat, ReportSource, prefix, to_report},
};

const MAX_SIZE: usize = 8_000_000;

#[derive(Debug)]
pub struct ReportSave<'a> {
    pub name: &'a str,
    pub format: ReportFormat,
    pub content: &'a str,
}

impl<'a> ReportSave<'a> {
    pub fn read(args: &'a [Value]) -> Option<Self> {
        let [name, format, content] = args else {
            return None;
        };
        let name = name.as_str()?;
        let format = serde_json::from_value(format.clone()).ok()?;
        let content = content.as_str()?;
        if name.encode_utf16().count() > 200 || content.encode_utf16().count() > MAX_SIZE {
            return None;
        }
        Some(Self {
            name,
            format,
            content,
        })
    }

    pub fn title(&self) -> String {
        static FORBIDDEN: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"[^\p{L}\p{N} ._-]").expect("static file title regex"));
        let cleaned = FORBIDDEN.replace_all(self.name, "");
        let title = cleaned.trim();
        if title.is_empty() || title == "." || title == ".." {
            return "Report".to_owned();
        }
        title.to_owned()
    }

    pub fn default_filename(&self) -> String {
        format!("{}.{}", self.title(), self.format.details().0)
    }

    pub fn payload(&self) -> Option<ReportExport<'a>> {
        match self.format {
            ReportFormat::Pdf => Some(ReportExport::Pdf {
                html: self.content,
                title: self.title(),
            }),
            ReportFormat::Docx | ReportFormat::Pptx => {
                let mut report = to_report(self.content, true)?;
                let value = serde_json::from_str::<Value>(self.content).unwrap_or(Value::Null);
                let sources: Vec<_> = value["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(50)
                    .filter_map(read_source)
                    .collect();
                if !sources.is_empty() {
                    report.sources = Some(sources);
                }
                if self.format == ReportFormat::Docx {
                    Some(ReportExport::Word(report))
                } else {
                    Some(ReportExport::Slides {
                        report,
                        notes: value["speakerNotes"] == true,
                    })
                }
            }
            _ => Some(ReportExport::Text(self.content)),
        }
    }
}

#[derive(Debug)]
pub enum ReportExport<'a> {
    Text(&'a str),
    Pdf { html: &'a str, title: String },
    Word(Report),
    Slides { report: Report, notes: bool },
}

fn read_source(source: &Value) -> Option<ReportSource> {
    let n = u32::try_from(source["n"].as_u64()?).ok()?;
    let url = source["url"].as_str()?;
    let (scheme, _) = url.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    Some(ReportSource {
        n,
        title: prefix(source["title"].as_str().unwrap_or_default(), 300).to_owned(),
        url: prefix(url, 2000).to_owned(),
    })
}

pub fn write_report(
    location: &Path,
    payload: ReportExport<'_>,
    render_document: impl FnOnce(ReportExport<'_>) -> io::Result<Vec<u8>>,
) -> io::Result<()> {
    match payload {
        ReportExport::Text(content) => fs::write(location, content),
        ReportExport::Word(report) => fs::write(location, report_docx(&report)?),
        ReportExport::Slides {
            report,
            notes: false,
        } => fs::write(location, report_pptx(&report, &[])?),
        document => fs::write(location, render_document(document)?),
    }
}
