"""Writes a starting profile for screenshots: reading items, archived and snoozed tabs, a tab set."""
import json, os, time
now = int(time.time() * 1000)
day = 86_400_000
def reading(i, title, url, **extra):
    item = {"id": str(i), "url": url, "title": title, "addedAt": now - i * day, "readAt": None, "summary": None}
    item.update(extra)
    return item
def mark(i, url, title, group=None):
    return {"id": i, "url": url, "title": title, "createdAt": now, "groupId": group, "position": i, "icon": None}
data = {
    "library": {"bookmarks": {"next_id": 20, "groups": [
        {"id": 1, "name": "Work", "position": 0, "parentId": None},
        {"id": 2, "name": "Docs", "position": 1, "parentId": 1},
        {"id": 3, "name": "Recipes", "position": 2, "parentId": None},
    ], "entries": [
        mark(10, "https://github.com/", "GitHub", 1),
        mark(11, "https://doc.rust-lang.org/std/", "Rust standard library", 2),
        mark(12, "https://developer.mozilla.org/", "MDN Web Docs", 2),
        mark(13, "https://www.example.com/", "Example Domain"),
        mark(14, "https://example.com", "Example again"),
    ]},"reading": {"nextId": 5, "items": [
        reading(1, "How browsers paint a page", "https://www.example.com/paint", minutes=12, progress=0.4),
        reading(2, "A field guide to CSS layers", "https://example.org/layers", minutes=7,
                summary="Layers decide which rules win before specificity does.\n\nUnlayered styles beat every layer."),
        reading(3, "Notes on Rust error handling", "https://example.net/errors", minutes=25),
        reading(4, "The week in review", "https://news.example.com/week", readAt=now - day),
    ]}},
    "tab_utilities": {
        "archive": [
            {"id": "a1", "url": "https://example.com/old", "title": "An old article", "archivedAt": now - 3600_000,
             "lastActiveAt": now - 9 * day, "byHand": False},
            {"id": "a2", "url": "https://docs.example.org/guide", "title": "Guide", "archivedAt": now - 2 * day,
             "lastActiveAt": now - 10 * day, "byHand": True},
        ],
        "snoozed": [
            {"id": "s1", "url": "https://example.com/later", "title": "Read this tomorrow", "snoozedAt": now,
             "wakeAt": now + day},
        ],
        "tab_sets": [
            {"id": "t1", "name": "Morning", "closedAt": now - day, "tabs": [
                {"url": "https://example.com/", "title": "Example"}, {"url": "https://example.org/", "title": "Org"}]},
        ],
        "routines": [{"setId": "t1", "days": [1, 2, 3, 4, 5], "time": "09:00"}],
    },
}
# One setting changed, so Settings shows its Reset and "Reset this page to defaults".
data["settings"] = {"theme": "light"}
with open(os.path.join(os.environ["PROFILE"], "profile.json"), "w") as out:
    json.dump(data, out)
