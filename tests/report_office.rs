use std::{collections::BTreeMap, io::Read};

use flate2::read::DeflateDecoder;
use scterra::reports::{
    export::{ReportSave, write_report},
    notes::{parse_notes, speaker_notes},
    office::{report_docx, report_pptx},
    report::{Report, ReportBlock},
    slides::{Slide, report_slides},
};
use serde_json::json;

fn sample() -> Report {
    serde_json::from_value(json!({
        "kind": "Study notes",
        "title": "Limited Public Transport",
        "summary": "How access to public transport affects daily life.",
        "theme": "notebook",
        "blocks": [
            {"type": "callout", "text": "Without a nearby, frequent service, getting to work, school and care takes longer & costs more."},
            {"type": "heading", "level": 2, "text": "Slide 1: Define the issue"},
            {"type": "paragraph", "text": "Limited public transport means services are infrequent, far away or missing."},
            {"type": "list", "ordered": false, "items": ["Long waits between buses", "Few routes outside town centres", "No evening or weekend services"]},
            {"type": "heading", "level": 2, "text": "Slide 2: In the chosen location"},
            {"type": "stats", "items": [{"value": "38%", "label": "live more than 800 m from a stop"}, {"value": "40 min", "label": "between buses"}]},
            {"type": "table", "headers": ["Year", "What changed"], "rows": [["2012", "Route 12 cut"], ["2019", "Evening buses stopped"]]},
            {"type": "heading", "level": 2, "text": "Test yourself"},
            {"type": "quiz", "items": [{"question": "What is a headway?", "answer": "The time between buses on a route."}]}
        ],
        "sources": [{"n": 1, "title": "Transport survey", "url": "https://example.com/survey"}]
    })).unwrap()
}

fn slide_title(slide: &Slide) -> &str {
    match slide {
        Slide::Title { title, .. }
        | Slide::Text { title, .. }
        | Slide::Table { title, .. }
        | Slide::Stats { title, .. } => title,
    }
}

fn archive(bytes: &[u8]) -> BTreeMap<String, String> {
    let short = |at| u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()) as usize;
    let word = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let end = bytes.len() - 22;
    assert_eq!(&bytes[end..end + 4], b"PK\x05\x06");
    let mut central = word(end + 16);
    assert_eq!(central + word(end + 12), end);
    let entries = (0..short(end + 10))
        .map(|_| {
            assert_eq!(&bytes[central..central + 4], b"PK\x01\x02");
            let local = word(central + 42);
            assert_eq!(&bytes[local..local + 4], b"PK\x03\x04");
            assert_eq!(short(local + 8), 8);
            let length = short(local + 26);
            let name = std::str::from_utf8(&bytes[local + 30..local + 30 + length]).unwrap();
            assert_eq!(
                name.as_bytes(),
                &bytes[central + 46..central + 46 + short(central + 28)]
            );
            let content = local + 30 + length + short(local + 28);
            let mut text = String::new();
            DeflateDecoder::new(&bytes[content..content + word(local + 18)])
                .read_to_string(&mut text)
                .unwrap();
            assert_eq!(text.len(), word(local + 22));
            assert_eq!(
                crc32fast::hash(text.as_bytes()) as usize,
                word(central + 16)
            );
            central += 46 + length + short(central + 30) + short(central + 32);
            (name.to_owned(), text)
        })
        .collect();
    assert_eq!(central, end);
    entries
}

#[test]
fn sections_and_special_blocks_are_separate_slides() {
    let slides = report_slides(&sample());
    let shapes: Vec<_> = slides
        .iter()
        .map(|slide| {
            let kind = match slide {
                Slide::Title { .. } => "title",
                Slide::Text { .. } => "text",
                Slide::Table { .. } => "table",
                Slide::Stats { .. } => "stats",
            };
            format!("{kind}: {}", slide_title(slide))
        })
        .collect();
    assert_eq!(
        shapes,
        [
            "title: Limited Public Transport",
            "text: Overview",
            "text: Slide 1: Define the issue",
            "stats: Slide 2: In the chosen location",
            "table: Slide 2: In the chosen location (continued)",
            "text: Test yourself",
            "text: Sources",
        ]
    );
}

#[test]
fn long_sections_continue_across_multiple_slides() {
    let mut report = sample();
    report.sources = None;
    report.blocks = vec![
        ReportBlock::Heading {
            level: 2,
            text: "Long".to_owned(),
        },
        ReportBlock::List {
            ordered: false,
            items: (0..30).map(|i| format!("Point {i}")).collect(),
        },
    ];
    let slides = report_slides(&report);
    let names: Vec<_> = slides.iter().skip(1).map(slide_title).collect();
    assert_eq!(names, ["Long", "Long (continued)", "Long (continued)"]);
}

#[test]
fn slide_package_contains_escaped_text_theme_tables_and_figures() {
    let mut report = sample();
    report.title = "Transport \u{1} & <options>".to_owned();
    let bytes = report_pptx(&report, &[]).unwrap();
    assert!(bytes.starts_with(b"PK"));
    assert_eq!(bytes, report_pptx(&report, &[]).unwrap());
    let parts = archive(&bytes);
    assert!(parts["ppt/slides/slide1.xml"].contains("Transport  &amp; &lt;options&gt;"));
    assert!(!parts["ppt/slides/slide1.xml"].contains('\u{1}'));
    assert!(parts["ppt/slides/slide2.xml"].contains("longer &amp; costs more"));
    assert!(parts["ppt/slides/slide4.xml"].contains("name=\"Figure"));
    assert!(parts["ppt/slides/slide5.xml"].contains("<a:tbl>"));
    assert!(parts["ppt/slides/slide7.xml"].contains("Transport survey"));
    assert!(parts["ppt/theme/theme1.xml"].contains("Segoe UI"));
    assert!(!parts.keys().any(|part| part.contains("notesSlide")));
}

#[test]
fn speaker_notes_have_per_slide_relationships_and_blanks() {
    let report = sample();
    let parts = archive(&report_pptx(&report, &["Say this & more".into()]).unwrap());
    assert!(parts["ppt/notesSlides/notesSlide1.xml"].contains("Say this &amp; more"));
    assert!(parts["ppt/notesSlides/notesSlide7.xml"].contains("<a:endParaRPr"));
    assert!(parts["ppt/notesMasters/notesMaster1.xml"].contains("Notes Placeholder 1"));
    assert!(parts["ppt/slides/_rels/slide7.xml.rels"].contains("../notesSlides/notesSlide7.xml"));
    assert!(parts["ppt/notesSlides/_rels/notesSlide7.xml.rels"].contains("../slides/slide7.xml"));
    assert!(parts["ppt/presentation.xml"].contains(r#"<p:notesMasterId r:id="rId10"/>"#));
    assert!(parts["ppt/_rels/presentation.xml.rels"].contains(r#"Id="rId10" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster""#));
}

#[test]
fn parses_model_notes_with_markdown_and_missing_entries() {
    assert_eq!(
        parse_notes(
            "Here you go:\n\x60\x60\x60json\n[\"One **bold**\", \"Two\",]\n\x60\x60\x60",
            3
        ),
        ["One bold", "Two", ""]
    );
    assert!(parse_notes("No list here", 2).is_empty());
}

#[tokio::test]
async fn sends_ordered_slides_to_the_speaker_notes_provider() {
    let report = sample();
    let count = report_slides(&report).len();
    let notes = speaker_notes(&report, |_, prompt| async move {
        assert!(prompt.contains("Slide 3\nSlide 1: Define the issue"));
        let notes: Vec<_> = (1..=count).map(|i| format!("Note {i}")).collect();
        Ok::<_, ()>(serde_json::to_string(&notes).unwrap())
    })
    .await
    .unwrap();
    assert_eq!(notes.len(), count);
    assert_eq!(notes[0], "Note 1");
}

#[test]
fn word_package_uses_stable_numbering_plain_text_and_sources() {
    let mut report = sample();
    report.blocks.push(ReportBlock::List {
        ordered: true,
        items: vec!["First <entry>".to_owned()],
    });
    let report_bytes = report_docx(&report).unwrap();
    let parts = archive(&report_bytes);
    let document = &parts["word/document.xml"];
    assert!(document.contains("longer &amp; costs more"));
    assert!(document.contains("First &lt;entry&gt;"));
    assert!(document.contains("<w:tblHeader/>"));
    assert!(document.contains("Answer: The time between buses"));
    assert!(document.contains("Transport survey, https://example.com/survey"));
    assert!(document.contains(r#"<w:numId w:val="1"/>"#));
    assert!(document.contains(r#"<w:numId w:val="2"/>"#));
    assert!(document.contains(r#"<w:numId w:val="3"/>"#));
    assert_eq!(
        parts["word/numbering.xml"]
            .matches("<w:startOverride")
            .count(),
        2
    );
    assert!(
        parts["word/styles.xml"].contains(r#"<w:style w:type="paragraph" w:styleId="Callout">"#)
    );
}

#[test]
fn validated_report_saves_use_the_office_generators() {
    let directory = tempfile::tempdir().unwrap();
    let report = serde_json::to_string(&sample()).unwrap();
    for (extension, part) in [
        ("docx", "word/document.xml"),
        ("pptx", "ppt/slides/slide1.xml"),
    ] {
        let args = [json!("Report"), json!(extension), json!(report)];
        let args = ReportSave::read(&args).unwrap();
        let path = directory.path().join(args.default_filename());
        write_report(&path, args.payload().unwrap(), |_| {
            panic!("Office requires no external document renderer")
        })
        .unwrap();
        let parts = archive(&std::fs::read(path).unwrap());
        assert!(parts[part].contains("Limited Public Transport"));
    }
}
