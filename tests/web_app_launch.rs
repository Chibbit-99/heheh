use scterra::web_app_launch::{
    DesktopEntryError, desktop_entry, desktop_exec, web_app_url_from_argv,
};

#[test]
fn reads_only_the_first_shortcut_flag_and_accepts_only_web_urls() {
    assert_eq!(
        web_app_url_from_argv(["app", "--sc-app=https://a.example/x"]),
        Some("https://a.example/x")
    );
    assert_eq!(
        web_app_url_from_argv(["app", "--sc-app=HTTP://A.example:80/x"]),
        Some("HTTP://A.example:80/x")
    );
    assert!(web_app_url_from_argv(["app", "https://a.example/"]).is_none());
    for bad in [
        "--sc-app=",
        "--sc-app=file:///local/demo.txt",
        "--sc-app=sc://settings",
        "--sc-app=https://user@example.org/",
        "--sc-app= https://example.org/",
        "--sc-app=https://examp\tle.org/",
    ] {
        assert!(
            web_app_url_from_argv(["app", bad, "--sc-app=https://ok.example/"]).is_none(),
            "{bad}"
        );
    }
}

#[test]
fn preserves_argument_boundaries_and_literal_field_codes() {
    assert_eq!(
        desktop_exec(&[
            "/home/a/Alex's Folder/app",
            "--sc-app=https://a.example/?q=100%"
        ])
        .unwrap(),
        r#""/home/a/Alex's Folder/app" "--sc-app=https://a.example/?q=100%%""#
    );
    let backtick = '\u{60}';
    let arg = format!("a\"b$c{backtick}d");
    let escaped = format!("\"a{bs}\"b{bs}$c{bs}{backtick}d\"", bs = r"\\");
    assert_eq!(desktop_exec(&[&arg]).unwrap(), escaped);
    assert_eq!(
        desktop_exec(&[r"a\b", "", "%f"]).unwrap(),
        r#""a\\\\b" "" "%%f""#
    );
}

#[test]
fn desktop_entry_keeps_titles_on_one_line_and_values_literal() {
    let entry = desktop_entry("Demo\r\n\r\nName=Other", &["/usr/bin/example"], "icon").unwrap();
    assert_eq!(
        entry
            .lines()
            .filter(|line| line.starts_with("Name="))
            .count(),
        1
    );
    assert_eq!(
        entry
            .lines()
            .filter(|line| line.starts_with("Exec="))
            .count(),
        1
    );
    assert!(entry.contains("\nName=Demo Name=Other\n"));
    assert!(entry.contains("\nExec=\"/usr/bin/example\"\nIcon=icon\n"));
    let escaped = desktop_entry(r"  My\App ", &["app"], r" icon\path ").unwrap();
    assert!(escaped.contains("\nName=\\s\\sMy\\\\App\\s\n"));
    assert!(escaped.contains("\nIcon=\\sicon\\\\path\\s\n"));
}

#[test]
fn rejects_raw_control_characters_and_malformed_executables() {
    assert_eq!(desktop_exec(&[]), Err(DesktopEntryError::InvalidExecutable));
    assert_eq!(
        desktop_exec(&[""]),
        Err(DesktopEntryError::InvalidExecutable)
    );
    assert_eq!(
        desktop_exec(&["app=name"]),
        Err(DesktopEntryError::InvalidExecutable)
    );
    assert_eq!(
        desktop_entry("Demo", &["app", "argument\nNext=line"], "icon"),
        Err(DesktopEntryError::ControlCharacter)
    );
    assert_eq!(
        desktop_entry("Demo", &["app"], "icon\rName=Another"),
        Err(DesktopEntryError::ControlCharacter)
    );
}
