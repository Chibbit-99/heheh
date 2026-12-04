#![cfg(all(target_os = "linux", feature = "desktop"))]

use std::{
    io::{self, Read, Write},
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use scterra::profile::Data;

struct Browser(Child);

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn xdotool(args: &[&str]) -> String {
    let output = Command::new("xdotool")
        .args(args)
        .output()
        .expect("xdotool");
    assert!(
        output.status.success(),
        "xdotool {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("UTF-8 xdotool output")
        .trim()
        .into()
}

fn wait_for<T>(message: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(result) = check() {
            return result;
        }
        assert!(Instant::now() < deadline, "{message}");
        thread::sleep(Duration::from_millis(40));
    }
}

fn window_with_title(title: &str) -> Option<String> {
    let output = Command::new("xdotool")
        .args(["search", "--onlyvisible", "--name", title])
        .output()
        .ok()?;
    String::from_utf8(output.stdout)
        .ok()?
        .lines()
        .next()
        .map(str::to_owned)
}

fn expect_title(window: &str, title: &str) {
    expect_title_with_diagnostics(window, title, |_| {});
}

fn expect_title_with_diagnostics(window: &str, title: &str, diagnose: impl FnOnce(&str)) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let prefix = format!("{title} — scTerra");
    loop {
        let actual = xdotool(&["getwindowname", window]);
        if actual.starts_with(&prefix) {
            return;
        }
        if Instant::now() >= deadline {
            diagnose(&actual);
            panic!("browser window did not show {title}");
        }
        thread::sleep(Duration::from_millis(40));
    }
}

fn read_profile(directory: &Path) -> Option<Data> {
    serde_json::from_reader(std::fs::File::open(directory.join("profile.json")).ok()?).ok()
}

fn launch(directory: &Path, address: Option<&str>) -> Browser {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scterra"));
    command
        .env("SCTERRA_DATA_DIR", directory)
        .env("XDG_CACHE_HOME", directory.join("cache"))
        .arg("--disable-gpu")
        .arg("--disable-background-networking")
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    if std::env::var_os("SCTERRA_TEST_NO_SANDBOX").is_some() {
        command.arg("--no-sandbox");
    } else {
        command.arg("--disable-setuid-sandbox");
    }
    command.args(address);
    Browser(command.spawn().expect("launch the Rust browser"))
}

fn enter(address: &str) {
    xdotool(&["key", "--delay", "60", "ctrl+l"]);
    xdotool(&["type", "--delay", "15", "--clearmodifiers", address]);
    xdotool(&["key", "Return"]);
}

fn local_page(port: u16, path: &str) -> (&'static str, String) {
    match path {
        "/second" => ("Second smoke page", "<p>Second page text</p>".into()),
        "/private" => ("Private smoke page", "<p>Private window text</p>".into()),
        "/study" => ("Study smoke page", "<p>Study workspace text</p>".into()),
        "/site-panel" => ("Sidebar site fixture", "<p>Loaded in the site panel.</p>".into()),
        "/appearance" => (
            "Site appearance fixture",
            r#"<p id="appearance-target">Test</p><script>setInterval(() => {
                if (getComputedStyle(document.getElementById('appearance-target')).display === 'none')
                    document.title = 'Site appearance applied';
            }, 50)</script>"#.into(),
        ),
        "/other-study" => (
            "Other study smoke page",
            "<p>Second window workspace text</p>".into(),
        ),
        "/article" => (
            "Reader smoke article",
            format!(
                "<article><h1>Reader smoke article</h1><p>{}</p><p>{}</p></article>",
                "A known article is served from the loopback server for the reader view to extract after Chromium has rendered it.",
                "A second paragraph supplies enough text for the article extraction algorithm and lets this check distinguish an article from a navigation page.",
            ),
        ),
        _ => (
            "Rust browser smoke",
            format!(
                "<h1>Local smoke page</h1><a id=internal href=\"sc://history/\">Browser history</a><br><a href=\"http://127.0.0.1:{port}/second\">Next page</a>",
            ),
        ),
    }
}

#[derive(Default)]
struct FixtureLoads {
    article_requested: AtomicUsize,
    article_response_written: AtomicUsize,
    other_study_requested: AtomicUsize,
    other_study_response_written: AtomicUsize,
    signal_requested: AtomicUsize,
    signal_incomplete: AtomicUsize,
    signal_with_header: AtomicUsize,
    signal_without_header: AtomicUsize,
    signal_response_written: AtomicUsize,
}

fn serve(
    mut stream: std::net::TcpStream,
    port: u16,
    loads: &FixtureLoads,
    sidebar: &Sender<()>,
) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut buffer = [0; 4096];
    let mut received: usize = 0;
    let headers_complete = loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() || received == buffer.len() {
            break false;
        }
        stream.set_read_timeout(Some(remaining))?;
        match stream.read(&mut buffer[received..]) {
            Ok(0) => break false,
            Ok(size) => {
                let start = received.saturating_sub(3);
                received += size;
                if buffer[start..received]
                    .windows(4)
                    .any(|part| part == b"\r\n\r\n")
                {
                    break true;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break false,
        }
    };
    let request = String::from_utf8_lossy(&buffer[..received]);
    let path = request
        .split_once("\r\n")
        .and_then(|(line, _)| line.split_ascii_whitespace().nth(1))
        .unwrap_or_default();
    if path == "/site-panel" {
        let _ = sidebar.send(());
    }
    if path == "/signal" {
        loads.signal_requested.fetch_add(1, Ordering::Relaxed);
        if !headers_complete {
            loads.signal_incomplete.fetch_add(1, Ordering::Relaxed);
        }
    }
    if !headers_complete {
        return Ok(());
    }
    if path == "/article" {
        loads.article_requested.fetch_add(1, Ordering::Relaxed);
    } else if path == "/other-study" {
        loads.other_study_requested.fetch_add(1, Ordering::Relaxed);
    }
    if path == "/favicon.ico" {
        return stream.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    }
    let (title, html) = if path == "/signal" {
        let gpc = request
            .split("\r\n")
            .skip(1)
            .take_while(|line| !line.is_empty())
            .filter_map(|line| line.split_once(':'))
            .any(|(name, value)| name.eq_ignore_ascii_case("sec-gpc") && value.trim() == "1");
        if gpc {
            loads.signal_with_header.fetch_add(1, Ordering::Relaxed);
        } else {
            loads.signal_without_header.fetch_add(1, Ordering::Relaxed);
        }
        (
            if gpc {
                "Privacy signal received"
            } else {
                "Privacy signal missing"
            },
            String::new(),
        )
    } else {
        local_page(port, path)
    };
    let page = format!("<!doctype html><meta charset=utf-8><title>{title}</title>{html}");
    let response = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    if response.is_ok() {
        if path == "/article" {
            loads
                .article_response_written
                .fetch_add(1, Ordering::Relaxed);
        } else if path == "/other-study" {
            loads
                .other_study_response_written
                .fetch_add(1, Ordering::Relaxed);
        } else if path == "/signal" {
            loads
                .signal_response_written
                .fetch_add(1, Ordering::Relaxed);
        }
    }
    response
}

#[test]
#[ignore = "requires a Linux display and xdotool"]
fn navigates_tabs_bookmarks_private_windows_and_session_restore() {
    let profile = tempfile::tempdir().expect("test profile");
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("local test HTTP listener");
    let port = listener.local_addr().expect("local address").port();
    let (sidebar_loaded, sidebar_loads) = mpsc::channel();
    let fixture_loads = Arc::new(FixtureLoads::default());
    let server_fixture_loads = Arc::clone(&fixture_loads);
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            // Chromium can issue several requests at once. Do not let a slow
            // connection (for example, a favicon request) block the main page.
            let fixture_loads = Arc::clone(&server_fixture_loads);
            let sidebar_loaded = sidebar_loaded.clone();
            thread::spawn(move || {
                let _ = serve(stream, port, &fixture_loads, &sidebar_loaded);
            });
        }
    });
    let home = format!("http://127.0.0.1:{port}/");
    let second = format!("{home}second");
    let private = format!("{home}private");
    let sidebar_url = format!("{home}site-panel");
    let mut seed = Data::default();
    seed.settings
        .sidebar_sites
        .push(scterra::sidebar_sites::SidebarSite {
            url: sidebar_url.clone(),
            title: "Sidebar site fixture".into(),
        });
    std::fs::write(
        profile.path().join("profile.json"),
        serde_json::to_vec(&seed).unwrap(),
    )
    .expect("seed sidebar site");

    let mut browser = launch(profile.path(), Some(&home));
    let window = wait_for("initial window", || {
        window_with_title("^Rust browser smoke")
    });
    xdotool(&["windowfocus", &window]);
    wait_for("history recorded", || {
        read_profile(profile.path())?
            .history
            .iter()
            .any(|visit| visit.url == home)
            .then_some(())
    });

    let saved = read_profile(profile.path()).unwrap();
    // The 44px rail begins below the toolbar. Its first 32px button starts
    // 8px below the top of the body; the next button is Add.
    let site_button_x = (saved.windows[0].size.unwrap()[0] - 22).to_string();
    let main_tabs = saved.windows[0].tabs.len();
    let press_site_button = || {
        xdotool(&[
            "mousemove",
            "--window",
            &window,
            &site_button_x,
            "66",
            "click",
            "1",
        ]);
    };
    press_site_button();
    sidebar_loads
        .recv_timeout(Duration::from_secs(10))
        .expect("sidebar site requested");
    expect_title(&window, "Rust browser smoke");
    let saved = read_profile(profile.path()).unwrap();
    assert_eq!(saved.windows[0].tabs.len(), main_tabs);
    assert!(
        saved.windows[0]
            .tabs
            .iter()
            .all(|tab| tab.url != sidebar_url)
    );
    press_site_button();

    // Click a web page's attempted link to a privileged page, then a normal link.
    // These clicks also verify that the Chromium view is visible next to the tab sidebar.
    xdotool(&["mousemove", "--window", &window, "305", "132", "click", "1"]);
    thread::sleep(Duration::from_millis(200));
    expect_title(&window, "Rust browser smoke");
    xdotool(&["mousemove", "--window", &window, "287", "150", "click", "1"]);
    expect_title(&window, "Second smoke page");
    xdotool(&["key", "alt+Left"]);
    expect_title(&window, "Rust browser smoke");

    enter("@history Second");
    expect_title(&window, "Second smoke page");
    xdotool(&["key", "ctrl+d"]);
    wait_for("bookmark saved", || {
        read_profile(profile.path())?
            .bookmarks
            .iter()
            .any(|entry| entry.url == second)
            .then_some(())
    });
    enter("127");
    expect_title(&window, "Rust browser smoke");
    xdotool(&["key", "alt+Left"]);
    expect_title(&window, "Second smoke page");
    xdotool(&["key", "ctrl+t"]);
    expect_title(&window, "New tab");
    let height = read_profile(profile.path()).unwrap().windows[0]
        .size
        .unwrap()[1];
    let footer = (height - 22).to_string();
    xdotool(&[
        "mousemove",
        "--window",
        &window,
        "221",
        &footer,
        "click",
        "1",
    ]);
    wait_for("sidebar collapsed", || {
        read_profile(profile.path())?
            .settings
            .sidebar_collapsed
            .then_some(())
    });
    xdotool(&[
        "mousemove",
        "--window",
        &window,
        "23",
        &footer,
        "click",
        "1",
    ]);
    wait_for("sidebar expanded", || {
        (!read_profile(profile.path())?.settings.sidebar_collapsed).then_some(())
    });
    enter("sc://settings/");
    expect_title(&window, "Settings");
    xdotool(&["key", "ctrl+w"]);
    expect_title(&window, "Second smoke page");

    xdotool(&[
        "mousemove",
        "--window",
        &window,
        "85",
        &footer,
        "click",
        "1",
    ]);
    xdotool(&[
        "mousemove",
        "--window",
        &window,
        "65",
        &(height - 115).to_string(),
        "click",
        "1",
    ]);
    xdotool(&["type", "--delay", "20", "Study"]);
    xdotool(&["key", "Return"]);
    let study = wait_for("named workspace saved", || {
        read_profile(profile.path())?
            .workspaces
            .iter()
            .find(|workspace| workspace.name == "Study")
            .map(|workspace| workspace.id)
    });
    expect_title(&window, "New tab");
    let study_address = format!("{home}study");
    enter(&study_address);
    expect_title(&window, "Study smoke page");
    let saved = read_profile(profile.path()).unwrap();
    assert!(
        saved.windows[0]
            .tabs
            .iter()
            .any(|tab| tab.workspace == study && tab.url == study_address)
    );
    xdotool(&["key", "ctrl+alt+1"]);
    expect_title(&window, "Second smoke page");
    xdotool(&["key", "ctrl+alt+2"]);
    expect_title(&window, "Study smoke page");

    xdotool(&[
        "mousemove",
        "--window",
        &window,
        "44",
        &footer,
        "click",
        "3",
    ]);
    xdotool(&["key", "--delay", "160", "ctrl+a"]);
    xdotool(&["type", "--delay", "20", "Learning"]);
    xdotool(&["key", "Return"]);
    wait_for("workspace renamed with its original ID", || {
        read_profile(profile.path())?
            .workspaces
            .iter()
            .any(|workspace| workspace.id == study && workspace.name == "Learning")
            .then_some(())
    });

    xdotool(&["key", "ctrl+n"]);
    let other_window = wait_for("second regular window", || window_with_title("^New tab"));
    xdotool(&["windowfocus", &other_window, "key", "ctrl+alt+2"]);
    // Both workspaces can show "New tab". Wait for the shortcut to activate
    // the right workspace in the second session before using its address bar.
    wait_for("second window activated the study workspace", || {
        let saved = read_profile(profile.path())?;
        let [first, second] = saved.windows.as_slice() else {
            return None;
        };
        let second_window = match (
            first.tabs.iter().any(|tab| tab.url == study_address),
            second.tabs.iter().any(|tab| tab.url == study_address),
        ) {
            (true, false) => second,
            (false, true) => first,
            _ => return None,
        };
        second_window
            .tabs
            .get(second_window.active)
            .is_some_and(|tab| tab.workspace == study && scterra::navigation::is_new_tab(&tab.url))
            .then_some(())
    });
    let other_study = format!("{home}other-study");
    enter(&other_study);
    expect_title_with_diagnostics(&other_window, "Other study smoke page", |actual_title| {
        let title_kind = if actual_title.starts_with("New tab — scTerra") {
            "new_tab"
        } else if actual_title.starts_with("Study smoke page — scTerra") {
            "first_study_fixture"
        } else {
            "other_redacted"
        };
        let focus_matches = Command::new("xdotool")
            .arg("getwindowfocus")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim() == other_window);
        eprintln!(
            "second workspace fixture timeout: requests={} responses_written={} title_kind={title_kind} focus_matches={focus_matches:?}",
            fixture_loads.other_study_requested.load(Ordering::Relaxed),
            fixture_loads
                .other_study_response_written
                .load(Ordering::Relaxed),
        );
    });

    xdotool(&[
        "windowfocus",
        &window,
        "mousemove",
        "--window",
        &window,
        "44",
        &footer,
        "click",
        "3",
    ]);
    xdotool(&["key", "--delay", "160", "Tab", "Return"]);
    wait_for("workspace removed and tabs migrated across windows", || {
        let saved = read_profile(profile.path())?;
        let moved = |url: &str| {
            saved.windows.iter().any(|window| {
                window
                    .tabs
                    .iter()
                    .any(|tab| tab.url == url && tab.workspace == 0)
            })
        };
        (saved
            .workspaces
            .iter()
            .all(|workspace| workspace.id != study)
            && moved(&study_address)
            && moved(&other_study))
        .then_some(())
    });
    expect_title(&window, "Second smoke page");
    expect_title(&other_window, "New tab");
    xdotool(&["windowfocus", &other_window, "key", "ctrl+shift+w"]);
    wait_for("second regular window closed", || {
        (read_profile(profile.path())?.windows.len() == 1).then_some(())
    });
    xdotool(&["windowfocus", &window]);
    xdotool(&["key", "ctrl+alt+1"]);
    expect_title(&window, "Second smoke page");

    xdotool(&["key", "ctrl+shift+n"]);
    let private_window = wait_for("private window", || window_with_title("scTerra · Private$"));
    xdotool(&["windowfocus", &private_window]);
    enter(&private);
    expect_title(&private_window, "Private smoke page");
    xdotool(&["key", "ctrl+shift+w"]);
    wait_for("private window closed", || {
        window_with_title("scTerra · Private$")
            .is_none()
            .then_some(())
    });
    let saved = read_profile(profile.path()).expect("regular profile");
    assert!(saved.history.iter().all(|visit| visit.url != private));
    assert!(
        saved
            .windows
            .iter()
            .flat_map(|window| &window.tabs)
            .all(|tab| tab.url != private)
    );

    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    let exit = wait_for("browser shutdown", || {
        browser.0.try_wait().expect("wait for browser")
    });
    assert!(exit.success());

    let second_visits = || {
        read_profile(profile.path())?
            .history
            .iter()
            .find(|visit| visit.url == second)
            .map(|visit| visit.count)
    };
    let visits_before_restore = second_visits().expect("fixture visit before restore");
    let mut restored = launch(profile.path(), None);
    let window = wait_for("restored page", || window_with_title("^Second smoke page"));
    // The saved title can appear before the new CEF view has finished loading.
    wait_for("restored fixture page loaded again", || {
        (second_visits()? > visits_before_restore).then_some(())
    });
    expect_title(&window, "Second smoke page");
    xdotool(&["windowfocus", &window]);
    let article = format!("{home}article");
    enter(&article);
    expect_title_with_diagnostics(&window, "Reader smoke article", |actual_title| {
        let title_kind = if actual_title.starts_with("Second smoke page — scTerra") {
            "restored_fixture"
        } else {
            "other_redacted"
        };
        let active_kind = read_profile(profile.path())
            .and_then(|data| {
                let session = data.windows.first()?;
                let tab = session.tabs.get(session.active)?;
                Some(if tab.url == article {
                    "article_fixture"
                } else if tab.url == second {
                    "restored_fixture"
                } else {
                    "other_redacted"
                })
            })
            .unwrap_or("unavailable");
        let focus_matches = Command::new("xdotool")
            .arg("getwindowfocus")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim() == window);
        eprintln!(
            "reader fixture timeout: article_requests={} article_responses_written={} title_kind={title_kind} active_kind={active_kind} focus_matches={focus_matches:?}",
            fixture_loads.article_requested.load(Ordering::Relaxed),
            fixture_loads
                .article_response_written
                .load(Ordering::Relaxed),
        );
    });
    let article_visits = || {
        read_profile(profile.path())?
            .history
            .iter()
            .find(|visit| visit.url == article)
            .map(|visit| visit.count)
    };
    // Title can arrive before load completion. Take the baseline only after
    // the first article's main-frame load has been recorded.
    let visits_before_reader = wait_for("initial article page loaded", &article_visits);
    xdotool(&["key", "F9"]);
    wait_for("reader view opened", || {
        read_profile(profile.path())?
            .windows
            .iter()
            .flat_map(|window| &window.tabs)
            .any(|tab| tab.url.starts_with("sc://reader/"))
            .then_some(())
    });
    xdotool(&["key", "F9"]);
    wait_for("reader view returned to the site", || {
        read_profile(profile.path())?
            .windows
            .iter()
            .any(|window| {
                window
                    .tabs
                    .get(window.active)
                    .is_some_and(|tab| tab.url == article)
            })
            .then_some(())
    });
    // The persisted address alone only proves the navigation committed.
    wait_for("article page loaded after leaving Reader", || {
        (article_visits()? > visits_before_reader).then_some(())
    });
    expect_title(&window, "Reader smoke article");
    enter(&format!("{home}signal"));
    expect_title_with_diagnostics(&window, "Privacy signal received", |actual_title| {
        let title_kind = if actual_title.starts_with("Privacy signal missing — scTerra") {
            "signal_missing"
        } else if actual_title.starts_with("Reader smoke article — scTerra") {
            "article_fixture"
        } else {
            "other_redacted"
        };
        let focus_matches = Command::new("xdotool")
            .arg("getwindowfocus")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim() == window);
        eprintln!(
            "privacy fixture timeout: signal_requests={} incomplete_headers={} with_gpc={} without_gpc={} responses_written={} title_kind={title_kind} focus_matches={focus_matches:?}",
            fixture_loads.signal_requested.load(Ordering::Relaxed),
            fixture_loads.signal_incomplete.load(Ordering::Relaxed),
            fixture_loads.signal_with_header.load(Ordering::Relaxed),
            fixture_loads.signal_without_header.load(Ordering::Relaxed),
            fixture_loads
                .signal_response_written
                .load(Ordering::Relaxed),
        );
    });
    let mut qr = url::Url::parse("sc://qr/").unwrap();
    qr.query_pairs_mut().append_pair("url", &home);
    enter(qr.as_str());
    expect_title(&window, "QR code for this page");
    enter("sc://archive/");
    expect_title(&window, "Archived tabs");
    enter("sc://reading/");
    expect_title(&window, "Reading list");

    let appearance_fixture = format!("{home}appearance");
    let appearance_editor = "sc://site-appearance/?edit=127.0.0.1";
    let appearance_settings = "sc://site-appearance/";
    let active_appearance_tab = || {
        let data = read_profile(profile.path())?;
        let [session] = data.windows.as_slice() else {
            return None;
        };
        session.tabs.get(session.active).cloned()
    };

    enter(&appearance_fixture);
    expect_title(&window, "Site appearance fixture");
    let fixture_visit_count = wait_for("site appearance fixture navigation loaded", || {
        let data = read_profile(profile.path())?;
        let [session] = data.windows.as_slice() else {
            return None;
        };
        if session.tabs.get(session.active)?.url != appearance_fixture {
            return None;
        }
        data.history
            .iter()
            .find(|visit| visit.url == appearance_fixture)
            .map(|visit| visit.count)
    });
    xdotool(&["key", "ctrl+t"]);
    enter(appearance_editor);
    expect_title(&window, "Site appearance");
    wait_for("site appearance editor active", || {
        (active_appearance_tab()?.url == appearance_editor).then_some(())
    });
    let css = "#appearance-target { display: none !important; }";
    xdotool(&["mousemove", "--window", &window, "620", "250", "click", "1"]);
    xdotool(&["type", "--clearmodifiers", css]);
    xdotool(&["key", "--delay", "100", "Tab", "Tab", "Return"]);
    wait_for("site appearance CSS saved", || {
        let settings = read_profile(profile.path())?.settings;
        (settings.site_appearance.css("127.0.0.1") == css).then_some(())
    });
    // The save handler persists CSS before updating existing tabs and
    // navigating the editor back to the settings index.
    wait_for("site appearance editor returned to settings", || {
        (active_appearance_tab()?.url == appearance_settings).then_some(())
    });
    let assert_open_appearance_tabs = || {
        let data = read_profile(profile.path()).expect("site appearance profile");
        let [session] = data.windows.as_slice() else {
            panic!("expected one regular window for Site appearance");
        };
        assert_eq!(
            session
                .tabs
                .iter()
                .filter(|tab| tab.url == appearance_fixture)
                .count(),
            1,
            "expected one already-open site appearance fixture"
        );
        assert_eq!(
            session
                .tabs
                .iter()
                .filter(|tab| tab.url == appearance_settings)
                .count(),
            1,
            "expected the site appearance settings tab to remain open"
        );
        assert_eq!(
            data.history
                .iter()
                .find(|visit| visit.url == appearance_fixture)
                .map(|visit| visit.count),
            Some(fixture_visit_count),
            "site appearance fixture reloaded rather than staying open"
        );
    };
    // Select the existing fixture rather than relying on tab-close order.
    assert_open_appearance_tabs();
    enter(&format!("@tabs {appearance_fixture}"));
    wait_for("existing site appearance fixture made active", || {
        (active_appearance_tab()?.url == appearance_fixture).then_some(())
    });
    expect_title_with_diagnostics(&window, "Site appearance applied", |actual_title| {
        let title_kind = if actual_title.starts_with("Site appearance fixture — scTerra") {
            "fixture_original"
        } else if actual_title.starts_with("Site appearance — scTerra") {
            "settings"
        } else {
            "other_redacted"
        };
        let active_kind = match active_appearance_tab() {
            Some(tab) if tab.url == appearance_fixture => {
                if tab.title == "Site appearance applied" {
                    "fixture_applied"
                } else {
                    "fixture_without_applied_title"
                }
            }
            Some(tab) if tab.url == appearance_editor || tab.url == appearance_settings => {
                "settings"
            }
            Some(_) => "other_redacted",
            None => "unavailable",
        };
        eprintln!(
            "site appearance fixture timeout: title_kind={title_kind} active_kind={active_kind}"
        );
    });
    assert_open_appearance_tabs();

    // Ctrl Shift Delete opens Clear browsing data in Settings, as the original.
    xdotool(&["key", "ctrl+shift+Delete"]);
    expect_title(&window, "Settings");
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    let exit = wait_for("restored browser shutdown", || {
        restored.0.try_wait().expect("wait for browser")
    });
    assert!(exit.success());
}

fn active_tab_url(directory: &Path) -> Option<String> {
    let data = read_profile(directory)?;
    let session = data.windows.first()?;
    session.tabs.get(session.active).map(|tab| tab.url.clone())
}

fn visit_count(directory: &Path, url: &str) -> Option<u32> {
    read_profile(directory)?
        .history
        .iter()
        .find(|visit| visit.url == url)
        .map(|visit| visit.count)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct RenderedReaderControls {
    palette: String,
    font: String,
    size: String,
    width: String,
    theme: String,
}

impl RenderedReaderControls {
    fn expected(palette: &str, font: &str, size: &str, width: &str, theme: &str) -> Self {
        Self {
            palette: palette.into(),
            font: font.into(),
            size: size.into(),
            width: width.into(),
            theme: theme.into(),
        }
    }
}

fn activate_reader_choice(tabs: usize) {
    for _ in 0..tabs {
        xdotool(&["key", "--delay", "30", "Tab"]);
    }
    xdotool(&["key", "Return"]);
}

/// Reads the live X11 window pixels via `libX11.so.6` to identify the rendered Reader paper
/// palette and which option pill (`aria-current="true"`) is painted active in each of the four
/// appearance groups (`Font`, `Size`, `Width`, `Theme`).
fn inspect_reader_window(window: &str) -> Option<RenderedReaderControls> {
    inspect_reader_window_with_diagnostics(window, false)
}

fn inspect_reader_window_with_diagnostics(
    window: &str,
    diagnostics: bool,
) -> Option<RenderedReaderControls> {
    const SCRIPT: &str = r#"
import ctypes, sys
x11 = ctypes.CDLL("libX11.so.6")
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XCloseDisplay.argtypes = [ctypes.c_void_p]
x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XGetGeometry.argtypes = [
    ctypes.c_void_p, ctypes.c_ulong, ctypes.POINTER(ctypes.c_ulong),
    ctypes.POINTER(ctypes.c_int), ctypes.POINTER(ctypes.c_int),
    ctypes.POINTER(ctypes.c_uint), ctypes.POINTER(ctypes.c_uint),
    ctypes.POINTER(ctypes.c_uint), ctypes.POINTER(ctypes.c_uint),
]
x11.XTranslateCoordinates.argtypes = [
    ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_int, ctypes.c_int,
    ctypes.POINTER(ctypes.c_int), ctypes.POINTER(ctypes.c_int), ctypes.POINTER(ctypes.c_ulong),
]
x11.XGetImage.argtypes = [
    ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_int,
    ctypes.c_uint, ctypes.c_uint, ctypes.c_ulong, ctypes.c_int,
]
x11.XGetImage.restype = ctypes.c_void_p
x11.XGetPixel.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
x11.XGetPixel.restype = ctypes.c_ulong
x11.XDestroyImage.argtypes = [ctypes.c_void_p]

dpy = x11.XOpenDisplay(None)
if not dpy:
    sys.exit(1)
root = x11.XDefaultRootWindow(dpy)
win = int(sys.argv[1])
r_ret = ctypes.c_ulong()
gx, gy = ctypes.c_int(), ctypes.c_int()
gw, gh, gb, gd = ctypes.c_uint(), ctypes.c_uint(), ctypes.c_uint(), ctypes.c_uint()
sw, sh = ctypes.c_uint(), ctypes.c_uint()
if not x11.XGetGeometry(dpy, root, ctypes.byref(r_ret), ctypes.byref(gx), ctypes.byref(gy), ctypes.byref(sw), ctypes.byref(sh), ctypes.byref(gb), ctypes.byref(gd)):
    sys.exit(1)
if not x11.XGetGeometry(dpy, win, ctypes.byref(r_ret), ctypes.byref(gx), ctypes.byref(gy), ctypes.byref(gw), ctypes.byref(gh), ctypes.byref(gb), ctypes.byref(gd)):
    sys.exit(1)
rx, ry, child = ctypes.c_int(), ctypes.c_int(), ctypes.c_ulong()
x11.XTranslateCoordinates(dpy, win, root, 0, 0, ctypes.byref(rx), ctypes.byref(ry), ctypes.byref(child))
x0 = max(0, rx.value)
y0 = max(0, ry.value)
w = min(gw.value, sw.value - x0)
h = min(gh.value, sh.value - y0, 300)
print(f"geometry={w}x{h} at {x0},{y0}", file=sys.stderr)
if w < 600 or h < 220:
    sys.exit(1)
img = x11.XGetImage(dpy, root, x0, y0, w, h, ctypes.c_ulong(-1).value, 2)
if not img:
    sys.exit(1)

def rgb(x, y):
    px = x11.XGetPixel(img, x, y)
    return ((px >> 16) & 0xFF, (px >> 8) & 0xFF, px & 0xFF)

def near(a, b, tol=2):
    return abs(a[0] - b[0]) <= tol and abs(a[1] - b[1]) <= tol and abs(a[2] - b[2]) <= tol

PALETTES = {
    "light": ((252, 252, 250), (242, 239, 232), (223, 220, 212), (26, 25, 23)),
    "sepia": ((244, 235, 217), (234, 222, 197), (212, 195, 163), (51, 39, 27)),
    "dark":  ((23, 24, 27),    (34, 36, 42),    (50, 53, 60),    (233, 232, 228)),
}
GROUPS = [
    ["sans", "serif"],
    ["small", "medium", "large", "larger"],
    ["narrow", "medium", "wide"],
    ["auto", "light", "sepia", "dark"],
]

counts = {k: 0 for k in PALETTES}
total = 0
for y in range(150, min(260, h), 6):
    for x in range(260, min(w - 60, 1100), 12):
        c = rgb(x, y)
        total += 1
        for k, (paper, _, _, _) in PALETTES.items():
            if near(c, paper, 2):
                counts[k] += 1
print(f"palette counts={counts}, total={total}", file=sys.stderr)
pal = max(counts, key=counts.get)
if total == 0 or counts[pal] * 5 < total * 2:
    x11.XDestroyImage(img)
    x11.XCloseDisplay(dpy)
    sys.exit(1)

_, box, line, pill = PALETTES[pal]
x_end = w - 4
pill_ys = [
    y for y in range(44, min(140, h), 2)
    if sum(1 for x in range(242, x_end, 2) if near(rgb(x, y), pill, 2)) >= 18
]
print(f"pill rows={pill_ys}", file=sys.stderr)
if not pill_ys:
    x11.XDestroyImage(img)
    x11.XCloseDisplay(dpy)
    sys.exit(1)

by0 = max(44, pill_ys[0] - 4)
by1 = min(h - 1, pill_ys[0] + 24)
ys = range(by0, by1 + 1, 2)
in_group = [False] * w
in_pill = [False] * w
for x in range(242, x_end):
    samples = [rgb(x, y) for y in ys]
    # A filled active pill spans most of these rows. Inactive label glyphs share
    # its ink colour but occupy too few rows to count as an active background.
    in_pill[x] = sum(near(c, pill, 2) for c in samples) >= 9
    in_group[x] = any(
        near(c, pill, 2) or near(c, box, 3) or near(c, line, 3)
        for c in samples
    )

spans = []
x = 242
while x < x_end:
    if in_group[x]:
        s = x
        while x < x_end and in_group[x]:
            x += 1
        if x - s >= 100:
            spans.append((s, x))
    else:
        x += 1

x11.XDestroyImage(img)
x11.XCloseDisplay(dpy)
print(f"group spans={spans}", file=sys.stderr)
if len(spans) != 4:
    sys.exit(1)

out = [pal]
for (gx0, gx1), choices in zip(spans, GROUPS):
    pxs = [px for px in range(gx0, gx1) if in_pill[px]]
    if not pxs or (pxs[-1] - pxs[0]) < 24:
        sys.exit(1)
    mid = (pxs[0] + pxs[-1]) / 2.0
    slot_w = (gx1 - gx0 - 46.0) / len(choices)
    idx = max(0, min(len(choices) - 1, int((mid - (gx0 + 43.0)) / slot_w)))
    out.append(choices[idx])
print(",".join(out))
"#;
    let output = Command::new("python3")
        .args(["-c", SCRIPT, window])
        .output()
        .ok()?;
    if diagnostics {
        println!(
            "::error::Reader pixels: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .replace('\n', " | "),
            String::from_utf8_lossy(&output.stderr)
                .trim()
                .replace('\n', " | ")
        );
    }
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let mut parts = text.trim().split(',');
    let controls = RenderedReaderControls {
        palette: parts.next()?.into(),
        font: parts.next()?.into(),
        size: parts.next()?.into(),
        width: parts.next()?.into(),
        theme: parts.next()?.into(),
    };
    parts.next().is_none().then_some(controls)
}

#[test]
#[ignore = "launches real X11 CEF windows with disposable Reader Mode and file preview fixtures"]
fn reader_mode_and_file_preview_disposable_fixtures() {
    // Keep failures visible even when the CI log archive cannot be downloaded.
    fn wait_for<T>(message: &str, check: impl FnMut() -> Option<T>) -> T {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::wait_for(message, check)
        })) {
            Ok(result) => result,
            Err(panic) => {
                println!("::error::Reader smoke timed out: {message}");
                if let Some(window) = window_with_title("^Disposable reader source") {
                    inspect_reader_window_with_diagnostics(&window, true);
                }
                std::panic::resume_unwind(panic)
            }
        }
    }

    fn expect_title(window: &str, title: &str) {
        if let Err(panic) = std::panic::catch_unwind(|| crate::expect_title(window, title)) {
            println!(
                "::error::Reader smoke expected title {title}; actual: {}",
                xdotool(&["getwindowname", window])
            );
            std::panic::resume_unwind(panic);
        }
    }

    let fixture_dir = tempfile::tempdir().expect("disposable fixture directory");
    let local_doc = fixture_dir.path().join("disposable-note.html");
    std::fs::write(
        &local_doc,
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Disposable local file</title></head><body><p>Local HTML fixture</p></body></html>",
    )
    .expect("write disposable local HTML file");

    let local_profile = tempfile::tempdir().expect("local HTML profile");
    let mut local_browser = launch(local_profile.path(), local_doc.to_str());
    let local_window = wait_for("local HTML startup window", || {
        window_with_title("^Disposable local file")
    });
    wait_for("local file:// startup tab persisted", || {
        active_tab_url(local_profile.path())
            .filter(|url| url.starts_with("file://") && url.ends_with("/disposable-note.html"))
    });
    xdotool(&["windowfocus", &local_window, "key", "ctrl+q"]);
    let exit = wait_for("local HTML browser shutdown", || {
        local_browser.0.try_wait().expect("wait for browser")
    });
    assert!(exit.success());

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind disposable fixture server");
    let port = listener.local_addr().expect("fixture server port").port();
    let reader_loads = Arc::new(AtomicUsize::new(0));
    let reader_http_img_hits = Arc::new(AtomicUsize::new(0));
    let reader_script_leaks = Arc::new(AtomicUsize::new(0));
    let preview_script_runs = Arc::new(AtomicUsize::new(0));

    let mut previews = scterra::page_tools::file_preview::FilePreviews::default();
    let preview_url = previews
        .store(
            "../widget.html",
            &format!(
                "<!doctype html><title>Stored preview</title><script>fetch('http://127.0.0.1:{port}/preview-script-ran');</script><h1 id=out>Preview</h1>"
            ),
        )
        .expect("store disposable preview");
    assert_eq!(preview_url.scheme(), "sc-preview");
    assert!(preview_url.path().ends_with("/widget.html"));

    let server_reader_loads = Arc::clone(&reader_loads);
    let server_img_hits = Arc::clone(&reader_http_img_hits);
    let server_script_leaks = Arc::clone(&reader_script_leaks);
    let server_preview_runs = Arc::clone(&preview_script_runs);
    let embedded_preview = preview_url.to_string();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let reader_loads = Arc::clone(&server_reader_loads);
            let img_hits = Arc::clone(&server_img_hits);
            let script_leaks = Arc::clone(&server_script_leaks);
            let preview_runs = Arc::clone(&server_preview_runs);
            let embedded_preview = embedded_preview.clone();
            thread::spawn(move || {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buffer = [0_u8; 4096];
                let Ok(read) = stream.read(&mut buffer) else {
                    return;
                };
                let request = String::from_utf8_lossy(&buffer[..read]);
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (status, content_type, body) = match path {
                    "/reader-fixture" => {
                        let load_number = reader_loads.fetch_add(1, Ordering::Relaxed) + 1;
                        (
                            "200 OK",
                            "text/html; charset=utf-8",
                            format!(
                                "<!doctype html><html><head><meta charset=\"utf-8\"><title>Disposable reader source {load_number}</title></head><body>\
                                 <article><h1>Disposable reader source {load_number}</h1>\
                                 <p>First disposable article paragraph containing enough natural prose for Chromium and readability to treat this loopback document as a genuine long-form article during desktop testing.</p>\
                                 <p>Second disposable article paragraph verifying that untrusted scripts and plain-HTTP subresources inside extracted markup stay inert under the sc://reader Content Security Policy.</p>\
                                 <img src=\"http://127.0.0.1:{port}/reader-http-img\" alt=\"probe\">\
                                 <script>if (location.protocol === 'sc:') {{ document.title = 'Reader script executed'; fetch('http://127.0.0.1:{port}/reader-script-leak'); }}</script>\
                                 </article></body></html>"
                            ),
                        )
                    }
                    "/reader-http-img" => {
                        img_hits.fetch_add(1, Ordering::Relaxed);
                        ("204 No Content", "image/gif", String::new())
                    }
                    "/reader-script-leak" => {
                        script_leaks.fetch_add(1, Ordering::Relaxed);
                        ("204 No Content", "text/plain; charset=utf-8", String::new())
                    }
                    "/preview-script-ran" => {
                        preview_runs.fetch_add(1, Ordering::Relaxed);
                        ("204 No Content", "text/plain; charset=utf-8", String::new())
                    }
                    "/js-article" => (
                        "200 OK",
                        "text/html; charset=utf-8",
                        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Client shell</title></head><body>\
                         <article id=\"mount\"></article>\
                         <script>\
                         document.getElementById('mount').innerHTML = '<h1>Client rendered article</h1>' +\
                           '<p>First client-rendered paragraph populated dynamically in the live DOM with enough words for article mode when Readability inspects the rendered document.</p>' +\
                           '<p>Second client-rendered paragraph confirming the article exists in the live DOM even though initial network HTML was an empty mount container.</p>';\
                         document.title = 'Client article ready';\
                         </script></body></html>"
                            .into(),
                    ),
                    "/preview-probe" => (
                        "200 OK",
                        "text/html; charset=utf-8",
                        format!(
                            "<!doctype html><html><head><meta charset=\"utf-8\"><title>Preview probe loading</title></head><body>\
                             <iframe id=\"preview\" src=\"{embedded_preview}\"></iframe>\
                             <script>\
                             const frame = document.getElementById('preview');\
                             const finish = () => {{ document.title = 'Preview probe settled'; }};\
                             frame.addEventListener('load', finish);\
                             frame.addEventListener('error', finish);\
                             setTimeout(finish, 250);\
                             </script></body></html>"
                        ),
                    ),
                    _ => (
                        "404 Not Found",
                        "text/plain; charset=utf-8",
                        "not found".into(),
                    ),
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            });
        }
    });

    let profile = tempfile::tempdir().expect("disposable reader/preview profile");
    let mut browser = launch(profile.path(), Some(preview_url.as_str()));
    let window = wait_for("browser window after sc-preview CLI arg", || {
        window_with_title("^New tab")
    });
    xdotool(&["windowfocus", &window]);
    wait_for("sc-preview CLI arg falls back to sc://newtab/", || {
        active_tab_url(profile.path()).filter(|url| url == "sc://newtab/")
    });

    let preview_probe_url = format!("http://127.0.0.1:{port}/preview-probe");
    enter(&preview_probe_url);
    expect_title(&window, "Preview probe settled");
    wait_for("preview probe tab loaded", || {
        visit_count(profile.path(), &preview_probe_url)
    });
    enter(preview_url.as_str());
    thread::sleep(Duration::from_millis(350));
    expect_title(&window, "Preview probe settled");
    assert_eq!(
        active_tab_url(profile.path()).as_deref(),
        Some(preview_probe_url.as_str())
    );
    assert_eq!(
        preview_script_runs.load(Ordering::Relaxed),
        0,
        "sc-preview scheme is not yet wired to a CEF handler on desktop"
    );

    let js_article_url = format!("http://127.0.0.1:{port}/js-article");
    enter(&js_article_url);
    expect_title(&window, "Client article ready");
    let js_visits_before = wait_for("client-rendered article main-frame load recorded", || {
        visit_count(profile.path(), &js_article_url)
    });
    xdotool(&["key", "F9"]);
    wait_for(
        "sc://reader/ opened for client-rendered DOM article",
        || active_tab_url(profile.path()).filter(|url| url.starts_with("sc://reader/?id=")),
    );
    expect_title(&window, "Client article ready");
    xdotool(&["key", "F9"]);
    wait_for(
        "F9 returns from client-rendered sc://reader/ article",
        || visit_count(profile.path(), &js_article_url).filter(|&count| count > js_visits_before),
    );

    let reader_url = format!("http://127.0.0.1:{port}/reader-fixture");
    enter(&reader_url);
    expect_title(&window, "Disposable reader source 1");
    let visits_before_reader = wait_for("reader fixture and http img loaded", || {
        let visits = visit_count(profile.path(), &reader_url)?;
        (reader_loads.load(Ordering::Relaxed) >= 1
            && reader_http_img_hits.load(Ordering::Relaxed) >= 1)
            .then_some(visits)
    });
    let img_hits_before_reader = reader_http_img_hits.load(Ordering::Relaxed);

    xdotool(&["key", "F9"]);
    wait_for("sc://reader/ opened for disposable fixture", || {
        active_tab_url(profile.path()).filter(|url| url.starts_with("sc://reader/?id="))
    });
    expect_title(&window, "Disposable reader source 1");
    let default_rendered =
        RenderedReaderControls::expected("light", "sans", "medium", "medium", "auto");
    wait_for("initial Reader appearance controls painted", || {
        inspect_reader_window(&window).filter(|state| state == &default_rendered)
    });
    assert_eq!(reader_script_leaks.load(Ordering::Relaxed), 0);
    assert_eq!(
        reader_http_img_hits.load(Ordering::Relaxed),
        img_hits_before_reader
    );

    use scterra::page_tools::reader::{Font, ReaderStyle, Size, Theme, Width};
    let saved_style = ReaderStyle {
        font: Font::Serif,
        size: Size::Large,
        width: Width::Wide,
        theme: Theme::Sepia,
    };
    let saved_rendered =
        RenderedReaderControls::expected("sepia", "serif", "large", "wide", "sepia");

    activate_reader_choice(1);
    wait_for("Reader font saved and painted as Serif", || {
        (read_profile(profile.path())?.settings.reader_style.font == Font::Serif
            && inspect_reader_window(&window)?.font == "serif")
            .then_some(())
    });
    activate_reader_choice(3);
    wait_for("Reader size saved and painted as Large", || {
        (read_profile(profile.path())?.settings.reader_style.size == Size::Large
            && inspect_reader_window(&window)?.size == "large")
            .then_some(())
    });
    activate_reader_choice(6);
    wait_for("Reader width saved and painted as Wide", || {
        (read_profile(profile.path())?.settings.reader_style.width == Width::Wide
            && inspect_reader_window(&window)?.width == "wide")
            .then_some(())
    });
    activate_reader_choice(8);
    wait_for("Reader theme saved and painted as Sepia", || {
        (read_profile(profile.path())?.settings.reader_style == saved_style
            && inspect_reader_window(&window).as_ref() == Some(&saved_rendered))
        .then_some(())
    });

    // Private window Reader changes stay isolated in memory and do not alter the normal profile.
    xdotool(&["key", "ctrl+shift+n"]);
    let private_window = wait_for("private window for Reader isolation", || {
        window_with_title("scTerra · Private$")
    });
    xdotool(&["windowfocus", &private_window]);
    enter(&reader_url);
    expect_title(&private_window, "Disposable reader source 2");
    wait_for("private window loaded disposable reader fixture", || {
        (reader_loads.load(Ordering::Relaxed) >= 2).then_some(())
    });
    xdotool(&["key", "F9"]);
    wait_for("private Reader inherited profile controls", || {
        inspect_reader_window(&private_window).filter(|state| state == &saved_rendered)
    });
    activate_reader_choice(1);
    wait_for("private Reader switched font to Sans", || {
        (inspect_reader_window(&private_window)?.font == "sans").then_some(())
    });
    activate_reader_choice(9);
    let private_rendered =
        RenderedReaderControls::expected("dark", "sans", "large", "wide", "dark");
    let observed_private = wait_for("private Reader switched theme to Dark", || {
        inspect_reader_window(&private_window).filter(|state| state == &private_rendered)
    });
    println!("::notice::Reader active controls in private window: {observed_private:?}");
    assert_eq!(
        read_profile(profile.path())
            .expect("normal profile while private window is open")
            .settings
            .reader_style,
        saved_style
    );
    xdotool(&["key", "ctrl+shift+w"]);
    wait_for("private window closed", || {
        window_with_title("scTerra · Private$")
            .is_none()
            .then_some(())
    });
    assert_eq!(
        read_profile(profile.path())
            .expect("normal profile after closing private window")
            .settings
            .reader_style,
        saved_style
    );
    assert_eq!(
        visit_count(profile.path(), &reader_url),
        Some(visits_before_reader)
    );

    // A separate normal profile keeps its own default Reader appearance.
    let other_profile = tempfile::tempdir().expect("second normal profile");
    let mut other_browser = launch(other_profile.path(), Some(&reader_url));
    let other_window = wait_for("second profile window", || {
        window_with_title("^Disposable reader source 3")
    });
    xdotool(&["windowfocus", &other_window]);
    wait_for("second profile recorded reader fixture visit", || {
        visit_count(other_profile.path(), &reader_url)
    });
    xdotool(&["key", "F9"]);
    let observed_other = wait_for("second profile Reader painted default controls", || {
        inspect_reader_window(&other_window).filter(|state| state == &default_rendered)
    });
    assert_eq!(
        read_profile(other_profile.path())
            .expect("second profile data")
            .settings
            .reader_style,
        ReaderStyle::default()
    );
    println!("::notice::Reader active controls in second normal profile: {observed_other:?}");
    xdotool(&["windowfocus", &other_window, "key", "ctrl+q"]);
    let other_exit = wait_for("second profile shutdown", || {
        other_browser.0.try_wait().expect("wait for second browser")
    });
    assert!(other_exit.success());

    xdotool(&["windowfocus", &window]);
    wait_for("normal window Reader still shows saved controls", || {
        inspect_reader_window(&window).filter(|state| state == &saved_rendered)
    });
    xdotool(&["key", "F9"]);
    expect_title(&window, "Disposable reader source 4");
    let visits_after_return =
        wait_for("F9 returns from sc://reader/ to disposable fixture", || {
            visit_count(profile.path(), &reader_url).filter(|&count| count > visits_before_reader)
        });

    xdotool(&["key", "F9"]);
    wait_for("re-entered sc://reader/ before shutdown", || {
        active_tab_url(profile.path()).filter(|url| url.starts_with("sc://reader/?id="))
    });
    expect_title(&window, "Disposable reader source 4");
    let reopened_controls = wait_for("reopened Reader painted saved active controls", || {
        inspect_reader_window(&window).filter(|state| state == &saved_rendered)
    });
    println!("::notice::Reader active controls after reopen: {reopened_controls:?}");
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    let exit = wait_for("reader browser shutdown", || {
        browser.0.try_wait().expect("wait for browser")
    });
    assert!(exit.success());

    let mut restored = launch(profile.path(), None);
    let restored_window = wait_for("expired reader window after restart", || {
        window_with_title("^This article has gone")
    });
    xdotool(&["windowfocus", &restored_window]);
    xdotool(&["key", "F9"]);
    expect_title(&restored_window, "Disposable reader source 5");
    wait_for("F9 on expired sc://reader/ restores original URL", || {
        visit_count(profile.path(), &reader_url).filter(|&count| count > visits_after_return)
    });
    xdotool(&["key", "F9"]);
    wait_for("sc://reader/ reopened after browser restart", || {
        active_tab_url(profile.path()).filter(|url| url.starts_with("sc://reader/?id="))
    });
    expect_title(&restored_window, "Disposable reader source 5");
    let restarted_controls = wait_for("restarted Reader painted saved active controls", || {
        inspect_reader_window(&restored_window).filter(|state| state == &saved_rendered)
    });
    assert_eq!(
        read_profile(profile.path())
            .expect("profile after restart")
            .settings
            .reader_style,
        saved_style
    );
    println!("::notice::Reader active controls after restart: {restarted_controls:?}");

    // Tab #10 is the Reset link, which only exists when saved appearance differs from default.
    activate_reader_choice(10);
    let reset_controls = wait_for("Reset restored default Reader controls", || {
        (read_profile(profile.path())?.settings.reader_style == ReaderStyle::default())
            .then(|| inspect_reader_window(&restored_window))
            .flatten()
            .filter(|state| state == &default_rendered)
    });
    println!("::notice::Reader active controls after reset: {reset_controls:?}");
    xdotool(&["windowfocus", &restored_window, "key", "ctrl+q"]);
    let exit = wait_for("restored reader browser shutdown", || {
        restored.0.try_wait().expect("wait for browser")
    });
    assert!(exit.success());
}
