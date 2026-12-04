"""Bookmarks without icons: one on a site serving /favicon.ico, one whose page names its own icon."""
import json, os, time
now = int(time.time() * 1000)
def mark(i, url, title):
    return {"id": i, "url": url, "title": title, "createdAt": now, "groupId": None, "position": i, "icon": None}
data = {"library": {"bookmarks": {"next_id": 20, "groups": [], "entries": [
    mark(10, "http://127.0.0.1:8766/", "Icon site (favicon.ico)"),
    mark(11, "http://127.0.0.1:8765/icon.html", "Has an icon (link rel=icon)"),
    mark(12, "https://unreachable.invalid/", "Unreachable (stays a globe)"),
]}}, "settings": {"theme": "light"}}
with open(os.path.join(os.environ["PROFILE"], "profile.json"), "w") as out:
    json.dump(data, out)
