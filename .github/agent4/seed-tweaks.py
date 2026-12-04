"""Page tweaks for two sites: one with a hidden part, one with its own CSS and a font."""
import json, os
data = {"settings": {"theme": "light", "site_appearance": {
    "css": [["news.example.org", "p { color: red; }\n"]],
    "hidden": [["example.com", [".banner"]]],
}}}
with open(os.path.join(os.environ["PROFILE"], "profile.json"), "w") as out:
    json.dump(data, out)
