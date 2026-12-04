use base64::Engine;
use scterra::page_tools::complete_save::write_complete;
use std::fs;

fn archive(parts: &[(&str, &str, Option<&str>, &[u8])]) -> String {
    let mut result = "MIME-Version: 1.0\r\nContent-Type: multipart/related;\r\n boundary=\"test-boundary\"\r\n\r\n".to_owned();
    for (location, kind, id, bytes) in parts {
        result.push_str(&format!("--test-boundary\r\nContent-Type: {kind}\r\nContent-Location: {location}\r\nContent-Transfer-Encoding: base64\r\n"));
        if let Some(id) = id {
            result.push_str(&format!("Content-ID: <{id}>\r\n"));
        }
        result.push_str(&format!(
            "\r\n{}\r\n",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ));
    }
    result.push_str("--test-boundary--\r\n");
    result
}

#[test]
fn complete_bundle_rewrites_html_css_imports_inline_styles_srcset_frames_and_base_urls() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("Saved #1.html");
    let html = br##"<!doctype html><html><head><base href="https://site.test/assets/">
<link rel="stylesheet" href="style.css"><style>.inline { background: url(pic.png); }</style></head><body>
<img src="pic.png" srcset="pic.png 1x, pic.png 2x"><img srcset="data:image/png;base64,AAAA 1x, pic.png 2x"><div style="background:url(pic.png)">Rendered content</div>
<iframe src="cid:frame@example"></iframe><a href="/not-captured">Remote link</a><a href="#local">Local</a>
<script>const untouched = 'https://site.test/assets/pic.png';</script></body></html>"##;
    let css = br#"@import "extra.css"; .pic{background:url("pic.png")} .text:after{content:"url(pic.png)"} /* url(pic.png) */ .fragment{background:url(pic.png#part)} .escaped{background:url(p\69 c.png)} .set{background:image-set("pic.png" 1x, url(pic.png) 2x)}"#;
    let data = archive(&[
        (
            "https://site.test/page",
            "text/html; charset=utf-8",
            None,
            html,
        ),
        ("https://site.test/assets/style.css", "text/css", None, css),
        (
            "https://site.test/assets/extra.css",
            "text/css",
            None,
            b".extra { color: red }",
        ),
        (
            "https://site.test/assets/pic.png",
            "image/png",
            None,
            b"\0\xffPNGbytes",
        ),
        (
            "https://site.test/frame",
            "text/html",
            Some("frame@example"),
            br#"<img src="/assets/pic.png"><a href="/page">Back</a>"#,
        ),
    ]);
    let assets = write_complete(&output, &data).unwrap();
    assert_eq!(assets.parent(), Some(directory.path()));
    let folder = assets.file_name().unwrap().to_str().unwrap();
    let html = fs::read_to_string(output).unwrap();
    assert!(html.contains(&format!("{folder}/resource-1.css")), "{html}");
    assert!(html.contains(&format!("{folder}/resource-3.png")));
    assert!(html.contains(&format!("{folder}/resource-4.html")));
    assert!(html.contains("Rendered content"));
    assert!(html.contains("data:image/png;base64,AAAA 1x,"));
    assert!(!html.contains("<base"));
    assert!(html.contains("href=\"https://site.test/not-captured\""));
    assert!(html.contains("href=\"#local\""));
    assert!(html.contains("const untouched = 'https://site.test/assets/pic.png'"));
    let css = fs::read_to_string(assets.join("resource-1.css")).unwrap();
    assert!(css.contains("@import \"resource-2.css\""), "{css}");
    assert!(css.contains("url(\"resource-3.png\")"), "{css}");
    assert!(css.contains("content:\"url(pic.png)\""));
    assert!(css.contains("/* url(pic.png) */"));
    assert!(css.contains("url(\"resource-3.png#part\")"), "{css}");
    assert!(
        css.contains(".escaped{background:url(\"resource-3.png\")}"),
        "{css}"
    );
    assert!(
        css.contains("image-set(\"resource-3.png\" 1x, url(\"resource-3.png\") 2x)"),
        "{css}"
    );
    assert_eq!(
        fs::read(assets.join("resource-3.png")).unwrap(),
        b"\0\xffPNGbytes"
    );
    let frame = fs::read_to_string(assets.join("resource-4.html")).unwrap();
    assert!(frame.contains("src=\"resource-3.png\""), "{frame}");
    assert!(frame.contains("../Saved%20%231%2Ehtml"), "{frame}");
}

#[test]
fn quoted_printable_unicode_and_soft_breaks_are_decoded_without_fetching() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("page.html");
    let data = "Content-Type: multipart/related; boundary=b\r\n\r\n--b\r\nContent-Type: text/html; charset=UTF-8\r\nContent-Location: https://example.test/\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<p>caf=C3=A9 ren=\r\ndered</p>\r\n--b--\r\n";
    write_complete(&output, data).unwrap();
    assert!(
        fs::read_to_string(output)
            .unwrap()
            .contains("café rendered")
    );
}

#[test]
fn malformed_snapshots_do_not_replace_html_or_leave_resource_directories() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("page.html");
    fs::write(&output, "Keep old file").unwrap();
    let valid = archive(&[("https://site.test/", "text/html", None, b"<p>Saved</p>")]);
    let cases = [
        String::from("not MIME"),
        valid.replace("--test-boundary--", "missing-close"),
        valid.replace(
            "Content-Transfer-Encoding: base64",
            "Content-Transfer-Encoding: unsupported",
        ),
        valid.replace(
            "Content-Type: text/html",
            "Content-Type: text/html; charset=windows-1252",
        ),
        valid.replace("Content-Location:", "Ignored:"),
        archive(&[
            ("https://site.test/", "text/html", None, b"one"),
            ("https://site.test/", "text/css", None, b"two"),
        ]),
    ];
    for data in cases {
        assert!(write_complete(&output, &data).is_err());
        assert_eq!(fs::read_to_string(&output).unwrap(), "Keep old file");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}

#[test]
fn resource_locations_and_content_ids_never_become_filesystem_paths() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("page.html");
    let data = archive(&[
        (
            "https://site.test/",
            "text/html",
            None,
            br#"<img src="https://host.test/../../escape.png">"#,
        ),
        (
            "https://host.test/../../escape.png",
            "image/png",
            Some("../../outside"),
            b"binary",
        ),
    ]);
    let assets = write_complete(&output, &data).unwrap();
    assert_eq!(fs::read_dir(&assets).unwrap().count(), 1);
    assert_eq!(fs::read(assets.join("resource-1.png")).unwrap(), b"binary");
    assert!(!directory.path().join("escape.png").exists());
    // Replacing the root creates a fresh directory rather than deleting or
    // overwriting another folder (including a symlink chosen by a site).
    fs::write(assets.join("user-file"), "Keep").unwrap();
    let second = write_complete(&output, &data).unwrap();
    assert_ne!(assets, second);
    assert_eq!(
        fs::read_to_string(assets.join("user-file")).unwrap(),
        "Keep"
    );
}

#[test]
fn deep_documents_and_excess_parts_fail_without_replacing_existing_files() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("page.html");
    fs::write(&output, "Original").unwrap();
    let deep = format!("{}text{}", "<div>".repeat(260), "</div>".repeat(260));
    let snapshot = archive(&[("https://site.test/", "text/html", None, deep.as_bytes())]);
    assert!(write_complete(&output, &snapshot).is_err());
    let mut snapshot = String::from("Content-Type: multipart/related; boundary=b\r\n\r\n");
    for index in 0..2049 {
        snapshot.push_str(&format!("--b\r\nContent-Type: text/html\r\nContent-Location: https://site.test/{index}\r\n\r\nBody\r\n"));
    }
    snapshot.push_str("--b--\r\n");
    assert!(write_complete(&output, &snapshot).is_err());
    let duplicate_id = archive(&[
        ("https://site.test/", "text/html", Some("same"), b"root"),
        (
            "https://site.test/image.png",
            "image/png",
            Some("same"),
            b"image",
        ),
    ]);
    assert!(write_complete(&output, &duplicate_id).is_err());
    assert_eq!(fs::read_to_string(output).unwrap(), "Original");
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[test]
fn failed_root_replacement_cleans_staged_resources_and_keeps_existing_directory() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("page.html");
    fs::create_dir(&output).unwrap();
    fs::write(output.join("keep"), "User content").unwrap();
    let snapshot = archive(&[
        (
            "https://site.test/",
            "text/html",
            None,
            br#"<img src="/image.png">"#,
        ),
        ("https://site.test/image.png", "image/png", None, b"image"),
    ]);
    assert!(write_complete(&output, &snapshot).is_err());
    assert_eq!(
        fs::read_to_string(output.join("keep")).unwrap(),
        "User content"
    );
    assert_eq!(
        fs::read_dir(directory.path()).unwrap().count(),
        1,
        "no staged resources or temporary root files are left behind"
    );
}

#[test]
fn rewritten_css_drops_its_now_invalid_integrity_but_remote_checks_remain() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("page.html");
    let snapshot = archive(&[
        ("https://site.test/", "text/html", None, br#"<link rel="stylesheet" href="/captured.css" integrity="stale-hash" crossorigin="anonymous"><link rel="stylesheet" href="https://remote.test/style.css" integrity="keep-remote-hash" crossorigin="anonymous"><script type="module" src="/module.mjs"></script>"#),
        ("https://site.test/captured.css", "text/css", None, b"body{color:red}"),
        ("https://site.test/module.mjs", "text/javascript", None, b"export const captured = 1;"),
    ]);
    let assets = write_complete(&output, &snapshot).unwrap();
    let html = fs::read_to_string(&output).unwrap();
    assert!(!html.contains("stale-hash"));
    assert!(html.contains("keep-remote-hash"));
    assert!(html.contains("https://remote.test/style.css"));
    assert_eq!(html.matches("crossorigin=").count(), 1);
    assert!(html.contains("resource-2.js"));
    assert_eq!(
        fs::read(assets.join("resource-2.js")).unwrap(),
        b"export const captured = 1;"
    );
}
