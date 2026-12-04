"""Ordinary start-up time, with a fresh disposable profile each launch.

For each launch: the time from starting the browser to (a) its window being visible, (b) the
page's request reaching the local server, and (c) the window's title being the page's, which
needs the page loaded. Runs with and without a sidebar site; only with one does the browser
wait for the sites rail before making the first page.

Usage: startup.py <out file> <label> <binary> <runs>
"""
import http.server, json, os, shutil, statistics, subprocess, sys, tempfile, threading, time

out, label, binary, runs = sys.argv[1], sys.argv[2], os.path.abspath(sys.argv[3]), int(sys.argv[4])
PORT = 8767
requested = {}


class Pages(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path.split("?")[0]
        requested.setdefault(path, time.monotonic())
        title = "Startup page" if path == "/page" else "Side page"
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


def visible(name=None, pid=None):
    query = ["--pid", str(pid)] if pid else ["--name", name]
    found = subprocess.run(["xdotool", "search", "--onlyvisible", *query], capture_output=True, text=True).stdout
    return bool(found.strip())


def poll(check, seconds=20):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if check():
            return time.monotonic()
        time.sleep(0.01)
    return None


rows = []
for sites in (False, True):
    for run in range(runs):
        directory = tempfile.mkdtemp()
        settings = {"sidebar_sites": [{"url": site + "/side", "title": "Side"}]} if sites else {}
        data = {"settings": settings, "windows": [{"tabs": [{"url": site + "/page", "title": "", "pinned": False, "workspace": 0, "zoom": 0.0}], "active": 0, "split": None, "size": None}]}
        with open(os.path.join(directory, "profile.json"), "w") as file:
            json.dump(data, file)
        requested.clear()
        env = dict(os.environ, SCTERRA_DATA_DIR=directory, XDG_CACHE_HOME=os.path.join(directory, "cache"))
        start = time.monotonic()
        errors = open(os.path.join(os.path.dirname(out), f"startup-{label}-{'site' if sites else 'plain'}-{run}.log"), "w")
        browser = subprocess.Popen([binary, "--disable-gpu", "--disable-background-networking", "--disable-setuid-sandbox"],
                                   env=env, stdout=subprocess.DEVNULL, stderr=errors)
        shown = poll(lambda: visible(pid=browser.pid))
        request = poll(lambda: "/page" in requested)
        titled = poll(lambda: visible("^Startup page"))
        ms = lambda moment: round((moment - start) * 1000) if moment else None
        rows.append({"sites": sites, "window": ms(shown), "request": ms(request), "title": ms(titled)})
        browser.terminate()
        try:
            browser.wait(10)
        except subprocess.TimeoutExpired:
            browser.kill()
        errors.close()
        if titled:
            os.remove(errors.name)
        shutil.rmtree(directory, ignore_errors=True)
        time.sleep(0.5)

with open(out, "a") as file:
    for sites in (False, True):
        chosen = [row for row in rows if row["sites"] == sites]
        file.write(f"{label} sidebar_site={'yes' if sites else 'no '}:")
        for key in ("window", "request", "title"):
            values = [row[key] for row in chosen if row[key] is not None]
            missing = len(chosen) - len(values)
            if values:
                file.write(f"  {key} median {statistics.median(values)} ms (min {min(values)}, max {max(values)}{', missing ' + str(missing) if missing else ''})")
        file.write("\n")
    file.write(f"{label} raw: {json.dumps(rows)}\n")
