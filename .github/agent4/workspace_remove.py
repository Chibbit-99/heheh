"""The smoke test's workspace removal on its own, many times, each with a fresh disposable profile.

Two windows are restored: the first has a Personal tab and a Learning tab (open), the second a
Personal new tab and a Learning tab (open). Then, as the test does: focus the first window,
right-click the second workspace letter in the sidebar's foot, press Tab and Return 160 ms apart,
and wait up to 10 s for Learning to be gone with both of its tabs moved to Personal.

Variants separate timing from behaviour:
  test   - exactly the test's keys, sent straight after the right-click.
  settle - the same, but 1.5 s after the right-click, once the editor has certainly been drawn.
  idle   - 3 s of idling after the windows show before the right-click, then as `test`.
  delay<N> - N seconds of idling (for example delay0.5), then as `test`: when the sidebar answers.
  early<N> - N seconds of idling, right-click, screenshot 0.3 s later, then no keys: did the editor open?
  probe  - as `idle`, but records which window has the keyboard focus every 10 ms for 0.6 s after
           the right-click and takes a screenshot at 0.3 s, before pressing Tab and Return.

Usage: workspace_remove.py <out dir> <variant> <runs>
"""
import hashlib, http.server, json, os, shutil, subprocess, sys, tempfile, threading, time

out, variant, runs = sys.argv[1], sys.argv[2], int(sys.argv[3])
os.makedirs(out, exist_ok=True)
binary = os.path.abspath(os.environ.get("SCTERRA_BIN", "target/debug/scterra"))
PORT = 8766
PAGES = {"/home": "Second smoke page", "/study": "Study smoke page", "/other-study": "Other study smoke page"}


class Pages(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        title = PAGES.get(self.path.split("?")[0], "Missing")
        body = f"<!doctype html><title>{title}</title><p>{title}</p>".encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Pages).serve_forever, daemon=True).start()
site = f"http://127.0.0.1:{PORT}"
home, study, other = site + "/home", site + "/study", site + "/other-study"
STUDY = 7


def tab(url, title, workspace):
    return {"url": url, "title": title, "pinned": False, "workspace": workspace, "zoom": 0.0}


def seed(directory):
    data = {
        "workspaces": [{"id": 0, "name": "Personal"}, {"id": STUDY, "name": "Learning"}],
        "windows": [
            {"tabs": [tab(home, "Second smoke page", 0), tab(study, "Study smoke page", STUDY)], "active": 1, "split": None, "size": None},
            {"tabs": [tab("sc://newtab/", "New tab", 0), tab(other, "Other study smoke page", STUDY)], "active": 1, "split": None, "size": None},
        ],
    }
    with open(os.path.join(directory, "profile.json"), "w") as file:
        json.dump(data, file)


def xdotool(*args):
    return subprocess.run(["xdotool", *args], capture_output=True, text=True).stdout.strip()


def window(title):
    found = xdotool("search", "--onlyvisible", "--name", title)
    return found.splitlines()[0] if found else None


def profile(directory):
    try:
        with open(os.path.join(directory, "profile.json")) as file:
            return json.load(file)
    except (OSError, ValueError):
        return None


def removed(data):
    if not data:
        return False
    moved = lambda url: any(t["url"] == url and t["workspace"] == 0 for w in data["windows"] for t in w["tabs"])
    return all(w["id"] != STUDY for w in data["workspaces"]) and moved(study) and moved(other)


def wait(check, seconds):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = check()
        if value:
            return value
        time.sleep(0.05)
    return None


results = []
for run in range(1, runs + 1):
    directory = tempfile.mkdtemp()
    seed(directory)
    env = dict(os.environ, SCTERRA_DATA_DIR=directory, XDG_CACHE_HOME=os.path.join(directory, "cache"))
    log = open(os.path.join(out, f"ws-{variant}-{run}.browser.log"), "w")
    started = time.monotonic()
    browser = subprocess.Popen([binary, "--disable-gpu", "--disable-background-networking", "--disable-setuid-sandbox"],
                               env=env, stdout=subprocess.DEVNULL, stderr=log)
    first = wait(lambda: window("^Study smoke page"), 20)
    second = wait(lambda: window("^Other study smoke page"), 20)
    outcome, note = "FAIL", ""
    snapshots = []
    if not (first and second):
        note = "windows did not show"
    else:
        shown = time.monotonic() - started
        if variant in ("idle", "probe"):
            time.sleep(3)
        elif variant.startswith("delay") or variant.startswith("early"):
            time.sleep(float(variant[5:]))
        data = profile(directory)
        size = data["windows"][0]["size"] if data else None
        height = size[1] if size else None
        if not height:
            note = "no saved window size"
        else:
            footer = str(height - 22)
            xdotool("windowfocus", first, "mousemove", "--window", first, "44", footer, "click", "3")
            clicked = time.monotonic()
            with open(log.name.replace(".browser.log", ".clicks"), "a") as clicks:
                clicks.write(f"right-click at {int(time.time() * 1000)}\n")
            if variant == "settle":
                time.sleep(1.5)
            focus_note = ""
            if variant == "probe":
                names = {first: "first", second: "second"}
                seen, shot = [], False
                while time.monotonic() - clicked < 0.6:
                    focused = names.get(xdotool("getwindowfocus"), "other")
                    if not seen or seen[-1][1] != focused:
                        seen.append((round((time.monotonic() - clicked) * 1000), focused))
                    if not shot and time.monotonic() - clicked > 0.3:
                        subprocess.run(["import", "-window", "root", "-resize", "50%", os.path.join(out, f"ws-probe-{run}-editor.png")])
                        shot = True
                    time.sleep(0.01)
                focus_note = " focus(ms after right-click): " + ", ".join(f"{at}={name}" for at, name in seen)
            if variant.startswith("early"):
                time.sleep(0.3)
                subprocess.run(["import", "-window", "root", "-resize", "50%", os.path.join(out, f"ws-{variant}-{run}-editor.png")])
                results.append("shot")
                with open(os.path.join(out, f"ws-{variant}.txt"), "a") as file:
                    file.write(f"{run} shot windows showed {shown:.2f}s after launch\n")
                if "SCTERRA_BIN" not in os.environ:
                    os.remove(log.name)
                browser.terminate()
                browser.wait(10)
                log.close()
                shutil.rmtree(directory, ignore_errors=True)
                continue
            xdotool("key", "--delay", "160", "Tab", "Return")
            # Watch the profile change, without slowing the browser down.
            last = None
            def check():
                global last
                data = profile(directory)
                digest = hashlib.md5(json.dumps(data, sort_keys=True).encode()).hexdigest() if data else None
                if digest != last:
                    last = digest
                    snapshots.append((round(time.monotonic() - clicked, 2), data))
                return removed(data)
            if wait(check, 10):
                outcome = "ok"
                note = f"removed {snapshots[-1][0]}s after the right-click; windows showed {shown:.2f}s after launch{focus_note}"
            else:
                data = profile(directory)
                names = [w["name"] for w in data["workspaces"]] if data else None
                note = f"after 10s workspaces={names} windows showed {shown:.2f}s after launch{focus_note}"
                subprocess.run(["import", "-window", "root", os.path.join(out, f"ws-{variant}-{run}-fail.png")])
                with open(os.path.join(out, f"ws-{variant}-{run}-profiles.json"), "w") as file:
                    json.dump(snapshots, file, indent=1)
    browser.terminate()
    try:
        browser.wait(10)
    except subprocess.TimeoutExpired:
        browser.kill()
    log.close()
    if outcome == "ok" and "SCTERRA_BIN" not in os.environ:
        os.remove(os.path.join(out, f"ws-{variant}-{run}.browser.log"))
    shutil.rmtree(directory, ignore_errors=True)
    results.append(outcome)
    with open(os.path.join(out, f"ws-{variant}.txt"), "a") as file:
        file.write(f"{run} {outcome} {note}\n")
with open(os.path.join(out, f"ws-{variant}.txt"), "a") as file:
    file.write(f"{variant}: {results.count('ok')} ok, {results.count('FAIL')} failed of {runs}\n")
