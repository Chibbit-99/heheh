import json, os
p = os.environ["PROFILE"]
os.makedirs(p, exist_ok=True)
json.dump({"settings": {"sidebar_sites": [{"url": "http://127.0.0.1:8765/b.html", "title": "Sidebar site fixture"}]}}, open(os.path.join(p, "profile.json"), "w"))
