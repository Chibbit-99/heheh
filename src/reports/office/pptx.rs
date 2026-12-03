use std::{fmt::Write, io};

use crate::reports::{
    report::{Report, Stat},
    slides::{Slide, SlideLine, report_slides, slide_weight},
};

use super::{HEAD, TYPE_DEFAULTS, TYPE_NS, relationships, xml, zip};

const WIDTH: i64 = 12_192_000;
const HEIGHT: i64 = 6_858_000;
const MARGIN: i64 = 640_080;
const CONTENT_WIDTH: i64 = WIDTH - 2 * MARGIN;
const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;

struct Palette {
    accent: &'static str,
    text: &'static str,
    muted: &'static str,
    surface: &'static str,
    soft: &'static str,
    font: &'static str,
}

fn palette(theme: &str) -> Palette {
    let (accent, text, muted, surface, soft, font) = match theme {
        "editorial" => ("8A5A2B", "22201C", "6B655C", "FBF8F3", "F1E8DC", "Georgia"),
        "brief" => ("2F5DA8", "1C2230", "5A6272", "FFFFFF", "E7EDF8", "Calibri"),
        "modern" => ("6246EA", "15131F", "5C5870", "FFFFFF", "EEEBFD", "Segoe UI"),
        "magazine" => ("C2410C", "1C1917", "6B625C", "FFFBF7", "FCE9DC", "Georgia"),
        "academic" => (
            "1E3A5F",
            "1A1A1A",
            "555555",
            "FFFFFF",
            "E8EDF3",
            "Times New Roman",
        ),
        "notebook" => ("2A8C99", "23262B", "5F6670", "FFFDF6", "E3F1F2", "Segoe UI"),
        _ => ("2A8C99", "1F2328", "5F6670", "FFFFFF", "E6F2F4", "Calibri"),
    };
    Palette {
        accent,
        text,
        muted,
        surface,
        soft,
        font,
    }
}

#[derive(Default)]
struct TextStyle<'a> {
    bold: bool,
    italic: bool,
    color: Option<&'a str>,
}

fn run(text: &str, theme: &Palette, size: u32, style: TextStyle<'_>) -> String {
    let text = xml(text);
    let font = xml(theme.font);
    let points = size * 100;
    let bold = if style.bold { r#" b="1""# } else { "" };
    let italic = if style.italic { r#" i="1""# } else { "" };
    let color = style.color.unwrap_or(theme.text);
    format!(
        r#"<a:r><a:rPr lang="en-US" sz="{points}"{bold}{italic} dirty="0"><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:latin typeface="{font}"/><a:cs typeface="{font}"/></a:rPr><a:t>{text}</a:t></a:r>"#
    )
}

fn plain(text: &str, theme: &Palette, size: u32, bold: bool, color: Option<&str>) -> String {
    let body = run(
        text,
        theme,
        size,
        TextStyle {
            bold,
            color,
            ..Default::default()
        },
    );
    format!("<a:p>{body}</a:p>")
}

fn paragraph(line: &SlideLine, theme: &Palette, size: u32) -> String {
    let level = usize::from(line.level);
    let indent = if line.numbered || line.bullet {
        format!(r#" marL="{}" indent="-285750""#, (level + 1) * 342_900)
    } else if level > 0 {
        format!(r#" marL="{}""#, level * 342_900)
    } else {
        String::new()
    };
    let color = format!(r#"<a:buClr><a:srgbClr val="{}"/></a:buClr>"#, theme.accent);
    let marker = if line.numbered {
        format!(r#"{color}<a:buFont typeface="+mj-lt"/><a:buAutoNum type="arabicPeriod"/>"#)
    } else if line.bullet {
        let bullet = if level > 0 { '–' } else { '•' };
        format!(r#"{color}<a:buFont typeface="Arial"/><a:buChar char="{bullet}"/>"#)
    } else {
        "<a:buNone/>".to_owned()
    };
    let (size, spacing) = if level > 0 {
        (size - 2, 200)
    } else {
        (size, 600)
    };
    let color = if line.accent {
        Some(theme.accent)
    } else if line.italic && level > 0 {
        Some(theme.muted)
    } else {
        None
    };
    let lead = if line.lead.is_empty() {
        String::new()
    } else {
        run(
            &format!("{}  ", line.lead),
            theme,
            size,
            TextStyle {
                bold: true,
                ..Default::default()
            },
        )
    };
    let text = run(
        &line.text,
        theme,
        size,
        TextStyle {
            bold: line.bold,
            italic: line.italic,
            color,
        },
    );
    format!(
        r#"<a:p><a:pPr{indent}><a:spcBef><a:spcPts val="{spacing}"/></a:spcBef>{marker}</a:pPr>{lead}{text}</a:p>"#
    )
}

type Bounds = (i64, i64, i64, i64);

fn transform((x, y, w, h): Bounds) -> String {
    format!(r#"<a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/>"#)
}

#[derive(Default)]
struct Shapes {
    ids: u32,
    xml: String,
}

impl Shapes {
    fn id(&mut self) -> u32 {
        self.ids += 1;
        self.ids + 1
    }

    fn text(&mut self, name: &str, bounds: Bounds, body: &str, anchor: &str) {
        let id = self.id();
        let size = transform(bounds);
        let _ = write!(
            self.xml,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name} {id}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>{size}</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="{anchor}"><a:normAutofit/></a:bodyPr><a:lstStyle/>{body}</p:txBody></p:sp>"#
        );
    }

    fn bar(&mut self, bounds: Bounds, color: &str) {
        let id = self.id();
        let size = transform(bounds);
        let _ = write!(
            self.xml,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Bar {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm>{size}</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#
        );
    }

    fn title(&mut self, title: &str, theme: &Palette) {
        self.bar((MARGIN, 520_000, 420_000, 54_000), theme.accent);
        self.text(
            "Title",
            (MARGIN, 640_000, CONTENT_WIDTH, 820_000),
            &plain(title, theme, 30, true, None),
            "b",
        );
    }

    fn table(&mut self, headers: &[String], rows: &[Vec<String>], theme: &Palette) {
        let id = self.id();
        let columns = rows
            .iter()
            .map(Vec::len)
            .chain([headers.len(), 1])
            .max()
            .unwrap_or(1);
        let column = CONTENT_WIDTH / columns as i64;
        let row_height = 480_000;
        let height = row_height * (rows.len() as i64 + 1);
        let size = transform((MARGIN, 1_700_000, column * columns as i64, height));
        let grid = format!(r#"<a:gridCol w="{column}"/>"#).repeat(columns);
        let borders: String = ["lnL", "lnR", "lnT", "lnB"].iter()
            .map(|side| format!(r#"<a:{side} w="6350"><a:solidFill><a:srgbClr val="D9DDE1"/></a:solidFill></a:{side}>"#))
            .collect();
        let row = |cells: &[String], header: bool, index: usize| {
            let mut row = format!(r#"<a:tr h="{row_height}">"#);
            let background = if header {
                theme.accent
            } else if index % 2 == 1 {
                theme.soft
            } else {
                theme.surface
            };
            for index in 0..columns {
                let text = cells.get(index).map(String::as_str).unwrap_or("");
                let text = plain(
                    text,
                    theme,
                    if header { 14 } else { 13 },
                    header,
                    header.then_some(theme.surface),
                );
                let _ = write!(
                    row,
                    r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{text}</a:txBody><a:tcPr marL="91440" marR="91440" marT="45720" marB="45720" anchor="ctr">{borders}<a:solidFill><a:srgbClr val="{background}"/></a:solidFill></a:tcPr></a:tc>"#
                );
            }
            row.push_str("</a:tr>");
            row
        };
        let header = row(headers, true, 0);
        let rows: String = rows
            .iter()
            .enumerate()
            .map(|(index, cells)| row(cells, false, index))
            .collect();
        let _ = write!(
            self.xml,
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Table {id}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm>{size}</p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1" bandRow="1"/><a:tblGrid>{grid}</a:tblGrid>{header}{rows}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#
        );
    }

    fn stats(&mut self, items: &[Stat], theme: &Palette) {
        let gap = 228_600;
        let count = items.len().max(1) as i64;
        let width = (CONTENT_WIDTH - gap * (count - 1)) / count;
        for (index, item) in items.iter().enumerate() {
            let x = MARGIN + index as i64 * (width + gap);
            let value = plain(&item.value, theme, 44, true, Some(theme.accent));
            let label = run(
                &item.label,
                theme,
                16,
                TextStyle {
                    color: Some(theme.muted),
                    ..Default::default()
                },
            );
            let body = format!(
                r#"{value}<a:p><a:pPr><a:spcBef><a:spcPts val="600"/></a:spcBef></a:pPr>{label}</a:p>"#
            );
            self.bar((x, 2_000_000, width, 2_300_000), theme.soft);
            self.text(
                "Figure",
                (x + gap, 2_200_000, width - 2 * gap, 1_900_000),
                &body,
                "ctr",
            );
        }
    }

    fn cover(&mut self, title: &str, subtitle: &str, label: &str, theme: &Palette) {
        let inner_margin = 2 * MARGIN;
        let inner_width = WIDTH - 2 * inner_margin;
        self.bar((0, 0, 228_600, HEIGHT), theme.accent);
        if !label.is_empty() {
            let text = plain(&label.to_uppercase(), theme, 14, true, Some(theme.accent));
            self.text(
                "Kind",
                (inner_margin, 1_900_000, inner_width, 400_000),
                &text,
                "b",
            );
        }
        self.text(
            "Title",
            (inner_margin, 2_350_000, inner_width, 1_600_000),
            &plain(title, theme, 44, true, None),
            "ctr",
        );
        if !subtitle.is_empty() {
            let text = plain(subtitle, theme, 20, false, Some(theme.muted));
            self.text(
                "Subtitle",
                (inner_margin, 4_050_000, inner_width, 1_100_000),
                &text,
                "t",
            );
        }
    }

    fn footer(&mut self, theme: &Palette, number: usize, total: usize) {
        let number = run(
            &format!("{number} / {total}"),
            theme,
            10,
            TextStyle {
                color: Some(theme.muted),
                ..Default::default()
            },
        );
        let footer = format!(r#"<a:p><a:pPr algn="r"/>{number}</a:p>"#);
        self.text(
            "Page",
            (
                WIDTH - MARGIN - 1_200_000,
                HEIGHT - 500_000,
                1_200_000,
                260_000,
            ),
            &footer,
            "t",
        );
    }
}

fn slide_xml(slide: &Slide, theme: &Palette, number: usize, total: usize) -> String {
    let mut shapes = Shapes::default();
    match slide {
        Slide::Title {
            title,
            subtitle,
            label,
        } => shapes.cover(title, subtitle, label, theme),
        Slide::Text { title, lines } => {
            shapes.title(title, theme);
            let size = if lines.iter().map(slide_weight).sum::<usize>() <= 4 {
                24
            } else {
                18
            };
            let body: String = lines
                .iter()
                .map(|line| paragraph(line, theme, size))
                .collect();
            shapes.text(
                "Body",
                (MARGIN, 1_700_000, CONTENT_WIDTH, HEIGHT - 2_400_000),
                &body,
                "t",
            );
        }
        Slide::Table {
            title,
            headers,
            rows,
        } => {
            shapes.title(title, theme);
            shapes.table(headers, rows, theme);
        }
        Slide::Stats { title, items } => {
            shapes.title(title, theme);
            shapes.stats(items, theme);
        }
    }
    if !matches!(slide, Slide::Title { .. }) {
        shapes.footer(theme, number, total);
    }
    let surface = theme.surface;
    let body = shapes.xml;
    format!(
        r#"{HEAD}<p:sld {NS}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="{surface}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>{GROUP_PROPS}<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>{body}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"#
    )
}

const GROUP_PROPS: &str =
    r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"#;
const COLOR_MAP: &str = r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#;
const MASTER_BACKGROUND: &str =
    r#"<p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>"#;

fn theme_xml(theme: &Palette) -> String {
    let Palette {
        accent,
        text,
        muted,
        font,
        ..
    } = theme;
    let accents: String = (1..=6)
        .map(|i| format!(r#"<a:accent{i}><a:srgbClr val="{accent}"/></a:accent{i}>"#))
        .collect();
    let scheme = format!(
        r#"<a:clrScheme name="scTerra"><a:dk1><a:srgbClr val="{text}"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>{accents}<a:hlink><a:srgbClr val="{accent}"/></a:hlink><a:folHlink><a:srgbClr val="{muted}"/></a:folHlink></a:clrScheme>"#
    );
    let font = xml(font);
    let font_body =
        format!(r#"<a:latin typeface="{font}"/><a:ea typeface=""/><a:cs typeface=""/>"#);
    let font_scheme = format!(
        r#"<a:fontScheme name="scTerra"><a:majorFont>{font_body}</a:majorFont><a:minorFont>{font_body}</a:minorFont></a:fontScheme>"#
    );
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#.repeat(3);
    let line =
        r#"<a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#.repeat(3);
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3);
    let format = format!(
        r#"<a:fmtScheme name="scTerra"><a:fillStyleLst>{fill}</a:fillStyleLst><a:lnStyleLst>{line}</a:lnStyleLst><a:effectStyleLst>{effect}</a:effectStyleLst><a:bgFillStyleLst>{fill}</a:bgFillStyleLst></a:fmtScheme>"#
    );
    format!(
        r#"{HEAD}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="scTerra"><a:themeElements>{scheme}{font_scheme}{format}</a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"#
    )
}

fn slide_master() -> String {
    format!(
        r#"{HEAD}<p:sldMaster {NS}><p:cSld>{MASTER_BACKGROUND}<p:spTree>{GROUP_PROPS}<p:grpSpPr/></p:spTree></p:cSld>{COLOR_MAP}<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="3200"/></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>"#
    )
}

fn layout() -> String {
    format!(
        r#"{HEAD}<p:sldLayout {NS} type="blank" preserve="1"><p:cSld name="Blank"><p:spTree>{GROUP_PROPS}<p:grpSpPr/></p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"#
    )
}

const EMPTY_NOTES: &str = r#"<a:p><a:endParaRPr lang="en-US"/></a:p>"#;

fn notes_placeholder(body: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Notes Placeholder 1"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="685800" y="4400550"/><a:ext cx="5486400" cy="3600450"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{body}</p:txBody></p:sp>"#
    )
}

fn notes_master() -> String {
    let placeholder = notes_placeholder(EMPTY_NOTES);
    format!(
        r#"{HEAD}<p:notesMaster {NS}><p:cSld>{MASTER_BACKGROUND}<p:spTree>{GROUP_PROPS}<p:grpSpPr/>{placeholder}</p:spTree></p:cSld>{COLOR_MAP}<p:notesStyle><a:lvl1pPr><a:defRPr sz="1200"/></a:lvl1pPr></p:notesStyle></p:notesMaster>"#
    )
}

fn notes_slide(text: &str) -> String {
    let text: String = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            format!(
                r#"<a:p><a:r><a:rPr lang="en-US" sz="1200" dirty="0"/><a:t>{}</a:t></a:r></a:p>"#,
                xml(line)
            )
        })
        .collect();
    let text = if text.is_empty() { EMPTY_NOTES } else { &text };
    let placeholder = notes_placeholder(text);
    format!(
        r#"{HEAD}<p:notes {NS}><p:cSld><p:spTree>{GROUP_PROPS}<p:grpSpPr/>{placeholder}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"#
    )
}

fn content_types(slides: usize, with_notes: bool) -> String {
    let mut types = format!(r#"{HEAD}<Types xmlns="{TYPE_NS}">{TYPE_DEFAULTS}"#);
    let mut add = |part: &str, content: &str| {
        let _ = write!(
            types,
            r#"<Override PartName="/{part}" ContentType="application/vnd.{content}+xml"/>"#
        );
    };
    add(
        "ppt/presentation.xml",
        "openxmlformats-officedocument.presentationml.presentation.main",
    );
    add(
        "ppt/slideMasters/slideMaster1.xml",
        "openxmlformats-officedocument.presentationml.slideMaster",
    );
    add(
        "ppt/slideLayouts/slideLayout1.xml",
        "openxmlformats-officedocument.presentationml.slideLayout",
    );
    add(
        "ppt/theme/theme1.xml",
        "openxmlformats-officedocument.theme",
    );
    add(
        "docProps/core.xml",
        "openxmlformats-package.core-properties",
    );
    for index in 1..=slides {
        add(
            &format!("ppt/slides/slide{index}.xml"),
            "openxmlformats-officedocument.presentationml.slide",
        );
    }
    if with_notes {
        add(
            "ppt/notesMasters/notesMaster1.xml",
            "openxmlformats-officedocument.presentationml.notesMaster",
        );
        add(
            "ppt/theme/theme2.xml",
            "openxmlformats-officedocument.theme",
        );
        for index in 1..=slides {
            add(
                &format!("ppt/notesSlides/notesSlide{index}.xml"),
                "openxmlformats-officedocument.presentationml.notesSlide",
            );
        }
    }
    types.push_str("</Types>");
    types
}

fn presentation(slides: usize, with_notes: bool) -> String {
    let notes = if with_notes {
        format!(
            r#"<p:notesMasterIdLst><p:notesMasterId r:id="rId{}"/></p:notesMasterIdLst>"#,
            slides + 3
        )
    } else {
        String::new()
    };
    let ids: String = (0..slides)
        .map(|index| format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, index + 256, index + 3))
        .collect();
    format!(
        r#"{HEAD}<p:presentation {NS} saveSubsetFonts="1"><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>{notes}<p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{WIDTH}" cy="{HEIGHT}"/><p:notesSz cx="6858000" cy="9144000"/><p:defaultTextStyle><a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr></p:defaultTextStyle></p:presentation>"#
    )
}

fn presentation_relationships(count: usize, with_notes: bool) -> String {
    let targets: Vec<_> = (1..=count)
        .map(|index| format!("slides/slide{index}.xml"))
        .collect();
    let mut entries = vec![
        ("slideMaster", "slideMasters/slideMaster1.xml"),
        ("theme", "theme/theme1.xml"),
    ];
    entries.extend(targets.iter().map(|target| ("slide", target.as_str())));
    if with_notes {
        entries.push(("notesMaster", "notesMasters/notesMaster1.xml"));
    }
    relationships(&entries)
}

/// Exports a report as a PowerPoint deck, with optional speaker notes in slide order.
pub fn report_pptx(report: &Report, notes: &[String]) -> io::Result<Vec<u8>> {
    let theme = palette(&report.theme);
    let slides = report_slides(report);
    let count = slides.len();
    let with_notes = notes.iter().any(|note| !note.trim().is_empty());
    let root = relationships(&[
        ("officeDocument", "ppt/presentation.xml"),
        (
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
            "docProps/core.xml",
        ),
    ]);
    let core = format!(
        r#"{HEAD}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>scTerra</dc:creator></cp:coreProperties>"#,
        xml(&report.title)
    );
    let mut parts = vec![
        (
            "[Content_Types].xml".to_owned(),
            content_types(count, with_notes),
        ),
        ("_rels/.rels".to_owned(), root),
        ("docProps/core.xml".to_owned(), core),
        (
            "ppt/presentation.xml".to_owned(),
            presentation(count, with_notes),
        ),
        (
            "ppt/_rels/presentation.xml.rels".to_owned(),
            presentation_relationships(count, with_notes),
        ),
        (
            "ppt/slideMasters/slideMaster1.xml".to_owned(),
            slide_master(),
        ),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels".to_owned(),
            relationships(&[
                ("slideLayout", "../slideLayouts/slideLayout1.xml"),
                ("theme", "../theme/theme1.xml"),
            ]),
        ),
        ("ppt/slideLayouts/slideLayout1.xml".to_owned(), layout()),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels".to_owned(),
            relationships(&[("slideMaster", "../slideMasters/slideMaster1.xml")]),
        ),
        ("ppt/theme/theme1.xml".to_owned(), theme_xml(&theme)),
    ];
    if with_notes {
        parts.extend([
            (
                "ppt/notesMasters/notesMaster1.xml".to_owned(),
                notes_master(),
            ),
            (
                "ppt/notesMasters/_rels/notesMaster1.xml.rels".to_owned(),
                relationships(&[("theme", "../theme/theme2.xml")]),
            ),
            ("ppt/theme/theme2.xml".to_owned(), theme_xml(&theme)),
        ]);
    }
    for (index, slide) in slides.iter().enumerate() {
        let number = index + 1;
        let notes_target = format!("../notesSlides/notesSlide{number}.xml");
        let mut slide_rels = vec![("slideLayout", "../slideLayouts/slideLayout1.xml")];
        if with_notes {
            slide_rels.push(("notesSlide", &notes_target));
        }
        parts.extend([
            (
                format!("ppt/slides/slide{number}.xml"),
                slide_xml(slide, &theme, number, count),
            ),
            (
                format!("ppt/slides/_rels/slide{number}.xml.rels"),
                relationships(&slide_rels),
            ),
        ]);
        if with_notes {
            let text = notes.get(index).map(String::as_str).unwrap_or("");
            parts.extend([
                (
                    format!("ppt/notesSlides/notesSlide{number}.xml"),
                    notes_slide(text),
                ),
                (
                    format!("ppt/notesSlides/_rels/notesSlide{number}.xml.rels"),
                    relationships(&[
                        ("notesMaster", "../notesMasters/notesMaster1.xml"),
                        ("slide", &format!("../slides/slide{number}.xml")),
                    ]),
                ),
            ]);
        }
    }
    zip(parts)
}
