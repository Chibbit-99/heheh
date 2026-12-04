#![cfg(all(target_os = "linux", feature = "desktop"))]

use std::{
    io::{self, BufRead, Read, Write},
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
            panic!("browser window did not show {title}; actual title: {actual}");
        }
        thread::sleep(Duration::from_millis(40));
    }
}

fn read_profile(directory: &Path) -> Option<Data> {
    serde_json::from_reader(std::fs::File::open(directory.join("profile.json")).ok()?).ok()
}

fn browser_command(directory: &Path, address: Option<&str>) -> Command {
    // The public command-line parser intentionally accepts only web/file URLs.
    // Browser-owned page fixtures enter through a saved, explicit tab instead
    // of weakening that production boundary to accommodate these tests.
    let address = if let Some(address) =
        address.filter(|address| scterra::navigation::is_internal(address))
    {
        let mut data = read_profile(directory).unwrap_or_default();
        let mut session = data
            .windows
            .first()
            .map(scterra::profile::Session::window_only)
            .unwrap_or_default();
        session.tabs.push(scterra::profile::SavedTab {
            url: address.into(),
            ..Default::default()
        });
        data.windows = vec![session];
        data.settings.restore_session = true;
        std::fs::write(
            directory.join("profile.json"),
            serde_json::to_vec(&data).unwrap(),
        )
        .unwrap();
        None
    } else {
        address
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_scterra"));
    command
        .env("SCTERRA_DATA_DIR", directory)
        .env("SCTERRA_AI_URL", "off")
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
    command
}

fn launch(directory: &Path, address: Option<&str>) -> Browser {
    Browser(
        browser_command(directory, address)
            .spawn()
            .expect("launch the Rust browser"),
    )
}

fn launch_find(directory: &Path, address: &str) -> (Browser, mpsc::Receiver<String>) {
    let mut child = browser_command(directory, Some(address))
        .env("SCB_E2E_FIND", "1")
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch find fixture browser");
    let stderr = child.stderr.take().unwrap();
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        for line in io::BufReader::new(stderr).lines().map_while(Result::ok) {
            if line.starts_with("SCB_SAVE ") || line.starts_with("SCB_NOTIFICATION ") {
                eprintln!("{line}");
            }
            if line.starts_with("SCB_FIND ")
                || line.starts_with("SCB_TAB_TEXT ")
                || line.starts_with("SCB_SAVE ")
                || line.starts_with("SCB_PERMISSION ")
                || line.starts_with("SCB_PICK ")
                || line.starts_with("SCB_SHORTCUT ")
                || line.starts_with("SCB_NOTIFICATION ")
                || line.starts_with("SCB_SIDEBAR ")
                || line.starts_with("SCB_NOTICE ")
            {
                let _ = send.send(line);
            } else {
                eprintln!("{line}");
            }
        }
    });
    (Browser(child), receive)
}

fn find_trace(receive: &mpsc::Receiver<String>, expected: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut recent = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let line = receive.recv_timeout(remaining).unwrap_or_else(|_| {
            panic!("find trace did not contain {expected:?}; recent events: {recent:?}")
        });
        if line.contains(expected) {
            return;
        }
        recent.push(line);
    }
}

fn enter(address: &str) {
    xdotool(&["key", "--delay", "60", "ctrl+l"]);
    xdotool(&["type", "--delay", "15", "--clearmodifiers", address]);
    xdotool(&["key", "Return"]);
}

// Give Chromium actual mouse focus before using a document access key. Native
// accelerator commands are queued; Escape followed immediately by Alt can race
// the focus handoff from the address field on a busy CI runner.
fn focus_document(window: &str) {
    let geometry = xdotool(&["getwindowgeometry", "--shell", window]);
    let dimension = |key: &str| {
        geometry
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap()
    };
    let x = (dimension("WIDTH=") - 50).to_string();
    let y = (dimension("HEIGHT=") - 50).to_string();
    xdotool(&[
        "windowfocus",
        window,
        "mousemove",
        "--sync",
        "--window",
        window,
        &x,
        &y,
        "click",
        "1",
    ]);
}

fn local_page(port: u16, path: &str) -> (&'static str, String) {
    match path {
        "/save-archive" => ("Archive snapshot fixture", r#"<link rel=stylesheet href=/saved.css><p id=saved-archive>A rendered archive with a subresource</p><script>
            addEventListener('load', () => {
                if (location.protocol === 'file:') document.title = getComputedStyle(document.getElementById('saved-archive')).color === 'rgb(12, 34, 56)' ? 'Complete HTML offline' : 'Complete HTML missing style';
            });
        </script>"#.into()),
        "/import-style" => ("Waiting for imported site CSS", r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'self'"><p id="saved-archive">An imported author stylesheet</p><p id="policy-sentinel">Page-owned inline CSS stays forbidden</p><script>
            const forbidden = document.createElement('style');
            forbidden.textContent = '#policy-sentinel { display: none !important; }';
            document.head.append(forbidden);
            setInterval(() => {
                if (getComputedStyle(document.getElementById('policy-sentinel')).display === 'none') {
                    document.title = 'Page style policy was weakened'; return;
                }
                const color = getComputedStyle(document.getElementById('saved-archive')).color;
                document.title = color === 'rgb(12, 34, 56)' ? 'Imported site CSS applied' : color === 'rgb(45, 67, 89)' ? 'Updated site CSS applied' : 'Site CSS removed';
            }, 40);
        </script>"#.into()),
        "/picker" => ("Picker fixture", format!(r#"<div id="picker-target">{}</div><script>
            setInterval(() => {{
                const target = document.getElementById('picker-target');
                const host = document.querySelector('scterra-picker');
                if (getComputedStyle(target).display === 'none') document.title = 'Picked part hidden';
                else if (host && host.shadowRoot === null && window.__scterraPicking === undefined) document.title = 'Picker isolated';
                else document.title = 'Picker fixture';
            }}, 40);
        </script>"#, "<p>A browser-owned isolated picker can select this page element.</p>".repeat(24))),
        "/permissions" => ("Checking native permissions", r#"<script>
            (async () => {
                try {
                    const stream = await navigator.mediaDevices.getUserMedia({video:true});
                    stream.getTracks().forEach(track => track.stop());
                    try {
                        const audio = await navigator.mediaDevices.getUserMedia({audio:true});
                        audio.getTracks().forEach(track => track.stop());
                        document.title = 'Unexpected microphone access';
                    } catch (error) {
                        document.title = error.name === 'NotAllowedError' ? 'Native permissions verified' : 'Unexpected microphone error';
                    }
                } catch (error) { document.title = 'Camera permission failed'; }
            })();
        </script>"#.into()),
        "/sidebar-block-redirect" => ("Sidebar redirect fixture", format!("<script>location.href = 'http://localhost:{port}/blocked-target';</script>")),
        "/notification" => ("Notification fixture", r#"<button accesskey="n" onclick="notify()">Notify</button>
        <script>
        async function notify() {
            try {
                const permission = await Notification.requestPermission();
                if (permission !== 'granted') { document.title = 'Notification not granted'; return; }
                const n = new Notification('Native notification', {body:'Fixture body'});
                document.title = n instanceof Notification ? 'Notification shown' : 'Notification held';
                n.close();
            } catch (error) { document.title = 'Notification error ' + error.name; }
        }
        </script>"#.into()),
        "/find-one" => ("First find fixture", "<p>amber amber AMBER</p><p>buried phrase</p>".into()),
        "/find-two" => ("Second find fixture", "<p>Different haystack</p>".into()),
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
    blocked_requested: AtomicUsize,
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
    if path == "/blocked-target" {
        loads.blocked_requested.fetch_add(1, Ordering::Relaxed);
    }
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
    if path == "/download-fixture.txt" {
        let text = "Real Chromium transfer, persisted without changing its start time.\n";
        return write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=download-fixture.txt\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        );
    }
    if path == "/saved.css" {
        let css = "#saved-archive { color: rgb(12, 34, 56); }";
        return write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/css\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{css}",
            css.len()
        );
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

    let saved = wait_for("initial coalesced session snapshot", || {
        let data = read_profile(profile.path())?;
        (!data.windows.is_empty() && data.windows[0].size.is_some()).then_some(data)
    });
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
    wait_for("study tab in coalesced session snapshot", || {
        read_profile(profile.path())?
            .windows
            .first()?
            .tabs
            .iter()
            .any(|tab| tab.workspace == study && tab.url == study_address)
            .then_some(())
    });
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

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn diagnostic_state_tracks_native_crash_and_clean_shutdown() {
    let directory = tempfile::tempdir().unwrap();
    let mut browser = launch(directory.path(), Some("sc://reports/"));
    let window = wait_for("local crash log window", || {
        window_with_title("Local crash log")
    });
    expect_title(&window, "Local crash log");
    wait_for("durable native running marker", || {
        let data = read_profile(directory.path())?;
        let reporter = serde_json::to_value(data.reporter).ok()?;
        (reporter["running"] == true).then_some(())
    });
    browser.0.kill().unwrap();
    browser.0.wait().unwrap();
    drop(browser);

    let mut browser = launch(directory.path(), Some("sc://reports/"));
    let window = wait_for("restarted crash log window", || {
        window_with_title("Local crash log")
    });
    expect_title(&window, "Local crash log");
    wait_for("native restart recorded as unclean", || {
        let data = read_profile(directory.path())?;
        (data.reporter.list().len() == 1 && data.reporter.list()[0].reason == "unclean-exit")
            .then_some(())
    });
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    let exit = wait_for("clean native diagnostic shutdown", || {
        browser.0.try_wait().unwrap()
    });
    assert!(exit.success());
    let data = read_profile(directory.path()).unwrap();
    assert_eq!(
        serde_json::to_value(&data.reporter).unwrap()["running"],
        false
    );
    assert!(!data.settings.crash_reports);
    assert!(!data.settings.usage_stats);
    drop(browser);

    let (mut browser, events) = launch_find(directory.path(), "sc://reports/");
    let window = wait_for("clean restart window", || {
        window_with_title("Local crash log")
    });
    expect_title(&window, "Local crash log");
    assert_eq!(
        read_profile(directory.path())
            .unwrap()
            .reporter
            .list()
            .len(),
        1
    );
    // A title can arrive before the document finishes loading. Wait for the
    // main-frame completion before activating the actual, trusted clear link.
    // Re-entering the same URL here races the old title against the new load.
    find_trace(&events, "SCB_FIND loaded");
    focus_document(&window);
    xdotool(&["key", "--delay", "120", "alt+c"]);
    wait_for("native log clear persisted", || {
        read_profile(directory.path())?
            .reporter
            .list()
            .is_empty()
            .then_some(())
    });
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(
        wait_for("final diagnostic shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn find_bar_matches_counts_case_focus_and_cross_tab_page_text() {
    let directory = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sidebar, _) = mpsc::channel();
    let loads = Arc::new(FixtureLoads::default());
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let loads = loads.clone();
            let sidebar = sidebar.clone();
            thread::spawn(move || {
                let _ = serve(stream, port, &loads, &sidebar);
            });
        }
    });
    let first = format!("http://127.0.0.1:{port}/find-one");
    let second = format!("http://127.0.0.1:{port}/find-two");
    let (mut browser, events) = launch_find(directory.path(), &first);
    let window = wait_for("first find fixture", || {
        window_with_title("First find fixture")
    });
    expect_title(&window, "First find fixture");
    find_trace(&events, "SCB_FIND loaded");
    xdotool(&["windowfocus", &window, "key", "ctrl+f"]);
    find_trace(&events, "SCB_FIND open visible=true case=false");
    xdotool(&["type", "--clearmodifiers", "amber"]);
    find_trace(&events, "ordinal=1 total=3 move=true label=1 of 3");
    xdotool(&["key", "Return"]);
    find_trace(&events, "ordinal=2 total=3 move=true label=2 of 3");
    xdotool(&["key", "shift+Return"]);
    find_trace(&events, "ordinal=1 total=3 move=true label=1 of 3");
    xdotool(&["key", "Tab", "space"]);
    find_trace(
        &events,
        "case=true ordinal=1 total=2 move=true label=1 of 2",
    );
    xdotool(&["key", "ctrl+a"]);
    xdotool(&["type", "--clearmodifiers", "absent word"]);
    find_trace(&events, "ordinal=0 total=0 move=false label=No matches");
    // Reopening must select the old text, not append to it.
    xdotool(&["key", "ctrl+f"]);
    find_trace(&events, "SCB_FIND open visible=true case=true");
    xdotool(&["type", "--clearmodifiers", "amber"]);
    find_trace(&events, "ordinal=1 total=2 move=true label=1 of 2");
    xdotool(&["key", "Escape"]);
    find_trace(
        &events,
        "SCB_FIND close visible=false case=true ordinal=-1 total=-1",
    );

    xdotool(&["key", "ctrl+t"]);
    enter(&second);
    expect_title(&window, "Second find fixture");
    xdotool(&["key", "ctrl+f"]);
    find_trace(
        &events,
        "SCB_FIND open visible=true case=true ordinal=-1 total=-1",
    );
    xdotool(&["type", "--clearmodifiers", "haystack"]);
    find_trace(&events, "ordinal=1 total=1 move=true label=1 of 1");
    xdotool(&["key", "ctrl+shift+Tab"]);
    find_trace(
        &events,
        "SCB_FIND tab visible=false case=true ordinal=-1 total=-1",
    );
    expect_title(&window, "First find fixture");
    xdotool(&["key", "ctrl+Tab"]);
    expect_title(&window, "Second find fixture");

    // Neither title nor URL contains this phrase: the result must come from
    // native visible-text extraction in the loaded background tab.
    for _ in events.try_iter() {}
    xdotool(&["key", "ctrl+shift+e"]);
    xdotool(&["type", "--clearmodifiers", "buried phrase"]);
    find_trace(&events, "SCB_TAB_TEXT ready");
    xdotool(&["key", "Down", "Return"]);
    expect_title(&window, "First find fixture");
    find_trace(&events, "SCB_FIND open visible=true case=true");
    find_trace(&events, "ordinal=1 total=1 move=true label=1 of 1");
    // Cross-tab handoff must focus and select the Find input as well.
    xdotool(&["type", "--clearmodifiers", "amber"]);
    find_trace(&events, "ordinal=1 total=2 move=true label=1 of 2");
    xdotool(&["key", "Escape", "ctrl+q"]);
    assert!(
        wait_for("find fixture clean shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_media_callbacks_use_persisted_profile_decisions() {
    let directory = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let origin = format!("http://127.0.0.1:{port}");
    let address = format!("{origin}/permissions");
    let (sidebar, _) = mpsc::channel();
    let loads = Arc::new(FixtureLoads::default());
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let loads = loads.clone();
            let sidebar = sidebar.clone();
            thread::spawn(move || {
                let _ = serve(stream, port, &loads, &sidebar);
            });
        }
    });
    let mut profile = scterra::profile::Profile::open(directory.path().into()).unwrap();
    profile
        .data
        .library
        .permissions
        .set(&origin, "camera", true);
    profile
        .data
        .library
        .permissions
        .set(&origin, "microphone", false);
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    // Repeat across a real native restart. No fake permission-UI flag: CEF must
    // resolve both requests using our repository, not Chromium's test bypass.
    for _ in 0..2 {
        let mut browser = Browser(
            browser_command(directory.path(), Some(&address))
                .arg("--use-fake-device-for-media-stream")
                .spawn()
                .unwrap(),
        );
        let window = wait_for("native media decisions from persisted store", || {
            window_with_title("Native permissions verified")
        });
        expect_title(&window, "Native permissions verified");
        xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
        assert!(wait_for("media fixture shutdown", || browser.0.try_wait().unwrap()).success());
    }
    let data = read_profile(directory.path()).unwrap();
    assert_eq!(data.library.permissions.get(&origin, "camera"), Some(true));
    assert_eq!(
        data.library.permissions.get(&origin, "microphone"),
        Some(false)
    );
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_normal_window_geometry_is_saved_and_restored() {
    let directory = tempfile::tempdir().unwrap();
    let mut browser = launch(directory.path(), Some("sc://reports/"));
    let window = wait_for("geometry fixture", || window_with_title("Local crash log"));
    xdotool(&["windowsize", &window, "940", "680"]);
    xdotool(&["windowmove", &window, "40", "60"]);
    wait_for("coalesced native normal bounds persisted", || {
        let data = read_profile(directory.path())?;
        let bounds = data.windows.first()?.bounds?;
        (bounds.x == 40 && bounds.y == 60 && bounds.width == 940 && bounds.height == 680)
            .then_some(())
    });
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(
        wait_for("geometry fixture shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
    drop(browser);
    let mut browser = launch(directory.path(), None);
    let window = wait_for("restored geometry fixture", || {
        window_with_title("Local crash log")
    });
    wait_for("native restored position and dimensions", || {
        let geometry = xdotool(&["getwindowgeometry", "--shell", &window]);
        ["X=40", "Y=60", "WIDTH=940", "HEIGHT=680"]
            .iter()
            .all(|expected| geometry.lines().any(|line| line == *expected))
            .then_some(())
    });
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(
        wait_for("restored geometry shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_mhtml_save_contains_the_rendered_page_and_its_subresources() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("snapshot.mhtml");
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sidebar, _) = mpsc::channel();
    let loads = Arc::new(FixtureLoads::default());
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let loads = loads.clone();
            let sidebar = sidebar.clone();
            thread::spawn(move || {
                let _ = serve(stream, port, &loads, &sidebar);
            });
        }
    });
    let (mut browser, events) = launch_find(
        directory.path(),
        &format!("http://127.0.0.1:{port}/save-archive"),
    );
    let window = wait_for("archive source page", || {
        window_with_title("Archive snapshot fixture")
    });
    find_trace(&events, "SCB_FIND loaded");
    xdotool(&["windowfocus", &window, "key", "ctrl+alt+s"]);
    let dialog = wait_for("native Save page chooser", || {
        window_with_title("Save page")
    });
    xdotool(&["windowfocus", &dialog, "key", "ctrl+l", "ctrl+a"]);
    xdotool(&["type", "--clearmodifiers", output.to_str().unwrap()]);
    xdotool(&["key", "Return", "alt+s"]);
    find_trace(&events, "SCB_SAVE chosen format=mhtml");
    find_trace(&events, "SCB_SAVE result success=1");
    find_trace(&events, "SCB_SAVE write success=true");
    let archive = std::fs::read_to_string(&output).expect("saved archive at the chosen path");
    assert!(
        archive.contains("multipart/related"),
        "archive must be multipart MIME"
    );
    let parts = mhtml_text_parts(&archive);
    let html = parts
        .iter()
        .find(|(headers, _)| headers.contains("Content-Type: text/html"))
        .expect("HTML part");
    assert!(html.1.contains("A rendered archive with a subresource"));
    let css = parts
        .iter()
        .find(|(headers, _)| headers.contains("saved.css"))
        .expect("captured stylesheet, not merely a link in the HTML");
    assert!(css.0.contains("Content-Location:"));
    assert!(
        css.1.contains("rgb(12, 34, 56)"),
        "decoded stylesheet: {}",
        css.1
    );
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(wait_for("archive fixture shutdown", || browser.0.try_wait().unwrap()).success());
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_complete_html_save_writes_captured_stylesheet_beside_rendered_html() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("complete.html");
    let port = fixture_server();
    let (mut browser, events) = launch_find(
        directory.path(),
        &format!("http://127.0.0.1:{port}/save-archive"),
    );
    let window = wait_for("complete HTML source page", || {
        window_with_title("Archive snapshot fixture")
    });
    find_trace(&events, "SCB_FIND loaded");
    xdotool(&["windowfocus", &window, "key", "ctrl+s"]);
    let dialog = wait_for("complete HTML chooser", || window_with_title("Save page"));
    xdotool(&["windowfocus", &dialog, "key", "ctrl+l", "ctrl+a"]);
    xdotool(&["type", "--clearmodifiers", output.to_str().unwrap()]);
    xdotool(&["key", "Return", "alt+s"]);
    find_trace(&events, "SCB_SAVE chosen format=html");
    find_trace(&events, "SCB_SAVE write success=true");
    let html = std::fs::read_to_string(&output).unwrap();
    assert!(html.contains("A rendered archive with a subresource"));
    let assets = std::fs::read_dir(directory.path())
        .unwrap()
        .filter_map(Result::ok)
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("page_files-")
        })
        .expect("local resources directory")
        .path();
    let css = std::fs::read_dir(&assets)
        .unwrap()
        .filter_map(Result::ok)
        .find(|entry| entry.path().extension().is_some_and(|ext| ext == "css"))
        .expect("captured stylesheet")
        .path();
    assert!(
        std::fs::read_to_string(&css)
            .unwrap()
            .contains("rgb(12, 34, 56)")
    );
    let relative = format!(
        "{}/{}",
        assets.file_name().unwrap().to_str().unwrap(),
        css.file_name().unwrap().to_str().unwrap()
    );
    assert!(html.contains(&relative), "rewritten HTML: {html}");
    assert!(!html.contains(&format!("http://127.0.0.1:{port}/saved.css")));
    focus_document(&window);
    enter(url::Url::from_file_path(&output).unwrap().as_str());
    expect_title(&window, "Complete HTML offline");
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(wait_for("complete HTML shutdown", || browser.0.try_wait().unwrap()).success());
}

// Chromium may encode stylesheet parts as base64 and HTML as quoted-printable.
// Inspect decoded MIME payloads rather than searching the transfer encoding.
fn mhtml_text_parts(archive: &str) -> Vec<(String, String)> {
    use base64::Engine;
    let (envelope, _) = archive.split_once("\r\n\r\n").expect("MIME envelope");
    let boundary = envelope
        .split("boundary=\"")
        .nth(1)
        .and_then(|value| value.split('"').next())
        .expect("MIME boundary");
    archive
        .split(&format!("--{boundary}"))
        .skip(1)
        .filter_map(|part| {
            let (headers, body) = part.trim_start_matches("\r\n").split_once("\r\n\r\n")?;
            let body = body.trim_end_matches("\r\n");
            let bytes = if headers
                .to_ascii_lowercase()
                .contains("content-transfer-encoding: base64")
            {
                let compact: String = body
                    .chars()
                    .filter(|ch| !ch.is_ascii_whitespace())
                    .collect();
                base64::engine::general_purpose::STANDARD
                    .decode(compact)
                    .ok()?
            } else if headers
                .to_ascii_lowercase()
                .contains("content-transfer-encoding: quoted-printable")
            {
                let unfolded = body.replace("=\r\n", "");
                let bytes = unfolded.as_bytes();
                let mut decoded = Vec::new();
                let mut index = 0;
                while index < bytes.len() {
                    if bytes[index] == b'='
                        && index + 2 < bytes.len()
                        && let Ok(hex) = std::str::from_utf8(&bytes[index + 1..index + 3])
                        && let Ok(byte) = u8::from_str_radix(hex, 16)
                    {
                        decoded.push(byte);
                        index += 3;
                        continue;
                    }
                    decoded.push(bytes[index]);
                    index += 1;
                }
                decoded
            } else {
                body.as_bytes().to_vec()
            };
            String::from_utf8(bytes)
                .ok()
                .map(|body| (headers.into(), body))
        })
        .collect()
}

#[test]
fn mhtml_assertions_decode_stylesheet_and_html_transfer_encodings() {
    let archive = "Content-Type: multipart/related; boundary=\"test\"\r\n\r\n--test\r\nContent-Type: text/html\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<p id=3D\"a\">Line=\r\n two</p>\r\n--test\r\nContent-Type: text/css\r\nContent-Location: http://example.test/saved.css\r\nContent-Transfer-Encoding: base64\r\n\r\ncCB7IGNvbG9yOiByZWQ7IH0=\r\n--test--\r\n";
    let parts = mhtml_text_parts(archive);
    assert_eq!(parts[0].1, "<p id=\"a\">Line two</p>");
    assert_eq!(parts[1].1, "p { color: red; }");
}

fn fixture_server() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sidebar, _) = mpsc::channel();
    let loads = Arc::new(FixtureLoads::default());
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let loads = loads.clone();
            let sidebar = sidebar.clone();
            thread::spawn(move || {
                let _ = serve(stream, port, &loads, &sidebar);
            });
        }
    });
    port
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_download_persists_matches_the_repository_and_clear_keeps_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("native-transfer.txt");
    let port = fixture_server();
    let mut browser = launch(directory.path(), Some(&format!("http://127.0.0.1:{port}/")));
    let window = wait_for("download source page", || {
        window_with_title("Rust browser smoke")
    });
    xdotool(&["windowfocus", &window]);
    enter(&format!("http://127.0.0.1:{port}/download-fixture.txt"));
    let dialog = wait_for("native download save chooser", || window_with_title("Save"));
    xdotool(&["windowfocus", &dialog, "key", "ctrl+l", "ctrl+a"]);
    xdotool(&["type", "--clearmodifiers", output.to_str().unwrap()]);
    xdotool(&["key", "Return", "alt+s"]);
    let completed = wait_for("CEF completion mirrored into repository", || {
        let data = read_profile(directory.path())?;
        let native = data.downloads.first()?;
        let repo = data.library.downloads.list().into_iter().next()?;
        (native.status == scterra::profile::DownloadStatus::Complete
            && repo == &native.repository_record())
            .then_some(native.clone())
    });
    assert_eq!(completed.path, output.to_str().unwrap());
    let bytes = std::fs::read(&output).unwrap();
    assert!(bytes.starts_with(b"Real Chromium transfer"));
    assert_eq!(completed.received as usize, bytes.len());
    assert!(completed.started_at() <= completed.changed_ms);
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(wait_for("download shutdown", || browser.0.try_wait().unwrap()).success());
    drop(browser);
    let (mut browser, events) = launch_find(directory.path(), "sc://downloads/");
    let window = wait_for("downloads after native restart", || {
        window_with_title("Downloads")
    });
    assert_eq!(
        read_profile(directory.path()).unwrap().downloads[0],
        completed
    );
    find_trace(&events, "SCB_FIND loaded");
    focus_document(&window);
    xdotool(&["key", "--delay", "120", "alt+c"]);
    wait_for("native clear finished removes both record views", || {
        let data = read_profile(directory.path())?;
        (data.downloads.is_empty() && data.library.downloads.list().is_empty()).then_some(())
    });
    assert_eq!(
        std::fs::read(&output).unwrap(),
        bytes,
        "clearing records must not delete files"
    );
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(
        wait_for("cleared downloads shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_startup_imports_a_legacy_database_and_uses_its_settings_and_session() {
    let directory = tempfile::tempdir().unwrap();
    let port = fixture_server();
    let original = directory.path().join("browser.db");
    let db = scterra::library::database::open_database(&original).unwrap();
    let settings = serde_json::json!({
        "theme": "dark", "homePage": format!("http://127.0.0.1:{port}/second"),
        "tabLayout": "horizontal", "startup": "restore", "addressAutofill": false
    });
    let session = serde_json::json!({"tabs": [{"url": format!("http://127.0.0.1:{port}/study"), "title": "Saved study", "entries": [], "entryIndex": 0}], "activeIndex": 0});
    db.execute(
        "INSERT INTO kv VALUES ('settings',?)",
        [settings.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO kv VALUES ('settings:vertical-default-applied','true')",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO kv VALUES ('session',?)", [session.to_string()])
        .unwrap();
    db.execute("INSERT INTO bookmarks (url,title,created_at) VALUES ('https://legacy.test/','Original bookmark',10)", []).unwrap();
    drop(db);
    let original_bytes = std::fs::read(&original).unwrap();
    let mut browser = launch(directory.path(), None);
    let window = wait_for("imported native session", || {
        window_with_title("Study smoke page")
    });
    xdotool(&["windowfocus", &window, "key", "alt+Home"]);
    expect_title(&window, "Second smoke page");
    let imported = read_profile(directory.path()).unwrap();
    assert_eq!(imported.settings.theme, scterra::native_theme::Theme::Dark);
    assert!(!imported.settings.address_autofill);
    assert!(!imported.settings.vertical_tabs);
    assert_eq!(
        imported.library.bookmarks.list()[0].title,
        "Original bookmark"
    );
    assert_eq!(imported.library.values.get("settings"), Some(&settings));
    assert_eq!(
        std::fs::read(&original).unwrap(),
        original_bytes,
        "original SQLite file is never rewritten"
    );
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(
        wait_for("legacy imported profile shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_shortcut_overrides_disable_old_bindings_and_cycle_in_frozen_recent_order() {
    let directory = tempfile::tempdir().unwrap();
    let port = fixture_server();
    let mut profile = scterra::profile::Profile::open(directory.path().into()).unwrap();
    profile
        .data
        .settings
        .shortcut_overrides
        .insert("new-tab".into(), vec!["Ctrl+Y".into()]);
    profile
        .data
        .settings
        .shortcut_overrides
        .insert("find".into(), vec!["Ctrl+G".into()]);
    profile.data.settings.recent_tab_order = true;
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let (mut browser, events) = launch_find(
        directory.path(),
        &format!("http://127.0.0.1:{port}/find-one"),
    );
    let window = wait_for("custom shortcut fixture", || {
        window_with_title("First find fixture")
    });
    find_trace(&events, "SCB_FIND loaded");
    xdotool(&["windowfocus", &window, "key", "ctrl+t", "ctrl+y"]);
    expect_title(&window, "New tab");
    enter(&format!("http://127.0.0.1:{port}/second"));
    expect_title(&window, "Second smoke page");
    wait_for(
        "one reassigned tab shortcut, not the disabled Ctrl T",
        || {
            let data = read_profile(directory.path())?;
            (data.windows.first()?.tabs.len() == 2).then_some(())
        },
    );
    xdotool(&["key", "ctrl+y"]);
    expect_title(&window, "New tab");
    enter(&format!("http://127.0.0.1:{port}/study"));
    expect_title(&window, "Study smoke page");
    // Establish a recent order that differs from the strip: [first, third, second].
    xdotool(&["key", "ctrl+1"]);
    expect_title(&window, "First find fixture");
    xdotool(&["keydown", "ctrl", "key", "Tab"]);
    expect_title(&window, "Study smoke page");
    xdotool(&["key", "Tab"]);
    expect_title(&window, "Second smoke page");
    xdotool(&["keyup", "ctrl"]);
    // Release starts a new recent sequence, whose first destination is third.
    xdotool(&["key", "ctrl+Tab"]);
    expect_title(&window, "Study smoke page");
    xdotool(&["key", "ctrl+1", "ctrl+g"]);
    find_trace(&events, "SCB_FIND open visible=true");
    xdotool(&["type", "--clearmodifiers", "amber"]);
    find_trace(&events, "ordinal=1 total=3 move=true label=1 of 3");
    xdotool(&["key", "Escape", "ctrl+q"]);
    assert!(wait_for("custom shortcut shutdown", || browser.0.try_wait().unwrap()).success());
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_permission_prompts_can_be_answered_revoked_live_and_cancelled_on_close() {
    let directory = tempfile::tempdir().unwrap();
    let port = fixture_server();
    let origin = format!("http://127.0.0.1:{port}");
    // Use fake devices, never Chromium's fake permission-UI flag.
    let mut child = browser_command(directory.path(), Some(&format!("{origin}/permissions")))
        .env("SCB_E2E_FIND", "1")
        .arg("--use-fake-device-for-media-stream")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stderr = child.stderr.take().unwrap();
    let (send, events) = mpsc::channel();
    thread::spawn(move || {
        for line in io::BufReader::new(stderr).lines().map_while(Result::ok) {
            if line.starts_with("SCB_PERMISSION ") || line.starts_with("SCB_FIND ") {
                let _ = send.send(line);
            } else {
                eprintln!("{line}");
            }
        }
    });
    let mut browser = Browser(child);
    let window = wait_for("permission prompt fixture", || {
        window_with_title("Checking native permissions")
    });
    find_trace(&events, "SCB_PERMISSION prompt camera");
    xdotool(&["windowfocus", &window, "key", "alt+a"]);
    find_trace(&events, "SCB_PERMISSION prompt microphone");
    xdotool(&["key", "alt+b"]);
    expect_title(&window, "Native permissions verified");
    let saved = read_profile(directory.path()).unwrap();
    assert_eq!(saved.library.permissions.get(&origin, "camera"), Some(true));
    assert_eq!(
        saved.library.permissions.get(&origin, "microphone"),
        Some(false)
    );
    for _ in events.try_iter() {}
    enter("sc://permissions/");
    expect_title(&window, "Site permissions");
    find_trace(&events, "SCB_FIND loaded");
    focus_document(&window);
    xdotool(&["key", "--delay", "120", "alt+r"]);
    wait_for("live revoke persisted", || {
        let data = read_profile(directory.path())?;
        data.library
            .permissions
            .get(&origin, "camera")
            .is_none()
            .then_some(())
    });
    for _ in events.try_iter() {}
    enter(&format!("{origin}/permissions"));
    find_trace(&events, "SCB_PERMISSION prompt camera");
    // Leave this request pending and close its tab: it must not persist an
    // answer or leave a prompt that can be granted to a replacement document.
    xdotool(&["key", "ctrl+t"]);
    expect_title(&window, "New tab");
    xdotool(&["key", "ctrl+1", "ctrl+w"]);
    expect_title(&window, "New tab");
    assert_eq!(
        read_profile(directory.path())
            .unwrap()
            .library
            .permissions
            .get(&origin, "camera"),
        None
    );
    enter(&format!("{origin}/permissions"));
    find_trace(&events, "SCB_PERMISSION prompt camera");
    xdotool(&["key", "alt+b"]);
    expect_title(&window, "Camera permission failed");
    assert_eq!(
        read_profile(directory.path())
            .unwrap()
            .library
            .permissions
            .get(&origin, "camera"),
        Some(false)
    );
    xdotool(&["key", "ctrl+q"]);
    assert!(
        wait_for("permission prompt fixture shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_element_picker_is_isolated_cancelable_and_persists_the_selected_part() {
    let directory = tempfile::tempdir().unwrap();
    let port = fixture_server();
    let (mut browser, events) =
        launch_find(directory.path(), &format!("http://127.0.0.1:{port}/picker"));
    let window = wait_for("element picker fixture", || {
        window_with_title("Picker fixture")
    });
    find_trace(&events, "SCB_FIND loaded");
    xdotool(&["windowfocus", &window, "key", "ctrl+alt+h"]);
    find_trace(&events, "SCB_PICK ready");
    expect_title(&window, "Picker isolated");
    xdotool(&["key", "Escape"]);
    expect_title(&window, "Picker fixture");
    assert_eq!(
        read_profile(directory.path())
            .unwrap()
            .settings
            .site_appearance
            .hidden_count("127.0.0.1"),
        0
    );
    xdotool(&["key", "ctrl+alt+h"]);
    find_trace(&events, "SCB_PICK ready");
    expect_title(&window, "Picker isolated");
    xdotool(&[
        "mousemove",
        "--window",
        &window,
        "500",
        "400",
        "key",
        "Up",
        "Return",
    ]);
    expect_title(&window, "Picked part hidden");
    wait_for("picked selector persisted", || {
        let data = read_profile(directory.path())?;
        (data.settings.site_appearance.hidden_count("127.0.0.1") == 1).then_some(())
    });
    xdotool(&["key", "ctrl+q"]);
    assert!(wait_for("picker shutdown", || browser.0.try_wait().unwrap()).success());
    drop(browser);
    let mut browser = launch(directory.path(), None);
    let window = wait_for("picked appearance after restart", || {
        window_with_title("Picked part hidden")
    });
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(wait_for("picker restart shutdown", || browser.0.try_wait().unwrap()).success());
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_site_css_imports_and_updates_preserve_the_page_inline_style_policy() {
    let directory = tempfile::tempdir().unwrap();
    let port = fixture_server();
    let mut profile = scterra::profile::Profile::open(directory.path().into()).unwrap();
    profile.data.settings.site_appearance.save_css(
        "127.0.0.1",
        format!("@import url(\"http://127.0.0.1:{port}/saved.css\");"),
    );
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let (mut browser, events) = launch_find(
        directory.path(),
        &format!("http://127.0.0.1:{port}/import-style"),
    );
    let window = wait_for("native imported author stylesheet", || {
        window_with_title("Imported site CSS applied")
    });
    find_trace(&events, "SCB_FIND loaded");
    // Same-address reload gets a fresh document: history deduplication must not
    // skip reinserting its style, nor retain the old DevTools registration.
    xdotool(&["windowfocus", &window, "key", "ctrl+r"]);
    find_trace(&events, "SCB_FIND loaded");
    expect_title(&window, "Imported site CSS applied");
    // Same-document URL changes must not orphan the old stylesheet when
    // subsequent edits replace or clear it.
    enter(&format!(
        "http://127.0.0.1:{port}/import-style#same-document"
    ));
    expect_title(&window, "Imported site CSS applied");
    xdotool(&["key", "ctrl+t"]);
    for css in ["#saved-archive { color: rgb(45, 67, 89); }", ""] {
        for _ in events.try_iter() {}
        enter("sc://site-appearance/?edit=127.0.0.1");
        expect_title(&window, "Site appearance");
        find_trace(&events, "SCB_FIND loaded");
        // Click the actual textarea rather than assuming a queued address-to-
        // document focus handoff has completed on a busy native runner.
        xdotool(&["mousemove", "--window", &window, "620", "250", "click", "1"]);
        xdotool(&["key", "ctrl+a", "BackSpace"]);
        if !css.is_empty() {
            xdotool(&["type", "--clearmodifiers", css]);
        }
        xdotool(&["key", "--delay", "100", "Tab", "Tab", "Return"]);
        wait_for("updated appearance persisted", || {
            let data = read_profile(directory.path())?;
            (data.settings.site_appearance.css("127.0.0.1") == css).then_some(())
        });
        xdotool(&["key", "ctrl+1"]);
        expect_title(
            &window,
            if css.is_empty() {
                "Site CSS removed"
            } else {
                "Updated site CSS applied"
            },
        );
        xdotool(&["key", "ctrl+2"]);
    }
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(
        wait_for("imported stylesheet shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_snooze_wakes_overdue_tabs_on_startup_and_site_tabs_after_restart() {
    use scterra::{
        profile::{Profile, now_ms},
        snooze::SnoozedTab,
    };
    let directory = tempfile::tempdir().unwrap();
    let port = fixture_server();
    let overdue_url = format!("http://127.0.0.1:{port}/other-study");
    let site_url = format!("http://127.0.0.1:{port}/second");
    let mut profile = Profile::open(directory.path().into()).unwrap();
    let now = now_ms() as i64;
    for (id, url, wake_at, host) in [
        ("overdue", overdue_url.as_str(), now - 1000, None),
        (
            "site",
            site_url.as_str(),
            now + 86_400_000,
            Some("localhost"),
        ),
    ] {
        profile
            .data
            .tab_utilities
            .snoozed
            .add(SnoozedTab {
                id: id.into(),
                url: url.into(),
                title: id.into(),
                container: None,
                snoozed_at: now - 2000,
                wake_at,
                wake_host: host.map(str::to_owned),
                group: None,
            })
            .unwrap();
    }
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let mut browser = launch(
        directory.path(),
        Some(&format!("http://127.0.0.1:{port}/article")),
    );
    let window = wait_for("snooze startup page", || {
        window_with_title("Reader smoke article")
    });
    wait_for(
        "startup timer wakes overdue tab without consuming future site tab",
        || {
            let data = read_profile(directory.path())?;
            (data.tab_utilities.snoozed.list().len() == 1
                && data
                    .windows
                    .iter()
                    .flat_map(|window| &window.tabs)
                    .any(|tab| tab.url == overdue_url))
            .then_some(())
        },
    );
    expect_title(&window, "Reader smoke article"); // Wakes in the background.
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(wait_for("snooze restart shutdown", || browser.0.try_wait().unwrap()).success());

    let mut browser = launch(directory.path(), None);
    let window = wait_for("snooze restored active page", || {
        window_with_title("Reader smoke article")
    });
    assert_eq!(
        read_profile(directory.path())
            .unwrap()
            .tab_utilities
            .snoozed
            .list()
            .len(),
        1
    );
    xdotool(&["windowfocus", &window]);
    enter(&format!("http://localhost:{port}/study"));
    expect_title(&window, "Study smoke page");
    wait_for(
        "opening matching host consumes the remaining snooze once",
        || {
            let data = read_profile(directory.path())?;
            (data.tab_utilities.snoozed.list().is_empty()
                && data
                    .windows
                    .iter()
                    .flat_map(|window| &window.tabs)
                    .filter(|tab| tab.url == site_url)
                    .count()
                    == 1)
                .then_some(())
        },
    );
    xdotool(&["key", "ctrl+9"]);
    expect_title(&window, "Second smoke page");
    xdotool(&["key", "ctrl+q"]);
    assert!(wait_for("snooze fixture shutdown", || browser.0.try_wait().unwrap()).success());
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_screenshot_shortcut_cancels_or_saves_a_rendered_png() {
    let directory = tempfile::tempdir().unwrap();
    let port = fixture_server();
    let output = directory.path().join("rendered-page.png");
    let (mut browser, events) = launch_find(
        directory.path(),
        &format!("http://127.0.0.1:{port}/article"),
    );
    let window = wait_for("screenshot source", || {
        window_with_title("Reader smoke article")
    });
    find_trace(&events, "SCB_FIND loaded");
    xdotool(&["windowfocus", &window, "key", "ctrl+shift+s"]);
    let dialog = wait_for("screenshot cancel chooser", || {
        window_with_title("Save screenshot")
    });
    xdotool(&["windowfocus", &dialog, "key", "Escape"]);
    wait_for("screenshot chooser dismissed", || {
        window_with_title("Save screenshot").is_none().then_some(())
    });
    assert!(!output.exists());
    xdotool(&["windowfocus", &window, "key", "ctrl+shift+s"]);
    let dialog = wait_for("screenshot save chooser", || {
        window_with_title("Save screenshot")
    });
    xdotool(&["windowfocus", &dialog, "key", "ctrl+l", "ctrl+a"]);
    xdotool(&["type", "--clearmodifiers", output.to_str().unwrap()]);
    xdotool(&["key", "Return", "alt+s"]);
    find_trace(&events, "SCB_SAVE result success=1");
    find_trace(&events, "SCB_SAVE write success=true");
    let png = std::fs::read(output).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(&png[12..16], b"IHDR");
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    assert!(
        width > 100 && height > 100,
        "nonempty native viewport: {width}x{height}"
    );
    assert!(png.len() > 1000, "rendered PNG, not a placeholder");
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(wait_for("screenshot shutdown", || browser.0.try_wait().unwrap()).success());
}

#[test]
#[ignore = "requires the CEF runtime, an X11 display and xdotool"]
fn native_shortcut_recorder_suppresses_actions_and_persists_a_new_binding() {
    let directory = tempfile::tempdir().unwrap();
    let (mut browser, events) = launch_find(directory.path(), "sc://settings/#keyboard");
    let window = wait_for("keyboard settings", || window_with_title("Settings"));
    find_trace(&events, "SCB_FIND loaded");
    focus_document(&window);
    xdotool(&["key", "alt+n"]);
    find_trace(&events, "SCB_SHORTCUT recording ready");
    xdotool(&["key", "ctrl+w"]); // Must be recorded, not close the only tab/window.
    find_trace(&events, "SCB_SHORTCUT recording suppressed action");
    assert!(window_with_title("Settings").is_some());
    xdotool(&["key", "Tab", "alt+n"]);
    find_trace(&events, "SCB_SHORTCUT recording ready");
    xdotool(&["key", "ctrl+shift+y"]);
    xdotool(&["key", "Tab", "Return"]);
    wait_for("recorded binding persisted", || {
        let data = read_profile(directory.path())?;
        (data.settings.shortcut_overrides.get("new-tab")? == &["Ctrl+Shift+Y"]).then_some(())
    });
    xdotool(&["key", "ctrl+shift+y"]);
    expect_title(&window, "New tab");
    xdotool(&["key", "ctrl+q"]);
    assert!(
        wait_for("shortcut recorder shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
    drop(browser);
    let mut browser = launch(directory.path(), None);
    let window = wait_for("recorded shortcut restart", || window_with_title("New tab"));
    let count = read_profile(directory.path()).unwrap().windows[0]
        .tabs
        .len();
    xdotool(&["windowfocus", &window, "key", "ctrl+shift+y"]);
    wait_for("restored binding creates a real native tab", || {
        (read_profile(directory.path())?.windows[0].tabs.len() == count + 1).then_some(())
    });
    xdotool(&["key", "ctrl+q"]);
    assert!(
        wait_for("shortcut restart shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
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

#[test]
#[ignore = "launches real X11 CEF windows with disposable Reader Mode and file preview fixtures"]
fn reader_mode_and_file_preview_disposable_fixtures() {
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
    thread::sleep(Duration::from_millis(350));
    assert_eq!(reader_script_leaks.load(Ordering::Relaxed), 0);
    assert_eq!(
        reader_http_img_hits.load(Ordering::Relaxed),
        img_hits_before_reader
    );

    xdotool(&["key", "F9"]);
    expect_title(&window, "Disposable reader source 2");
    let visits_after_return =
        wait_for("F9 returns from sc://reader/ to disposable fixture", || {
            visit_count(profile.path(), &reader_url).filter(|&count| count > visits_before_reader)
        });

    xdotool(&["key", "F9"]);
    wait_for("re-entered sc://reader/ before shutdown", || {
        active_tab_url(profile.path()).filter(|url| url.starts_with("sc://reader/?id="))
    });
    expect_title(&window, "Disposable reader source 2");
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
    expect_title(&restored_window, "Disposable reader source 3");
    wait_for("F9 on expired sc://reader/ restores original URL", || {
        visit_count(profile.path(), &reader_url).filter(|&count| count > visits_after_return)
    });
    xdotool(&["windowfocus", &restored_window, "key", "ctrl+q"]);
    let exit = wait_for("restored reader browser shutdown", || {
        restored.0.try_wait().expect("wait for browser")
    });
    assert!(exit.success());
}

#[test]
#[ignore = "requires a real CEF runtime and private Xvfb display"]
fn native_bookmark_all_tabs_groups_only_new_distinct_web_pages_and_survives_restart() {
    let port = fixture_server();
    let directory = tempfile::tempdir().unwrap();
    let first = format!("http://127.0.0.1:{port}/first");
    let second = format!("http://127.0.0.1:{port}/second");
    let mut profile = scterra::profile::Profile::open(directory.path().into()).unwrap();
    let mut existing_group = None;
    profile.update_bookmarks(|bookmarks| {
        existing_group = bookmarks.add_group("Existing folder", None);
        bookmarks.import_many([(first.as_str(), "Do not change")], 1);
        bookmarks.set_group(bookmarks.list()[0].id, existing_group);
    });
    profile.flush().unwrap();
    drop(profile);

    let (mut browser, events) = launch_find(directory.path(), &first);
    let window = wait_for("bookmark-all first web page", || {
        window_with_title("Rust browser smoke")
    });
    find_trace(&events, "SCB_FIND loaded");
    for address in [&second, &second] {
        xdotool(&["windowfocus", &window, "key", "ctrl+t"]);
        expect_title(&window, "New tab");
        find_trace(&events, "SCB_FIND loaded");
        enter(address);
        expect_title(&window, "Second smoke page");
        find_trace(&events, "SCB_FIND loaded");
    }
    xdotool(&["key", "ctrl+t"]);
    expect_title(&window, "New tab");
    find_trace(&events, "SCB_FIND loaded");
    enter("sc://settings/");
    expect_title(&window, "Settings");
    find_trace(&events, "SCB_FIND loaded");
    xdotool(&["key", "ctrl+shift+d"]);
    find_trace(&events, "SCB_NOTICE Bookmarked 1 tab in");
    let expected = wait_for("native Bookmark all tabs persistence", || {
        let data = read_profile(directory.path())?;
        let entries = data.library.bookmarks.list();
        let groups = data.library.bookmarks.groups();
        if entries.len() != 2 || groups.len() != 2 {
            return None;
        }
        assert_eq!(entries[0].url, first);
        assert_eq!(entries[0].title, "Do not change");
        assert_eq!(entries[0].group_id, existing_group);
        assert_eq!(entries[1].url, second);
        assert_eq!(entries[1].title, "Second smoke page");
        assert_eq!(entries[1].group_id, Some(groups[1].id));
        assert!(groups[1].name.starts_with("Tabs, "));
        assert_eq!(data.bookmarks.len(), 2);
        Some(data.library.bookmarks)
    });
    xdotool(&["key", "ctrl+shift+d"]);
    find_trace(&events, "SCB_NOTICE Every open page was already bookmarked");
    xdotool(&["key", "ctrl+q"]);
    assert!(wait_for("bookmark-all shutdown", || browser.0.try_wait().unwrap()).success());
    assert_eq!(
        read_profile(directory.path()).unwrap().library.bookmarks,
        expected
    );

    let mut browser = launch(directory.path(), None);
    let window = wait_for("bookmark-all restored active page", || {
        window_with_title("Settings")
    });
    assert_eq!(
        read_profile(directory.path()).unwrap().library.bookmarks,
        expected
    );
    xdotool(&["windowfocus", &window, "key", "ctrl+shift+d", "ctrl+q"]);
    assert!(
        wait_for("bookmark-all restart shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
    assert_eq!(
        read_profile(directory.path()).unwrap().library.bookmarks,
        expected
    );
}

#[test]
#[ignore = "requires CEF and a private Xvfb display"]
fn native_notifications_hold_report_update_policy_and_detach_closed_tabs() {
    let port = fixture_server();
    let directory = tempfile::tempdir().unwrap();
    let origin = format!("http://127.0.0.1:{port}");
    let mut profile = scterra::profile::Profile::open(directory.path().into()).unwrap();
    profile.data.settings.hold_notifications = true;
    profile
        .data
        .library
        .permissions
        .set(&origin, "notifications", true);
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let (mut browser, events) = launch_find(directory.path(), &format!("{origin}/notification"));
    let window = wait_for("native notification page", || {
        window_with_title("Notification fixture")
    });
    find_trace(&events, "SCB_FIND loaded");
    find_trace(&events, "SCB_NOTIFICATION policy applied held=true");
    focus_document(&window);
    xdotool(&["key", "alt+n"]);
    expect_title_with_diagnostics(&window, "Notification held", |actual| {
        eprintln!("SCB_NOTIFICATION fixture actual={actual}");
        for event in events.try_iter() {
            eprintln!("{event}");
        }
    });
    find_trace(&events, "SCB_NOTIFICATION received count=1 held=true");
    xdotool(&["key", "ctrl+k", "End", "Up", "Up", "Return"]);
    find_trace(&events, "SCB_NOTIFICATION menu count=1 unread=0 detached=0");
    xdotool(&["key", "Home", "Return"]);
    wait_for("Do not disturb disabled", || {
        (!read_profile(directory.path())?.settings.hold_notifications).then_some(())
    });
    expect_title(&window, "Notification held");
    focus_document(&window);
    xdotool(&["key", "alt+n"]);
    expect_title(&window, "Notification shown");
    find_trace(&events, "SCB_NOTIFICATION received count=2 held=false");
    xdotool(&["key", "ctrl+n"]);
    let other = wait_for("shared notification inbox second window", || {
        window_with_title("New tab")
    });
    xdotool(&[
        "windowfocus",
        &other,
        "key",
        "--delay",
        "120",
        "ctrl+k",
        "End",
        "Up",
        "Up",
        "Return",
    ]);
    find_trace(&events, "SCB_NOTIFICATION menu count=2 unread=0 detached=0");
    xdotool(&["key", "Escape", "ctrl+w"]);
    xdotool(&["windowfocus", &window, "key", "ctrl+t"]);
    enter("sc://settings/");
    expect_title(&window, "Settings");
    xdotool(&["key", "ctrl+1", "ctrl+w"]);
    expect_title(&window, "Settings");
    xdotool(&["key", "ctrl+k", "End", "Up", "Up", "Return"]);
    find_trace(&events, "SCB_NOTIFICATION menu count=2 unread=0 detached=2");
    xdotool(&["key", "Home", "Down", "Return"]);
    xdotool(&["key", "ctrl+k", "End", "Up", "Up", "Return"]);
    find_trace(&events, "SCB_NOTIFICATION menu count=0 unread=0 detached=0");
    xdotool(&["key", "Escape", "ctrl+q"]);
    assert!(wait_for("notification shutdown", || browser.0.try_wait().unwrap()).success());
}

#[test]
#[ignore = "requires CEF and a private Xvfb display"]
fn native_sidebar_blocked_navigation_retires_the_panel_and_opens_an_explanation_tab() {
    use scterra::privacy::blocker::{BlockRule, RuleWhen};
    let directory = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let loads = Arc::new(FixtureLoads::default());
    let server_loads = loads.clone();
    let (sidebar, _) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let loads = server_loads.clone();
            let sidebar = sidebar.clone();
            thread::spawn(move || {
                let _ = serve(stream, port, &loads, &sidebar);
            });
        }
    });
    let panel = format!("http://127.0.0.1:{port}/sidebar-block-redirect");
    let mut profile = scterra::profile::Profile::open(directory.path().into()).unwrap();
    profile
        .data
        .settings
        .sidebar_sites
        .push(scterra::sidebar_sites::SidebarSite {
            url: panel,
            title: "Blocked redirect panel".into(),
        });
    profile.data.settings.privacy.blocker.rules.push(BlockRule {
        id: "native-test".into(),
        domain: "localhost".into(),
        when: RuleWhen::Always,
        days: vec![],
        start: "00:00".into(),
        end: "00:00".into(),
    });
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let (mut browser, events) = launch_find(directory.path(), &format!("http://127.0.0.1:{port}/"));
    let window = wait_for("sidebar blocker home", || {
        window_with_title("Rust browser smoke")
    });
    let size = wait_for("sidebar blocker native size", || {
        read_profile(directory.path())?.windows.first()?.size
    });
    let x = (size[0] - 22).to_string();
    xdotool(&[
        "windowfocus",
        &window,
        "mousemove",
        "--window",
        &window,
        &x,
        "66",
        "click",
        "1",
    ]);
    find_trace(&events, "SCB_SIDEBAR blocked panel retired");
    expect_title(&window, "Site blocked");
    wait_for("blocked handoff added one regular tab", || {
        let data = read_profile(directory.path())?;
        let tabs = &data.windows.first()?.tabs;
        (tabs.len() == 2 && tabs[1].url.starts_with("sc://blocked/")).then_some(())
    });
    assert_eq!(
        loads.blocked_requested.load(Ordering::Relaxed),
        0,
        "blocked destination must never receive the panel or normal-tab request"
    );
    // Returning to the source page still works: no orphan panel takes its input.
    xdotool(&["key", "ctrl+w"]);
    expect_title(&window, "Rust browser smoke");
    xdotool(&["key", "ctrl+q"]);
    assert!(wait_for("sidebar blocker shutdown", || browser.0.try_wait().unwrap()).success());
}

#[test]
#[ignore = "requires CEF and a private Xvfb display"]
fn native_watch_picker_cancels_and_persists_a_selection_without_hiding_it() {
    let directory = tempfile::tempdir().unwrap();
    let port = fixture_server();
    let address = format!("http://127.0.0.1:{port}/picker");
    let (mut browser, events) = launch_find(directory.path(), &address);
    let window = wait_for("watch picker fixture", || {
        window_with_title("Picker fixture")
    });
    find_trace(&events, "SCB_FIND loaded");
    xdotool(&["windowfocus", &window, "key", "ctrl+alt+j"]);
    find_trace(&events, "SCB_PICK ready");
    expect_title(&window, "Picker isolated");
    xdotool(&["key", "Escape"]);
    expect_title(&window, "Picker fixture");
    assert!(
        read_profile(directory.path())
            .unwrap()
            .library
            .values
            .get("watch:pages")
            .is_none()
    );
    xdotool(&["key", "ctrl+alt+j"]);
    find_trace(&events, "SCB_PICK ready");
    expect_title(&window, "Picker isolated");
    xdotool(&[
        "mousemove",
        "--window",
        &window,
        "500",
        "400",
        "key",
        "Up",
        "Return",
    ]);
    find_trace(&events, "SCB_PICK watch saved");
    expect_title(&window, "Picker fixture");
    let watch = wait_for("selected watch persisted", || {
        let data = read_profile(directory.path())?;
        let value = data
            .library
            .values
            .get("watch:pages")?
            .as_array()?
            .first()?
            .clone();
        (value["selector"] == "#picker-target").then_some(value)
    });
    assert_eq!(watch["url"], address);
    assert_eq!(
        read_profile(directory.path())
            .unwrap()
            .settings
            .site_appearance
            .hidden_count("127.0.0.1"),
        0
    );
    // Selecting the same part again deduplicates instead of creating a new watch.
    xdotool(&["key", "ctrl+alt+j"]);
    find_trace(&events, "SCB_PICK ready");
    xdotool(&[
        "mousemove",
        "--window",
        &window,
        "500",
        "400",
        "key",
        "Up",
        "Return",
    ]);
    find_trace(&events, "SCB_PICK watch saved");
    assert_eq!(
        read_profile(directory.path())
            .unwrap()
            .library
            .values
            .get("watch:pages")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    xdotool(&["key", "ctrl+q"]);
    assert!(wait_for("watch picker shutdown", || browser.0.try_wait().unwrap()).success());
    let mut browser = launch(directory.path(), None);
    let window = wait_for("watch picker restart", || {
        window_with_title("Picker fixture")
    });
    assert_eq!(
        &read_profile(directory.path())
            .unwrap()
            .library
            .values
            .get("watch:pages")
            .unwrap()
            .as_array()
            .unwrap()[0],
        &watch
    );
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    assert!(
        wait_for("watch picker restart shutdown", || browser
            .0
            .try_wait()
            .unwrap())
        .success()
    );
}

#[test]
#[ignore = "requires CEF and a private Xvfb display"]
fn native_sidebar_resize_and_fullscreen_keep_the_cached_panel_without_reloading() {
    let directory = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sidebar, loaded) = mpsc::channel();
    let loads = Arc::new(FixtureLoads::default());
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let loads = loads.clone();
            let sidebar = sidebar.clone();
            thread::spawn(move || {
                let _ = serve(stream, port, &loads, &sidebar);
            });
        }
    });
    let mut profile = scterra::profile::Profile::open(directory.path().into()).unwrap();
    profile
        .data
        .settings
        .sidebar_sites
        .push(scterra::sidebar_sites::SidebarSite {
            url: format!("http://127.0.0.1:{port}/site-panel"),
            title: "Cached site panel".into(),
        });
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let (mut browser, events) = launch_find(directory.path(), &format!("http://127.0.0.1:{port}/"));
    let window = wait_for("sidebar resize source", || {
        window_with_title("Rust browser smoke")
    });
    let size = wait_for("sidebar resize native size", || {
        read_profile(directory.path())?.windows.first()?.size
    });
    xdotool(&[
        "windowfocus",
        &window,
        "mousemove",
        "--window",
        &window,
        &(size[0] - 22).to_string(),
        "66",
        "click",
        "1",
    ]);
    loaded
        .recv_timeout(Duration::from_secs(10))
        .expect("panel loaded once");
    xdotool(&["windowsize", &window, "600", "700"]);
    find_trace(
        &events,
        "SCB_SIDEBAR visibility reason=resize hidden=true open=true visible=false",
    );
    find_trace(
        &events,
        "SCB_SIDEBAR visibility reason=resize hidden=false open=true visible=true",
    );
    xdotool(&["windowfocus", &window, "key", "F11"]);
    find_trace(
        &events,
        "SCB_SIDEBAR visibility reason=fullscreen hidden=true open=true visible=false",
    );
    xdotool(&["key", "F11"]);
    find_trace(
        &events,
        "SCB_SIDEBAR visibility reason=fullscreen hidden=false open=true",
    );
    // Fullscreen exit can itself resize the window. The independent resize
    // reason must keep the panel hidden until that resize has settled.
    find_trace(
        &events,
        "SCB_SIDEBAR visibility reason=resize hidden=false open=true visible=true",
    );
    assert!(
        loaded.try_recv().is_err(),
        "resize/fullscreen reused the existing browser rather than loading a new one"
    );
    xdotool(&["key", "ctrl+q"]);
    assert!(wait_for("sidebar resize shutdown", || browser.0.try_wait().unwrap()).success());
}
