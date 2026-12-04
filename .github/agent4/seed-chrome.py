"""Tabs, workspaces and a sidebar site for the tab sidebar, tab strip and site panel screenshots.
STRIP=1 puts the tabs across the top, with enough of them to scroll."""
import base64, json, os, time
now = int(time.time() * 1000)
site = "http://127.0.0.1:8765/"
dot = "data:image/png;base64," + base64.b64encode(open(".github/agent4/site/dot.png", "rb").read()).decode()
strip = os.environ.get("STRIP") == "1"
split = os.environ.get("SPLIT") == "1"
def tab(url, title, pinned=False, workspace=0):
    return {"url": url, "title": title, "pinned": pinned, "workspace": workspace, "zoom": 0.0}
tabs = [tab(site + "a.html", "Page A", pinned=True), tab(site + "b.html", "Page B"),
        tab(site + "long.html", "A page with a rather long title that does not fit"), tab("sc://settings/", "Settings"),
        tab(site + "icon.html", "Has an icon"), tab("sc://newtab/", "New tab", workspace=1)]
if strip:
    tabs += [tab(site + f"a.html?{n}", f"Extra tab {n}") for n in range(1, 13)]
data = {
    "settings": {"theme": "light", "vertical_tabs": not strip,
                 "sidebar_sites": [{"url": site + "b.html", "title": "Notes"}, {"url": "https://unreachable.invalid/", "title": ""}]},
    "library": {"bookmarks": {"next_id": 20, "groups": [], "entries": [
        {"id": 10, "url": site + "b.html", "title": "Page B", "createdAt": now, "groupId": None, "position": 0, "icon": None}],
        "icons": {"127.0.0.1:8765": dot}}},
    "workspaces": [{"id": 0, "name": "Personal"}, {"id": 1, "name": "Study"}],
    "windows": [{"tabs": tabs, "active": 0 if split else 1, "split": [0, 2] if split else None, "size": [1280, 860]}],
}
with open(os.path.join(os.environ["PROFILE"], "profile.json"), "w") as out:
    json.dump(data, out)
