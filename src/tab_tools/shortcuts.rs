use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub struct ShortcutDef {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub keys: &'static [&'static str],
    pub installed_app: bool,
}

pub const SHORTCUT_GROUPS: [&str; 4] =
    ["Tabs and windows", "Pages", "Finding and going", "scTerra"];
pub const SHORTCUTS: &[ShortcutDef] = &[
    ShortcutDef {
        id: "new-tab",
        label: "New tab",
        group: "Tabs and windows",
        keys: &["Ctrl+T"],
        installed_app: false,
    },
    ShortcutDef {
        id: "close-tab",
        label: "Close tab",
        group: "Tabs and windows",
        keys: &["Ctrl+W"],
        installed_app: true,
    },
    ShortcutDef {
        id: "reopen-tab",
        label: "Reopen closed tab",
        group: "Tabs and windows",
        keys: &["Ctrl+Shift+T"],
        installed_app: false,
    },
    ShortcutDef {
        id: "next-tab",
        label: "Next tab",
        group: "Tabs and windows",
        keys: &["Ctrl+Tab", "Ctrl+PageDown"],
        installed_app: false,
    },
    ShortcutDef {
        id: "previous-tab",
        label: "Previous tab",
        group: "Tabs and windows",
        keys: &["Ctrl+Shift+Tab", "Ctrl+PageUp"],
        installed_app: false,
    },
    ShortcutDef {
        id: "search-tabs",
        label: "Search tabs",
        group: "Tabs and windows",
        keys: &["Ctrl+Shift+E"],
        installed_app: false,
    },
    ShortcutDef {
        id: "new-window",
        label: "New window",
        group: "Tabs and windows",
        keys: &["Ctrl+N"],
        installed_app: false,
    },
    ShortcutDef {
        id: "private-window",
        label: "New private window",
        group: "Tabs and windows",
        keys: &["Ctrl+Shift+N"],
        installed_app: false,
    },
    ShortcutDef {
        id: "fullscreen",
        label: "Full screen",
        group: "Tabs and windows",
        keys: &["F11"],
        installed_app: true,
    },
    ShortcutDef {
        id: "quit",
        label: "Quit",
        group: "Tabs and windows",
        keys: &["Ctrl+Q"],
        installed_app: true,
    },
    ShortcutDef {
        id: "reload",
        label: "Reload",
        group: "Pages",
        keys: &["Ctrl+R", "F5"],
        installed_app: true,
    },
    ShortcutDef {
        id: "hard-reload",
        label: "Reload without the cache",
        group: "Pages",
        keys: &["Ctrl+Shift+R", "Shift+F5", "Ctrl+F5"],
        installed_app: true,
    },
    ShortcutDef {
        id: "back",
        label: "Back",
        group: "Pages",
        keys: &["Alt+Left", "Ctrl+["],
        installed_app: true,
    },
    ShortcutDef {
        id: "forward",
        label: "Forward",
        group: "Pages",
        keys: &["Alt+Right", "Ctrl+]"],
        installed_app: true,
    },
    ShortcutDef {
        id: "home",
        label: "Home",
        group: "Pages",
        keys: &["Alt+Home"],
        installed_app: false,
    },
    ShortcutDef {
        id: "zoom-in",
        label: "Zoom in",
        group: "Pages",
        keys: &["Ctrl+=", "Ctrl+Plus", "Ctrl+Shift+Plus", "Ctrl+Shift+="],
        installed_app: true,
    },
    ShortcutDef {
        id: "zoom-out",
        label: "Zoom out",
        group: "Pages",
        keys: &["Ctrl+-"],
        installed_app: true,
    },
    ShortcutDef {
        id: "zoom-reset",
        label: "Actual size",
        group: "Pages",
        keys: &["Ctrl+0"],
        installed_app: true,
    },
    ShortcutDef {
        id: "print",
        label: "Print",
        group: "Pages",
        keys: &["Ctrl+P"],
        installed_app: true,
    },
    ShortcutDef {
        id: "save-page",
        label: "Save page",
        group: "Pages",
        keys: &["Ctrl+S"],
        installed_app: false,
    },
    ShortcutDef {
        id: "reader",
        label: "Reader view",
        group: "Pages",
        keys: &["F9"],
        installed_app: false,
    },
    ShortcutDef {
        id: "screenshot",
        label: "Screenshot",
        group: "Pages",
        keys: &["Ctrl+Shift+S"],
        installed_app: false,
    },
    ShortcutDef {
        id: "view-source",
        label: "View page source",
        group: "Pages",
        keys: &["Ctrl+U"],
        installed_app: false,
    },
    ShortcutDef {
        id: "devtools",
        label: "Developer tools",
        group: "Pages",
        keys: &["F12", "Ctrl+Shift+I"],
        installed_app: true,
    },
    ShortcutDef {
        id: "address-bar",
        label: "Go to the address bar",
        group: "Finding and going",
        keys: &["Ctrl+L", "Alt+D", "F6"],
        installed_app: false,
    },
    ShortcutDef {
        id: "find",
        label: "Find in page",
        group: "Finding and going",
        keys: &["Ctrl+F"],
        installed_app: true,
    },
    ShortcutDef {
        id: "palette",
        label: "Command palette",
        group: "Finding and going",
        keys: &["Ctrl+K"],
        installed_app: false,
    },
    ShortcutDef {
        id: "link-hints",
        label: "Link hints",
        group: "Finding and going",
        keys: &["Ctrl+."],
        installed_app: false,
    },
    ShortcutDef {
        id: "open-file",
        label: "Open file",
        group: "Finding and going",
        keys: &["Ctrl+O"],
        installed_app: false,
    },
    ShortcutDef {
        id: "assistant",
        label: "Assistant",
        group: "scTerra",
        keys: &["Ctrl+Shift+A"],
        installed_app: false,
    },
    ShortcutDef {
        id: "bookmark",
        label: "Bookmark this page",
        group: "scTerra",
        keys: &["Ctrl+D"],
        installed_app: false,
    },
    ShortcutDef {
        id: "bookmark-all-tabs",
        label: "Bookmark all tabs",
        group: "scTerra",
        keys: &["Ctrl+Shift+D"],
        installed_app: false,
    },
    ShortcutDef {
        id: "bookmarks-bar",
        label: "Show or hide bookmarks bar",
        group: "scTerra",
        keys: &["Ctrl+Shift+B"],
        installed_app: false,
    },
    ShortcutDef {
        id: "bookmarks",
        label: "Bookmarks",
        group: "scTerra",
        keys: &["Ctrl+Shift+O"],
        installed_app: false,
    },
    ShortcutDef {
        id: "history",
        label: "History",
        group: "scTerra",
        keys: &["Ctrl+H"],
        installed_app: false,
    },
    ShortcutDef {
        id: "downloads",
        label: "Downloads",
        group: "scTerra",
        keys: &["Ctrl+J"],
        installed_app: false,
    },
    ShortcutDef {
        id: "settings",
        label: "Settings",
        group: "scTerra",
        keys: &["Ctrl+,"],
        installed_app: false,
    },
    ShortcutDef {
        id: "clear-data",
        label: "Clear browsing data",
        group: "scTerra",
        keys: &["Ctrl+Shift+Delete"],
        installed_app: false,
    },
    ShortcutDef {
        id: "passwords",
        label: "Fill a saved password",
        group: "scTerra",
        keys: &["Ctrl+Shift+L"],
        installed_app: false,
    },
    ShortcutDef {
        id: "task-manager",
        label: "Task Manager",
        group: "scTerra",
        keys: &["Shift+Escape"],
        installed_app: false,
    },
];

pub fn palette_shortcut(command: &str) -> Option<&'static str> {
    match command {
        "new-tab" => Some("new-tab"),
        "private-window" => Some("private-window"),
        "reopen-tab" => Some("reopen-tab"),
        "find" => Some("find"),
        "bookmark" => Some("bookmark"),
        "bookmark-all-tabs" => Some("bookmark-all-tabs"),
        "bookmarks-bar" => Some("bookmarks-bar"),
        "reader" => Some("reader"),
        "fill-password" => Some("passwords"),
        "assistant" => Some("assistant"),
        "new-window" => Some("new-window"),
        "task-manager" => Some("task-manager"),
        "link-hints" => Some("link-hints"),
        "open-file" => Some("open-file"),
        "view-source" => Some("view-source"),
        "search-tabs" => Some("search-tabs"),
        "history" => Some("history"),
        "bookmarks" => Some("bookmarks"),
        "downloads" => Some("downloads"),
        "settings" => Some("settings"),
        "screenshot" => Some("screenshot"),
        "print" => Some("print"),
        "fullscreen" => Some("fullscreen"),
        "devtools" => Some("devtools"),
        "save-page" => Some("save-page"),
        "clear-data" => Some("clear-data"),
        "go-home" => Some("home"),
        _ => None,
    }
}

pub const MAX_KEYS_PER_SHORTCUT: usize = 3;
pub const FIXED_SHORTCUTS: [(&str, &str); 2] = [
    ("Go to tab 1 to 8, or the last tab", "Ctrl 1 to 9"),
    ("Switch workspace", "Ctrl Alt 1 to 9"),
];
const MODIFIERS: [&str; 3] = ["Ctrl", "Alt", "Shift"];
const NAMED_KEYS: [&str; 16] = [
    "Tab",
    "Escape",
    "Delete",
    "Backspace",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Left",
    "Right",
    "Up",
    "Down",
    "Space",
    "Enter",
    "Insert",
    "Plus",
];
const PUNCTUATION: [&str; 11] = [".", ",", "-", "=", "[", "]", "/", ";", "'", "`", "\\"];

fn function_key(key: &str) -> bool {
    key.strip_prefix('F').is_some_and(|number| {
        matches!(
            number.as_bytes(),
            [b'1'..=b'9'] | [b'1', b'0'..=b'9'] | [b'2', b'0'..=b'4']
        )
    })
}

pub fn is_combo(combo: &str) -> bool {
    let mut parts = combo.rsplit('+');
    let Some(key) = parts.next() else {
        return false;
    };
    let named = matches!(key.as_bytes(), [b'A'..=b'Z' | b'0'..=b'9'])
        || function_key(key)
        || NAMED_KEYS.contains(&key)
        || PUNCTUATION.contains(&key);
    let mut upper = MODIFIERS.len();
    named
        && combo.len() <= 40
        && parts.all(|part| {
            let Some(index) = MODIFIERS.iter().position(|&modifier| modifier == part) else {
                return false;
            };
            let valid = index < upper;
            upper = index;
            valid
        })
}

pub fn is_usable_combo(combo: &str) -> bool {
    is_combo(combo)
        && (combo.starts_with("Ctrl+")
            || combo.starts_with("Alt+")
            || combo == "Shift+Escape"
            || combo.rsplit('+').next().is_some_and(function_key))
}

pub type ShortcutOverrides = HashMap<String, Vec<String>>;

pub fn valid_overrides(overrides: &ShortcutOverrides) -> bool {
    overrides.iter().all(|(id, keys)| {
        SHORTCUTS.iter().any(|shortcut| shortcut.id == id)
            && keys.len() <= MAX_KEYS_PER_SHORTCUT
            && keys.iter().all(|key| is_usable_combo(key))
    })
}

pub fn keys_for<'a>(shortcut: &ShortcutDef, overrides: &'a ShortcutOverrides) -> Vec<&'a str> {
    overrides.get(shortcut.id).map_or_else(
        || shortcut.keys.to_vec(),
        |keys| keys.iter().map(String::as_str).collect(),
    )
}

pub fn build_keymap(overrides: &ShortcutOverrides) -> HashMap<&str, &'static str> {
    let mut map = HashMap::new();
    for shortcut in SHORTCUTS {
        if !overrides.contains_key(shortcut.id) {
            map.extend(shortcut.keys.iter().map(|key| (*key, shortcut.id)));
        }
    }
    for shortcut in SHORTCUTS {
        if let Some(keys) = overrides.get(shortcut.id) {
            map.extend(keys.iter().map(|key| (key.as_str(), shortcut.id)));
        }
    }
    map
}

pub fn shortcut_using(
    combo: &str,
    overrides: &ShortcutOverrides,
    except: Option<&str>,
) -> Option<&'static str> {
    build_keymap(overrides)
        .get(combo)
        .copied()
        .filter(|id| Some(*id) != except)
}

pub fn is_fixed_combo(combo: &str) -> bool {
    combo.strip_prefix("Ctrl+").is_some_and(|rest| {
        matches!(
            rest.strip_prefix("Alt+").unwrap_or(rest).as_bytes(),
            [b'1'..=b'9']
        )
    })
}

pub struct KeyEvent<'a> {
    pub key: &'a str,
    pub code: &'a str,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

pub fn combo_from_key(event: &KeyEvent<'_>, mac: bool) -> Option<String> {
    let ctrl = if mac {
        event.meta || (event.ctrl && event.key == "Tab")
    } else {
        event.ctrl
    };
    let key = key_name(event.key, event.code, event.shift)?;
    Some(
        [
            ctrl.then_some("Ctrl"),
            event.alt.then_some("Alt"),
            event.shift.then_some("Shift"),
            Some(key.as_str()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("+"),
    )
}

fn key_name(key: &str, code: &str, shift: bool) -> Option<String> {
    if matches!(
        key,
        "Control" | "Shift" | "Alt" | "Meta" | "AltGraph" | "CapsLock" | "OS"
    ) {
        return None;
    }
    if matches!(key.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z']) {
        return Some(key.to_ascii_uppercase());
    }
    if function_key(key) || NAMED_KEYS.contains(&key) {
        return Some(key.into());
    }
    let name = match key {
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        " " => "Space",
        "+" => "Plus",
        "Esc" => "Escape",
        "Del" => "Delete",
        _ => "",
    };
    if !name.is_empty() {
        return Some(name.into());
    }
    let digit = code
        .strip_prefix("Digit")
        .or_else(|| code.strip_prefix("Numpad"));
    if let Some(digit) = digit.filter(|digit| matches!(digit.as_bytes(), [b'0'..=b'9'])) {
        return Some(digit.into());
    }
    if !shift && PUNCTUATION.contains(&key) {
        return Some(key.into());
    }
    let name = match code {
        "Period" => ".",
        "Comma" => ",",
        "Minus" | "NumpadSubtract" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Slash" => "/",
        "Semicolon" => ";",
        "Quote" => "'",
        "Backquote" => "`",
        "Backslash" => "\\",
        "NumpadAdd" => "Plus",
        _ => code
            .strip_prefix("Key")
            .filter(|suffix| matches!(suffix.as_bytes(), [b'A'..=b'Z']))?,
    };
    Some(name.into())
}

pub fn combo_label(combo: &str, mac: bool) -> String {
    combo
        .split('+')
        .map(|part| match part {
            "Left" => "←",
            "Right" => "→",
            "Up" => "↑",
            "Down" => "↓",
            "Plus" => "+",
            "Escape" => "Esc",
            "PageUp" => "PgUp",
            "PageDown" => "PgDn",
            "Ctrl" if mac => "⌘",
            "Alt" if mac => "⌥",
            "Shift" if mac => "⇧",
            _ => part,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn combo_accelerator(combo: &str) -> String {
    let mut parts = combo.split('+').peekable();
    let mut output = Vec::new();
    if parts.peek() == Some(&"Ctrl") {
        parts.next();
        output.push("CmdOrCtrl");
    }
    while let Some(part) = parts.next() {
        output.push(if part == "Escape" && parts.peek().is_none() {
            "Esc"
        } else {
            part
        });
    }
    output.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(id: &str) -> &'static ShortcutDef {
        SHORTCUTS.iter().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn combos_need_modifiers_in_order_and_a_named_key() {
        assert!(is_combo("Ctrl+T"));
        assert!(is_combo("Ctrl+Alt+Shift+F5"));
        assert!(is_combo("Shift+Escape"));
        assert!(is_combo("T"));
        // Modifiers must be in Ctrl, Alt, Shift order and the key must be named.
        assert!(!is_combo("Shift+Ctrl+T"));
        assert!(!is_combo("Ctrl+"));
        assert!(!is_combo("What+Tab"));
    }

    #[test]
    fn usable_combos_require_a_trigger_modifier_or_function_key() {
        assert!(is_usable_combo("Ctrl+T"));
        assert!(is_usable_combo("Alt+T"));
        assert!(is_usable_combo("Shift+Escape"));
        assert!(is_usable_combo("F5"));
        // A bare Shift combo with a normal key is not usable on its own.
        assert!(!is_usable_combo("Shift+T"));
    }

    #[test]
    fn fixed_combos_are_the_tab_and_workspace_switchers() {
        assert!(is_fixed_combo("Ctrl+1"));
        assert!(is_fixed_combo("Ctrl+Alt+8"));
        assert!(!is_fixed_combo("Ctrl+Shift+1"));
        assert!(!is_fixed_combo("Ctrl+10"));
    }

    #[test]
    fn overrides_must_name_real_shortcuts_with_usable_combos() {
        assert!(valid_overrides(&ShortcutOverrides::new()));
        let mut good = ShortcutOverrides::new();
        good.insert("new-tab".into(), vec!["Ctrl+N".into()]);
        assert!(valid_overrides(&good));
        let mut bad_id = ShortcutOverrides::new();
        bad_id.insert("nope".into(), vec!["Ctrl+N".into()]);
        assert!(!valid_overrides(&bad_id));
        let mut too_many = ShortcutOverrides::new();
        too_many.insert(
            "new-tab".into(),
            vec![
                "Ctrl+A".into(),
                "Ctrl+B".into(),
                "Ctrl+C".into(),
                "Ctrl+D".into(),
            ],
        );
        assert!(!valid_overrides(&too_many));
        let mut bad_key = ShortcutOverrides::new();
        bad_key.insert("new-tab".into(), vec!["Shift+T".into()]);
        assert!(!valid_overrides(&bad_key));
    }

    #[test]
    fn keymap_prefers_overrides_and_reports_conflicts() {
        let empty = ShortcutOverrides::new();
        assert_eq!(keys_for(def("new-tab"), &empty), ["Ctrl+T"]);
        let mut overrides = ShortcutOverrides::new();
        overrides.insert("new-tab".into(), vec!["Ctrl+N".into()]);
        assert_eq!(keys_for(def("new-tab"), &overrides), ["Ctrl+N"]);
        let map = build_keymap(&empty);
        assert_eq!(map.get("Ctrl+T").copied(), Some("new-tab"));
        // An override redirects the combo to its shortcut.
        let map = build_keymap(&overrides);
        assert_eq!(map.get("Ctrl+N").copied(), Some("new-tab"));
        assert_eq!(map.get("Ctrl+T"), None);
        assert_eq!(shortcut_using("Ctrl+N", &overrides, None), Some("new-tab"));
        assert_eq!(shortcut_using("Ctrl+N", &overrides, Some("new-tab")), None);
        // Two shortcuts bound to the same combo: the later override wins.
        let mut clash = ShortcutOverrides::new();
        clash.insert("new-tab".into(), vec!["Ctrl+N".into()]);
        clash.insert("close-tab".into(), vec!["Ctrl+N".into()]);
        let map = build_keymap(&clash);
        assert_eq!(map.get("Ctrl+N").copied(), Some("close-tab"));
    }

    #[test]
    fn palettes_map_to_shortcut_ids_or_none() {
        assert_eq!(palette_shortcut("find"), Some("find"));
        assert_eq!(palette_shortcut("fill-password"), Some("passwords"));
        assert_eq!(palette_shortcut("nope"), None);
    }

    #[test]
    fn keys_and_accelerators_round_trip_between_platform_labels() {
        let ctrl_t = KeyEvent {
            key: "t",
            code: "KeyT",
            ctrl: true,
            alt: false,
            shift: false,
            meta: false,
        };
        assert_eq!(combo_from_key(&ctrl_t, false).as_deref(), Some("Ctrl+T"));
        let shift_t = KeyEvent {
            key: "T",
            code: "KeyT",
            ctrl: true,
            alt: false,
            shift: true,
            meta: false,
        };
        assert_eq!(
            combo_from_key(&shift_t, false).as_deref(),
            Some("Ctrl+Shift+T")
        );
        let meta_t = KeyEvent {
            key: "t",
            code: "KeyT",
            ctrl: false,
            alt: false,
            shift: false,
            meta: true,
        };
        assert_eq!(combo_from_key(&meta_t, true).as_deref(), Some("Ctrl+T"));
        assert_eq!(combo_label("Ctrl+T", false), "Ctrl T");
        assert_eq!(combo_label("Ctrl+Shift+T", false), "Ctrl Shift T");
        assert_eq!(combo_label("Ctrl+T", true), "⌘ T");
        assert_eq!(combo_label("Shift+Escape", false), "Shift Esc");
        assert_eq!(combo_accelerator("Ctrl+T"), "CmdOrCtrl+T");
        assert_eq!(combo_accelerator("Ctrl+Shift+T"), "CmdOrCtrl+Shift+T");
        assert_eq!(combo_accelerator("Alt+T"), "Alt+T");
    }
}

/// Resolve the original keymap, including fixed positional keys and modified
/// function-key fallback. Recording suppression applies before either route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutMatch {
    Tab(usize),
    Workspace(usize),
    Action(&'static str),
}

pub fn resolve_shortcut(
    combo: &str,
    overrides: &ShortcutOverrides,
    recording: bool,
    installed_app: bool,
) -> Option<ShortcutMatch> {
    if recording {
        return None;
    }
    if !installed_app && is_fixed_combo(combo) {
        let place = usize::from(*combo.as_bytes().last()? - b'1');
        return Some(if combo.starts_with("Ctrl+Alt+") {
            ShortcutMatch::Workspace(place)
        } else {
            ShortcutMatch::Tab(place)
        });
    }
    let map = build_keymap(overrides);
    let id = map.get(combo).copied().or_else(|| {
        let key = combo.rsplit('+').next()?;
        function_key(key).then(|| map.get(key).copied()).flatten()
    })?;
    if installed_app
        && !SHORTCUTS
            .iter()
            .any(|shortcut| shortcut.id == id && shortcut.installed_app)
    {
        return None;
    }
    Some(ShortcutMatch::Action(id))
}

/// Frozen most-recent order during a held Ctrl-Tab sequence; activations in
/// the sequence must not reorder it. Release (or a non-cycle activation) ends it.
#[derive(Default)]
pub struct RecentCycle {
    order: Vec<u64>,
}

impl RecentCycle {
    pub fn step(&mut self, recent: &[u64], current: u64, step: i32) -> Option<u64> {
        if self.order.is_empty() {
            self.order = recent.to_vec();
        }
        self.order.retain(|id| recent.contains(id));
        if self.order.is_empty() {
            return None;
        }
        let index = self
            .order
            .iter()
            .position(|id| *id == current)
            .unwrap_or_default();
        Some(
            self.order
                [(index as i64 + i64::from(step)).rem_euclid(self.order.len() as i64) as usize],
        )
    }

    pub fn end(&mut self) {
        self.order.clear();
    }
}

/// Edit one definition from the trusted Settings page. `None` restores its
/// defaults; an empty list disables it. Imports retain their original broader
/// validation policy, while interactive edits explain conflicts rather than
/// silently stealing a binding from another action.
pub fn edit_override(
    overrides: &mut ShortcutOverrides,
    id: &str,
    keys: Option<Vec<String>>,
) -> Result<bool, String> {
    if !SHORTCUTS.iter().any(|definition| definition.id == id) {
        return Err("Unknown shortcut.".into());
    }
    let Some(keys) = keys else {
        return Ok(overrides.remove(id).is_some());
    };
    if keys.len() > MAX_KEYS_PER_SHORTCUT || keys.iter().any(|key| !is_usable_combo(key)) {
        return Err("Use Ctrl, Alt or a function key with this shortcut.".into());
    }
    for key in &keys {
        if is_fixed_combo(key) {
            return Err("This key is reserved for a tab or workspace position.".into());
        }
        if let Some(other) = shortcut_using(key, overrides, Some(id)) {
            let label = SHORTCUTS
                .iter()
                .find(|definition| definition.id == other)
                .unwrap()
                .label;
            return Err(format!(
                "Already used by {label}. Change or disable that shortcut first."
            ));
        }
    }
    if overrides.get(id) == Some(&keys) {
        return Ok(false);
    }
    overrides.insert(id.into(), keys);
    Ok(true)
}

/// Only the browser-owned settings document can suspend native accelerators.
/// Recording lives in a same-document URL marker, never in profile state.
pub fn recording_address(address: &str) -> bool {
    url::Url::parse(address).is_ok_and(|url| {
        url.scheme() == "sc"
            && url.host_str() == Some("settings")
            && url.path() == "/"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url
                .fragment()
                .and_then(|fragment| fragment.strip_prefix("keyboard/record/"))
                .is_some_and(|id| SHORTCUTS.iter().any(|definition| definition.id == id))
    })
}
