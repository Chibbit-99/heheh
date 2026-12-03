#![cfg(all(target_os = "linux", feature = "desktop"))]

use std::{
    io::{self, Read, Write},
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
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
    if address.is_some() {
        command.env("SCTERRA_SMOKE_SIDEBAR_GEOMETRY", "1");
    }
    command.args(address);
    Browser(command.spawn().expect("launch the Rust browser"))
}

fn mouse_click<'a>(window: &'a str, x: &'a str, y: &'a str) -> [&'a str; 7] {
    ["mousemove", "--window", window, x, y, "click", "1"]
}

fn sidebar_probe_rect(value: &serde_json::Value) -> Option<[i64; 4]> {
    let [x, y, width, height] = value.as_array()?.as_slice() else {
        return None;
    };
    Some([x.as_i64()?, y.as_i64()?, width.as_i64()?, height.as_i64()?])
}

fn sidebar_probe_contains(outer: [i64; 4], inner: [i64; 4]) -> bool {
    let [ox, oy, ow, oh] = outer;
    let [ix, iy, iw, ih] = inner;
    ow > 0
        && oh > 0
        && iw > 0
        && ih > 0
        && ix >= ox
        && iy >= oy
        && ix.saturating_add(iw) <= ox.saturating_add(ow)
        && iy.saturating_add(ih) <= oy.saturating_add(oh)
}

fn sidebar_probe_geometry(directory: &Path) -> Option<serde_json::Value> {
    let path = directory.join("sidebar-smoke-geometry.json");
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return None,
    }
    // Ask the first smoke window to snapshot its Views now, not during startup.
    if !Command::new("xdotool")
        .args(["key", "ctrl+shift+F8"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?
        .success()
    {
        return None;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Ok(file) = std::fs::File::open(&path)
            && let Ok(geometry) = serde_json::from_reader(file.take(4096))
        {
            return Some(geometry);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(40));
    }
}

fn sidebar_x11_fields<const N: usize>(args: &[&str], keys: [&str; N]) -> Option<[i64; N]> {
    let output = Command::new("xdotool").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = std::str::from_utf8(&output.stdout).ok()?;
    let mut values = [0; N];
    for (index, expected) in keys.iter().enumerate() {
        let value = text.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key == *expected).then_some(value)
        })?;
        values[index] = value.parse().ok()?;
    }
    Some(values)
}

fn sidebar_xdotool_send(args: &[&str]) -> bool {
    Command::new("xdotool")
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .is_some_and(|status| status.success())
}

fn sidebar_web_control(
    geometry: &serde_json::Value,
    root: [i64; 4],
    window: &str,
    loads: &FixtureLoads,
    pointer_matches: impl Fn(i64, i64) -> Option<(bool, bool)>,
) -> Option<&'static str> {
    let web = &geometry["active_web"];
    let bounds = sidebar_probe_rect(&web["from_screen"])?;
    if !web["drawn"].as_bool()? || !sidebar_probe_contains(root, bounds) {
        return None;
    }
    let [x, y, width, height] = bounds;
    let center_x = x.checked_add(width / 2)?;
    let center_y = y.checked_add(height / 2)?;
    let x = center_x.to_string();
    let y = center_y.to_string();
    let mouse = mouse_click(window, &x, &y);
    if !sidebar_xdotool_send(&mouse[..5]) {
        return None;
    }
    let (position_matches, top_level_matches) = pointer_matches(center_x, center_y)?;
    eprintln!(
        "sidebar fixture web positive control: x11_position_matches={position_matches} x11_top_level_matches={top_level_matches}",
    );
    if !position_matches {
        return None;
    }
    let baseline_press = loads.web_control_pointer_down.load(Ordering::Relaxed);
    let baseline_click = loads.web_control_click.load(Ordering::Relaxed);
    if !sidebar_xdotool_send(&mouse[5..]) {
        return None;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if loads.web_control_click.load(Ordering::Relaxed) > baseline_click {
            return Some("trusted_web_click");
        }
        if Instant::now() >= deadline {
            return Some(
                if loads.web_control_pointer_down.load(Ordering::Relaxed) > baseline_press {
                    "trusted_web_pointerdown_only"
                } else {
                    "no_new_web_receipt_inconclusive"
                },
            );
        }
        thread::sleep(Duration::from_millis(40));
    }
}

fn sidebar_home_visits(directory: &Path, home: &str) -> Option<u32> {
    read_profile(directory)?
        .history
        .iter()
        .find(|visit| visit.url == home)
        .map(|visit| visit.count)
}

fn sidebar_wait_for_reload(directory: &Path, home: &str, baseline: u32) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if sidebar_home_visits(directory, home).is_some_and(|count| count > baseline) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(40));
    }
}

fn sidebar_keyboard_reload_control(directory: &Path, window: &str, home: &str) -> Option<bool> {
    if !sidebar_xdotool_send(&["key", "ctrl+shift+F7"]) {
        return None;
    }
    let geometry = sidebar_probe_geometry(directory)?;
    let reload = &geometry["reload"];
    let focused = reload["focused"].as_bool()?;
    let x11_focus = Command::new("xdotool")
        .arg("getwindowfocus")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim() == window);
    eprintln!(
        "sidebar fixture keyboard control: reload_focused={focused} x11_top_level_focused={x11_focus:?}",
    );
    if !focused
        || x11_focus != Some(true)
        || !geometry["verified_reload"].as_bool()?
        || !reload["enabled"].as_bool()?
        || !reload["drawn"].as_bool()?
    {
        return None;
    }
    let baseline = sidebar_home_visits(directory, home)?;
    eprintln!("sidebar fixture keyboard control: sending physical Space");
    if !sidebar_xdotool_send(&["key", "space"]) {
        return None;
    }
    Some(sidebar_wait_for_reload(directory, home, baseline))
}

fn sidebar_reload_control(
    directory: &Path,
    window: &str,
    home: &str,
    failed_x: &str,
    failed_y: &str,
    loads: &FixtureLoads,
) -> Option<bool> {
    let geometry = sidebar_probe_geometry(directory)?;
    eprintln!("sidebar fixture settled geometry: {geometry}");

    let client = sidebar_probe_rect(&geometry["client"])?;
    let root = sidebar_probe_rect(&geometry["root"]["from_screen"])?;
    let toolbar = sidebar_probe_rect(&geometry["toolbar"]["from_screen"])?;
    let reload = &geometry["reload"];
    let target = sidebar_probe_rect(&reload["from_screen"])?;
    let [
        window_id,
        origin_x,
        origin_y,
        client_width,
        client_height,
        screen,
    ] = sidebar_x11_fields(
        &["getwindowgeometry", "--shell", window],
        ["WINDOW", "X", "Y", "WIDTH", "HEIGHT", "SCREEN"],
    )?;
    // The locked CEF binding does not copy back convert_point_to_window's
    // mutable Point. Use screen bounds checked against the actual X11 client.
    if (geometry["scale"].as_f64()? - 1.0).abs() > f64::EPSILON
        || window_id != window.parse::<i64>().ok()?
        || root != client
        || client != [0, 0, client_width, client_height]
        || client_width < 540
        || client_height < 360
        || !sidebar_probe_contains(root, toolbar)
        || !sidebar_probe_contains(toolbar, target)
        || !geometry["verified_reload"].as_bool()?
        || !reload["enabled"].as_bool()?
        || !reload["visible"].as_bool()?
        || !reload["drawn"].as_bool()?
    {
        return None;
    }
    let original_pointer = [failed_x.parse().ok()?, failed_y.parse().ok()?, 1, 1];
    let covers_original_pointer = |view: &str| {
        sidebar_probe_rect(&geometry[view]["from_screen"])
            .map(|bounds| sidebar_probe_contains(bounds, original_pointer))
    };
    let pointer_matches = |relative_x: i64, relative_y: i64| {
        let [actual_x, actual_y, actual_screen, pointer_window] = sidebar_x11_fields(
            &["getmouselocation", "--shell"],
            ["X", "Y", "SCREEN", "WINDOW"],
        )?;
        Some((
            actual_screen == screen
                && actual_x == origin_x.checked_add(relative_x)?
                && actual_y == origin_y.checked_add(relative_y)?,
            pointer_window == window_id,
        ))
    };
    let original_x11 = pointer_matches(original_pointer[0], original_pointer[1]);
    eprintln!(
        "sidebar fixture measured original point: x11_pointer_matches={:?} x11_top_level_matches={:?} inside_rail_first={:?} inside_active_web={:?}",
        original_x11.map(|(point, _)| point),
        original_x11.map(|(_, top_level)| top_level),
        covers_original_pointer("rail_first"),
        covers_original_pointer("active_web"),
    );

    let [x, y, width, height] = target;
    let center_x = x.checked_add(width / 2)?;
    let center_y = y.checked_add(height / 2)?;
    let x = center_x.to_string();
    let y = center_y.to_string();
    let baseline = sidebar_home_visits(directory, home)?;
    let mouse = mouse_click(window, &x, &y);
    // As in the original click, use window-relative movement and an XTEST
    // click with no --window override. Verify the position before clicking.
    if !sidebar_xdotool_send(&mouse[..5]) || !pointer_matches(center_x, center_y)?.0 {
        return None;
    }
    // Observe the native display states without holding a button or changing
    // any state. The one physical Reload click still follows the normal path.
    let before_reload = sidebar_probe_geometry(directory);
    let reload_state = before_reload
        .as_ref()
        .and_then(|geometry| geometry["reload"]["button_state"].as_str());
    eprintln!(
        "sidebar fixture native button states: rail_after_sidebar_click={:?} reload_before_control_click={reload_state:?}",
        geometry["rail_first"]["button_state"].as_str(),
    );
    if !pointer_matches(center_x, center_y)?.0 || !sidebar_xdotool_send(&mouse[5..]) {
        return None;
    }
    let reloaded = sidebar_wait_for_reload(directory, home, baseline);
    if !reloaded {
        let web_control = read_profile(directory).and_then(|profile| {
            let [session] = profile.windows.as_slice() else {
                return None;
            };
            if session.tabs.get(session.active)?.url != home {
                return None;
            }
            sidebar_web_control(&geometry, root, window, loads, pointer_matches)
        });
        eprintln!("sidebar fixture web positive control: fresh_receipt={web_control:?}");
        let keyboard_reload = sidebar_keyboard_reload_control(directory, window, home);
        eprintln!("sidebar fixture keyboard control: fresh_home_visit={keyboard_reload:?}");
    }
    Some(reloaded)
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
        _ => {
            // This probe observes, but never consumes, the first physical input
            // delivered to the synthetic home document.
            let input_probe = if path == "/" {
                r#"<script>
                    for (const name of ['pointerdown', 'click']) {
                        document.addEventListener(name, event => {
                            if (event.isTrusted && event.button === 0) {
                                navigator.sendBeacon('/__smoke_sidebar_pointer?' + name);
                            }
                        }, {capture: true, once: true});
                        const onInertCenter = event => {
                            if (event.isTrusted && event.button === 0
                                && Math.abs(event.clientX - innerWidth / 2) <= 8
                                && Math.abs(event.clientY - innerHeight / 2) <= 8
                                && event.target instanceof Element
                                && !event.target.closest('a, button, input, select, textarea, [contenteditable]')) {
                                navigator.sendBeacon('/__smoke_sidebar_pointer?web_control_' + name);
                                document.removeEventListener(name, onInertCenter, true);
                            }
                        };
                        document.addEventListener(name, onInertCenter, true);
                    }
                </script>"#
            } else {
                ""
            };
            (
                "Rust browser smoke",
                format!(
                    "{input_probe}<h1>Local smoke page</h1><a id=internal href=\"sc://history/\">Browser history</a><br><a href=\"http://127.0.0.1:{port}/second\">Next page</a>",
                ),
            )
        }
    }
}

#[derive(Default)]
struct FixtureLoads {
    home_pointer_down: AtomicBool,
    home_click: AtomicBool,
    web_control_pointer_down: AtomicUsize,
    web_control_click: AtomicUsize,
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
    let mut request_line = request
        .split_once("\r\n")
        .map_or("", |(line, _)| line)
        .split_ascii_whitespace();
    let method = request_line.next().unwrap_or_default();
    let path = request_line.next().unwrap_or_default();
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
    let browser_receipt = match (method, path) {
        ("POST", "/__smoke_sidebar_pointer?pointerdown") => Some(&loads.home_pointer_down),
        ("POST", "/__smoke_sidebar_pointer?click") => Some(&loads.home_click),
        _ => None,
    };
    let control_receipt = match (method, path) {
        ("POST", "/__smoke_sidebar_pointer?web_control_pointerdown") => {
            Some(&loads.web_control_pointer_down)
        }
        ("POST", "/__smoke_sidebar_pointer?web_control_click") => Some(&loads.web_control_click),
        _ => None,
    };
    if let Some(receipt) = browser_receipt {
        receipt.store(true, Ordering::Relaxed);
    }
    if let Some(receipt) = control_receipt {
        receipt.fetch_add(1, Ordering::Relaxed);
    }
    if browser_receipt.is_some() || control_receipt.is_some() {
        return stream.write_all(
            b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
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
    let site_button_y = "66";
    let press_site_button = || {
        xdotool(&mouse_click(&window, &site_button_x, site_button_y));
    };
    press_site_button();
    let sidebar_request = sidebar_loads.recv_timeout(Duration::from_secs(10));
    if sidebar_request.is_err() {
        let web_receipt = if fixture_loads.home_click.load(Ordering::Relaxed) {
            "web_click_received"
        } else if fixture_loads.home_pointer_down.load(Ordering::Relaxed) {
            "web_pointerdown_received"
        } else {
            "no_web_receipt_inconclusive"
        };
        let saved = read_profile(profile.path());
        let saved_site = |url: &str| {
            saved.as_ref().map(|data| {
                data.settings
                    .sidebar_sites
                    .iter()
                    .any(|site| site.url == url)
            })
        };
        eprintln!(
            "sidebar fixture timeout: web_receipt={web_receipt} seed_present={:?} home_added_to_rail={:?}",
            saved_site(&sidebar_url),
            saved_site(&home),
        );
        let control = sidebar_reload_control(
            profile.path(),
            &window,
            &home,
            &site_button_x,
            site_button_y,
            &fixture_loads,
        );
        eprintln!("sidebar fixture native reload control: fresh_home_visit={control:?}");
    }
    sidebar_request.expect("sidebar site requested");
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

    xdotool(&["key", "ctrl+shift+Delete"]);
    expect_title(&window, "Clear browsing data");
    xdotool(&["windowfocus", &window, "key", "ctrl+q"]);
    let exit = wait_for("restored browser shutdown", || {
        restored.0.try_wait().expect("wait for browser")
    });
    assert!(exit.success());
}
