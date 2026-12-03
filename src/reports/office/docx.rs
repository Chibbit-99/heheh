use std::{fmt::Write, io};

use crate::reports::report::{Report, ReportBlock};

use super::{HEAD, TYPE_DEFAULTS, TYPE_NS, relationships, xml, zip};

const NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const BORDER: &str = r#"w:val="single" w:sz="4" w:space="0" w:color="CFCFCF""#;
const FONT: &str = r#"<w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/>"#;

fn paragraph(text: &str, style: &str, extra: &str) -> String {
    let style = if style.is_empty() {
        String::new()
    } else {
        format!(r#"<w:pStyle w:val="{style}"/>"#)
    };
    let text = xml(text);
    format!(
        r#"<w:p><w:pPr>{style}{extra}</w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

fn plain(text: &str) -> String {
    paragraph(text, "", "")
}

fn table(headers: &[String], rows: &[Vec<String>]) -> String {
    let columns = rows
        .iter()
        .map(Vec::len)
        .chain([headers.len(), 1])
        .max()
        .unwrap_or(1);
    let width = 9000 / columns;
    let row = |cells: &[String], header: bool| {
        let mut output = String::from("<w:tr>");
        if header {
            output.push_str("<w:trPr><w:tblHeader/></w:trPr>");
        }
        for column in 0..columns {
            let (style, shading) = if header {
                (
                    "TableHead",
                    r#"<w:shd w:val="clear" w:color="auto" w:fill="F3F3F3"/>"#,
                )
            } else {
                ("", "")
            };
            let text = cells.get(column).map(String::as_str).unwrap_or("");
            let _ = write!(
                output,
                r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>{shading}</w:tcPr>{}</w:tc>"#,
                paragraph(text, style, "")
            );
        }
        output.push_str("</w:tr>");
        output
    };
    let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .iter()
        .map(|side| format!("<w:{side} {BORDER}/>"))
        .collect();
    let grid = format!(r#"<w:gridCol w:w="{width}"/>"#).repeat(columns);
    let header = row(headers, true);
    let body: String = rows.iter().map(|cells| row(cells, false)).collect();
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/><w:tblBorders>{borders}</w:tblBorders></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{header}{body}</w:tbl><w:p/>"#
    )
}

fn list_item(text: &str, id: usize) -> String {
    paragraph(
        text,
        "ListParagraph",
        &format!(r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{id}"/></w:numPr>"#),
    )
}

fn document_body(report: &Report) -> (String, usize) {
    let mut body = String::new();
    let mut numbered = 0;
    if let Some(kind) = report.kind.as_deref().filter(|kind| !kind.is_empty()) {
        body.push_str(&paragraph(kind, "Subtitle", ""));
    }
    body.push_str(&paragraph(&report.title, "Title", ""));
    if !report.summary.is_empty() {
        body.push_str(&paragraph(&report.summary, "Subtitle", ""));
    }
    for block in &report.blocks {
        let content = match block {
            ReportBlock::Heading { text, level } => {
                paragraph(text, if *level == 3 { "Heading2" } else { "Heading1" }, "")
            }
            ReportBlock::Paragraph { text } => plain(text),
            ReportBlock::Quote { text } => paragraph(text, "Quote", ""),
            ReportBlock::Callout { text } => paragraph(text, "Callout", ""),
            ReportBlock::List { items, ordered } => {
                let id = if *ordered {
                    numbered += 1;
                    numbered + 1
                } else {
                    1
                };
                items.iter().map(|item| list_item(item, id)).collect()
            }
            ReportBlock::Table { headers, rows } => table(headers, rows),
            ReportBlock::Spacer => "<w:p/>".to_owned(),
            ReportBlock::Divider => {
                format!("<w:p><w:pPr><w:pBdr><w:bottom {BORDER}/></w:pBdr></w:pPr></w:p>")
            }
            ReportBlock::Stats { items } => table(
                &items
                    .iter()
                    .map(|item| item.value.clone())
                    .collect::<Vec<_>>(),
                &[items.iter().map(|item| item.label.clone()).collect()],
            ),
            ReportBlock::Timeline { items } => table(
                &["When".into(), "What".into()],
                &items
                    .iter()
                    .map(|item| vec![item.when.clone(), item.text.clone()])
                    .collect::<Vec<_>>(),
            ),
            ReportBlock::Proscons { pros, cons } => table(
                &["Pros".into(), "Cons".into()],
                &(0..pros.len().max(cons.len()))
                    .map(|index| {
                        vec![
                            pros.get(index).cloned().unwrap_or_default(),
                            cons.get(index).cloned().unwrap_or_default(),
                        ]
                    })
                    .collect::<Vec<_>>(),
            ),
            ReportBlock::Cards { items } => items
                .iter()
                .map(|item| paragraph(&item.title, "Heading2", "") + &plain(&item.text))
                .collect(),
            ReportBlock::Steps { items } => {
                numbered += 1;
                items
                    .iter()
                    .map(|item| list_item(&format!("{}: {}", item.title, item.text), numbered + 1))
                    .collect()
            }
            ReportBlock::Quiz { items } => {
                numbered += 1;
                items
                    .iter()
                    .map(|item| {
                        list_item(&item.question, numbered + 1)
                            + &paragraph(&format!("Answer: {}", item.answer), "Quote", "")
                    })
                    .collect()
            }
        };
        body.push_str(&content);
    }
    if let Some(sources) = report
        .sources
        .as_ref()
        .filter(|sources| !sources.is_empty())
    {
        body.push_str(&paragraph("Sources", "Heading1", ""));
        for source in sources {
            let title = if source.title.is_empty() {
                String::new()
            } else {
                format!("{}, ", source.title)
            };
            body.push_str(&plain(&format!("{}. {title}{}", source.n, source.url)));
        }
    }
    (body, numbered)
}

fn styles() -> String {
    let children: String = [
        ("Title", "Title", r#"<w:spacing w:after="80"/>"#, r#"<w:b/><w:sz w:val="48"/>"#),
        ("Subtitle", "Subtitle", r#"<w:spacing w:after="240"/>"#, r#"<w:color w:val="555555"/><w:sz w:val="24"/>"#),
        ("Heading1", "heading 1", r#"<w:keepNext/><w:spacing w:before="320" w:after="100"/><w:outlineLvl w:val="0"/>"#, r#"<w:b/><w:sz w:val="32"/>"#),
        ("Heading2", "heading 2", r#"<w:keepNext/><w:spacing w:before="200" w:after="80"/><w:outlineLvl w:val="1"/>"#, r#"<w:b/><w:sz w:val="26"/>"#),
        ("Quote", "Quote", r#"<w:pBdr><w:left w:val="single" w:sz="12" w:space="10" w:color="CFCFCF"/></w:pBdr><w:ind w:left="200"/>"#, r#"<w:color w:val="555555"/>"#),
        ("Callout", "Callout", r#"<w:pBdr><w:left w:val="single" w:sz="12" w:space="8" w:color="4FA3B5"/></w:pBdr><w:shd w:val="clear" w:color="auto" w:fill="E8F3F5"/><w:ind w:left="160"/>"#, ""),
        ("ListParagraph", "List Paragraph", r#"<w:spacing w:after="60"/>"#, ""),
        ("TableHead", "Table Head", r#"<w:spacing w:after="0"/>"#, r#"<w:b/><w:color w:val="555555"/><w:sz w:val="20"/>"#),
    ].iter().map(|(id, name, paragraph, text)| {
        format!(r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr>{paragraph}</w:pPr><w:rPr>{text}</w:rPr></w:style>"#)
    }).collect();
    format!(
        r#"{HEAD}<w:styles xmlns:w="{NS}"><w:docDefaults><w:rPrDefault><w:rPr>{FONT}<w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>{children}</w:styles>"#
    )
}

fn numbering(numbered: usize) -> String {
    let level = |format: &str, text: &str| {
        format!(
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="400" w:hanging="280"/></w:pPr></w:lvl>"#
        )
    };
    let bullet = level("bullet", "•");
    let decimal = level("decimal", "%1.");
    let lists: String = (2..numbered + 2)
        .map(|id| format!(r#"<w:num w:numId="{id}"><w:abstractNumId w:val="1"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="1"/></w:lvlOverride></w:num>"#))
        .collect();
    format!(
        r#"{HEAD}<w:numbering xmlns:w="{NS}"><w:abstractNum w:abstractNumId="0">{bullet}</w:abstractNum><w:abstractNum w:abstractNumId="1">{decimal}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>{lists}</w:numbering>"#
    )
}

/// Builds a Word document from the report's structured content.
pub fn report_docx(report: &Report) -> io::Result<Vec<u8>> {
    let (body, numbered) = document_body(report);
    let types = format!(
        r#"{HEAD}<Types xmlns="{TYPE_NS}">{TYPE_DEFAULTS}<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#
    );
    let document = format!(
        r#"{HEAD}<w:document xmlns:w="{NS}"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1200" w:right="1440" w:bottom="1200" w:left="1440" w:header="600" w:footer="600" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    zip([
        ("[Content_Types].xml", types),
        (
            "_rels/.rels",
            relationships(&[("officeDocument", "word/document.xml")]),
        ),
        (
            "word/_rels/document.xml.rels",
            relationships(&[("styles", "styles.xml"), ("numbering", "numbering.xml")]),
        ),
        ("word/document.xml", document),
        ("word/styles.xml", styles()),
        ("word/numbering.xml", numbering(numbered)),
    ])
}
