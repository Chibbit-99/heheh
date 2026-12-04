//! Original savePage.ts filename and extension policies; native bytes are tested
//! separately through the real chooser and Chromium's snapshot/screenshot API.
use scterra::page_tools::save::{SaveType, page_file_name, save_type_for};
use std::path::Path;

#[test]
fn page_filenames_are_portable_bounded_and_fall_back_to_the_host() {
    for (title, address, expected) in [
        (
            " A\\B/C:D*E?F\"G<H>I|J\0K\n L ",
            "https://ignored.test/",
            "A B C D E F G H I J K L",
        ),
        (
            " \t\r\n ",
            "https://example.test:8443/path?q=private",
            "example.test",
        ),
        ("/\\:*?\"<>|", "file:///home/local.html", "page"),
        ("", "not a url", "page"),
        (
            "  A   rendered\tpage  ",
            "https://example.test/",
            "A rendered page",
        ),
    ] {
        assert_eq!(page_file_name(title, address), expected);
    }
    assert_eq!(
        page_file_name(&"a".repeat(140), "https://example.test/"),
        "a".repeat(120)
    );
}

#[test]
fn save_formats_follow_only_the_final_extension_case_insensitively() {
    for filename in ["page.mhtml", "page.MHTML", "page.mht", "page.MhT"] {
        assert_eq!(save_type_for(Path::new(filename)), SaveType::Mhtml);
    }
    for filename in ["page.htm", "page.HTM"] {
        assert_eq!(save_type_for(Path::new(filename)), SaveType::HtmlOnly);
    }
    for filename in [
        "page.html",
        "page.HTML",
        "page",
        "page.mhtml.html",
        "directory.mht/page",
    ] {
        assert_eq!(save_type_for(Path::new(filename)), SaveType::HtmlComplete);
    }
}

#[test]
fn save_title_bounds_count_utf16_and_treat_the_javascript_bom_as_whitespace() {
    let name = page_file_name(&"😀".repeat(100), "https://example.test/");
    assert_eq!(name.encode_utf16().count(), 120);
    assert_eq!(name, "😀".repeat(60));
    // Preserve complete Unicode characters rather than emitting an unpaired surrogate.
    assert_eq!(
        page_file_name(&format!("{}😀", "a".repeat(119)), "https://example.test/"),
        "a".repeat(119)
    );
    assert_eq!(
        page_file_name("\u{feff}A\u{feff}B\u{feff}", "https://example.test/"),
        "A B"
    );
    assert_eq!(
        page_file_name("\u{feff}", "https://example.test/"),
        "example.test"
    );
}
