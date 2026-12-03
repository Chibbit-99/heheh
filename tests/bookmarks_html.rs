use scterra::bookmarks_html::{
    BookmarkFileTooLarge, ExportBookmark, ExportFolder, ImportedBookmark, MAX_BOOKMARK_FILE_BYTES,
    MAX_IMPORTED_BOOKMARKS, bookmarks_html, parse_bookmarks_html,
};
use std::sync::Arc;

fn bookmark<'a>(
    url: &'a str,
    title: &'a str,
    group_id: Option<i64>,
    position: i64,
) -> ExportBookmark<'a> {
    ExportBookmark {
        url,
        title,
        created_at: 1_700_000_000_000,
        group_id,
        position,
    }
}

fn imported(url: &str, title: &str, path: &[&str]) -> ImportedBookmark {
    ImportedBookmark {
        url: url.into(),
        title: title.into(),
        folder: path.iter().copied().map(Arc::from).collect(),
    }
}

#[test]
fn writes_folders_and_bookmarks_in_order_and_round_trips() {
    let folders = [
        ExportFolder {
            id: 1,
            name: "Work",
            parent_id: None,
            position: 1,
        },
        ExportFolder {
            id: 2,
            name: "Docs & guides",
            parent_id: Some(1),
            position: 0,
        },
    ];
    let bookmarks = [
        bookmark("https://news.example.com/", "News", None, 0),
        bookmark(
            "https://work.example.com/?a=1&b=2",
            "Board <team>",
            Some(1),
            1,
        ),
        bookmark("https://docs.example.com/", "Docs", Some(2), 0),
    ];
    let html = bookmarks_html(&bookmarks, &folders, 1_700_000_000_000);
    assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
    assert!(html.contains("PERSONAL_TOOLBAR_FOLDER=\"true\">Bookmarks bar</H3>"));
    assert!(html.contains("HREF=\"https://work.example.com/?a=1&amp;b=2\""));
    assert!(html.contains(">Board &lt;team&gt;</A>"));
    assert_eq!(
        parse_bookmarks_html(&html).unwrap(),
        [
            imported("https://news.example.com/", "News", &[]),
            imported(
                "https://docs.example.com/",
                "Docs",
                &["Work", "Docs & guides"]
            ),
            imported(
                "https://work.example.com/?a=1&b=2",
                "Board <team>",
                &["Work"]
            ),
        ]
    );
}

#[test]
fn reads_chrome_and_firefox_toolbar_fixtures() {
    let chrome = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
    <DT><H3 ADD_DATE="1" LAST_MODIFIED="2" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>
    <DL><p>
        <DT><A HREF="https://a.example/" ADD_DATE="1" ICON="data:image/png;base64,AAA">A&#39;s page</A>
        <DT><A HREF="file:///tmp/article.html">Local file</A>
    </DL><p>
    <DT><H3 ADD_DATE="1">Other bookmarks</H3>
    <DL><p>
        <DT><A HREF='https://b.example/x'>B</A>
        <DT><A HREF="place:sort=8">Recent tags</A>
    </DL><p>
</DL><p>"#;
    assert_eq!(
        parse_bookmarks_html(chrome).unwrap(),
        [
            imported("https://a.example/", "A's page", &[]),
            imported("https://b.example/x", "B", &["Other bookmarks"]),
        ]
    );

    let firefox = r#"<DL><p><DT><H3>Bookmarks Menu</H3><DL><p><DT><A HREF="https://c.example/">C</A></DL><p><DT><H3 PERSONAL_TOOLBAR_FOLDER="true">Bookmarks Toolbar</H3><DL><p><DT><A HREF="https://d.example/">D</A></DL><p></DL>"#;
    assert_eq!(
        parse_bookmarks_html(firefox).unwrap(),
        [
            imported("https://c.example/", "C", &["Bookmarks Menu"]),
            imported("https://d.example/", "D", &[]),
        ]
    );
    assert!(
        parse_bookmarks_html("<html><body>No bookmarks here</body></html>")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn parses_actual_href_attributes_and_decodes_plain_labels() {
    let html = r#"<dl>
<h3>  <b>Work</b> &#x1F680; </h3><dl>
<a title='HREF=https://wrong.test/' HREF=https://right.test/ data-href=https://wrong.test/>&nbsp;<b>A</b>&amp;B &#x1F680; &#xD800; &unknown;</a>
<a data-href="https://wrong.test/">Not an anchor</a>
<a href="https://">Invalid URL</a>
</dl></dl>"#;
    assert_eq!(
        parse_bookmarks_html(html).unwrap(),
        [imported(
            "https://right.test/",
            "A&B 🚀 &#xD800; &unknown;",
            &["Work 🚀"]
        )]
    );
}

#[test]
fn enforces_import_limits_and_shares_folder_text() {
    let mut html = String::from("<dl>");
    for level in 1..=12 {
        html.push_str(&format!("<h3>Folder {level}</h3><dl>"));
    }
    let label = "😀".repeat(300);
    html.push_str(&format!(
        "<a href=https://one.test>{label}</a><a href=https://two.test>Two</a>"
    ));
    let items = parse_bookmarks_html(&html).unwrap();
    assert_eq!(items[0].title.encode_utf16().count(), 500);
    assert_eq!(items[0].folder.len(), 8);
    assert_eq!(&*items[0].folder[7], "Folder 8");
    assert!(Arc::ptr_eq(&items[0].folder[0], &items[1].folder[0]));

    let many = "<a href=https://example.test/>A</a>".repeat(MAX_IMPORTED_BOOKMARKS + 5);
    assert_eq!(
        parse_bookmarks_html(&many).unwrap().len(),
        MAX_IMPORTED_BOOKMARKS
    );
    let oversized = " ".repeat(MAX_BOOKMARK_FILE_BYTES + 1);
    assert_eq!(parse_bookmarks_html(&oversized), Err(BookmarkFileTooLarge));
}

#[test]
fn export_escapes_quotes_and_uses_address_when_title_is_empty() {
    let html = bookmarks_html(
        &[bookmark("https://a.test/?q=\"&x=1", "", None, 0)],
        &[ExportFolder {
            id: 1,
            name: "\"<name>\"",
            parent_id: None,
            position: 1,
        }],
        -1,
    );
    assert!(html.contains("ADD_DATE=\"-1\""));
    assert!(html.contains("HREF=\"https://a.test/?q=&quot;&amp;x=1\""));
    assert!(html.contains(">&quot;&lt;name&gt;&quot;</H3>"));
    assert_eq!(
        parse_bookmarks_html(&html).unwrap(),
        [imported(
            "https://a.test/?q=\"&x=1",
            "https://a.test/?q=\"&x=1",
            &[]
        )]
    );
}
