//! Shared shortcut definitions drive native accelerators, rather than a second
//! hard-coded list that silently ignores disabled or reassigned bindings.
use super::*;
use cef::*;
use scterra::tab_tools::shortcuts::{self, ShortcutMatch};

pub(super) fn install(window: &BrowserWindow) {
    let (native, profile) = {
        let state = window.borrow();
        (state.window.clone(), state.profile.clone())
    };
    let Some(native) = native else { return };
    let overrides = profile
        .lock()
        .map(|profile| profile.data.settings.shortcut_overrides.clone())
        .unwrap_or_default();
    let signature = (overrides.clone(), permission_actions::current_id(window));
    if window.borrow().shortcut_signature.as_ref() == Some(&signature) {
        return;
    }
    let mut combos: Vec<String> = shortcuts::build_keymap(&overrides)
        .keys()
        .map(|key| (*key).to_owned())
        .collect();
    // Modified function keys fall back to their unmodified binding.
    for key in 1..=24 {
        for modifiers in [
            "",
            "Ctrl+",
            "Shift+",
            "Alt+",
            "Ctrl+Shift+",
            "Ctrl+Alt+",
            "Alt+Shift+",
            "Ctrl+Alt+Shift+",
        ] {
            combos.push(format!("{modifiers}F{key}"));
        }
    }
    for index in 1..=9 {
        combos.extend([format!("Ctrl+{index}"), format!("Ctrl+Alt+{index}")]);
    }
    combos.sort();
    combos.dedup();
    let mut bindings = Vec::new();
    for combo in combos {
        let Some(action) = shortcuts::resolve_shortcut(&combo, &overrides, false, false) else {
            continue;
        };
        let command = match action {
            ShortcutMatch::Tab(8) => Command::NumberTab(usize::MAX),
            ShortcutMatch::Tab(index) => Command::NumberTab(index),
            ShortcutMatch::Workspace(index) => Command::WorkspaceByIndex(index),
            ShortcutMatch::Action(action) => {
                let Some(command) = command(action) else {
                    continue;
                };
                command
            }
        };
        if let Some((key, shift, ctrl, alt)) = native_combo(&combo) {
            bindings.push((key, shift, ctrl, alt, command));
        }
    }
    // Native-only actions have distinct keys, never a key owned by an original action.
    for (combo, command) in [
        ("Ctrl+Shift+W", Command::CloseWindow),
        ("Ctrl+Alt+S", Command::SaveMhtml),
        ("Ctrl+Alt+H", Command::PickElement),
        ("Ctrl+Alt+J", Command::WatchElement),
    ] {
        if shortcuts::resolve_shortcut(combo, &overrides, false, false).is_none()
            && let Some((key, shift, ctrl, alt)) = native_combo(combo)
        {
            bindings.push((key, shift, ctrl, alt, command));
        }
    }
    if let Some(id) = permission_actions::current_id(window) {
        // Only while the prompt is visible. No hidden/background request can
        // consume a page key or receive an answer from a stale accelerator.
        for (combo, allow) in [("Alt+A", true), ("Alt+B", false)] {
            if shortcuts::resolve_shortcut(combo, &overrides, false, false).is_none()
                && let Some((key, shift, ctrl, alt)) = native_combo(combo)
            {
                bindings.push((key, shift, ctrl, alt, Command::PermissionAnswer(id, allow)));
            }
        }
    }
    native.remove_all_accelerators();
    let actions = bindings
        .iter()
        .map(|(_, _, _, _, command)| command.clone())
        .collect();
    {
        let mut state = window.borrow_mut();
        state.shortcut_actions = actions;
        state.shortcut_signature = Some(signature);
    }
    for (index, (key, shift, ctrl, alt, _)) in bindings.iter().enumerate() {
        native.set_accelerator(
            index as i32 + 1,
            *key,
            i32::from(*shift),
            i32::from(*ctrl),
            i32::from(*alt),
            1,
        );
    }
}

fn command(id: &str) -> Option<Command> {
    Some(match id {
        "new-tab" => Command::NewTab,
        "close-tab" => Command::CloseTab(None),
        "reopen-tab" => Command::Reopen,
        "next-tab" => Command::NextTab(1),
        "previous-tab" => Command::NextTab(-1),
        "search-tabs" => Command::SearchTabs,
        "new-window" => Command::NewWindow(false),
        "private-window" => Command::NewWindow(true),
        "fullscreen" => Command::Fullscreen,
        "quit" => Command::Quit,
        "reload" => Command::Reload(false),
        "hard-reload" => Command::Reload(true),
        "back" => Command::Back,
        "forward" => Command::Forward,
        "home" => Command::Home,
        "zoom-in" => Command::Zoom(Some(1.0)),
        "zoom-out" => Command::Zoom(Some(-1.0)),
        "zoom-reset" => Command::Zoom(None),
        "print" => Command::Print,
        "save-page" => Command::SaveHtml,
        "screenshot" => Command::Screenshot,
        "reader" => Command::ToggleReader,
        "view-source" => Command::ViewSource,
        "devtools" => Command::DevTools,
        "address-bar" => Command::FocusAddress,
        "find" => Command::StartFind,
        "palette" => Command::Menu,
        "open-file" => Command::OpenFile,
        "bookmark" => Command::Bookmark,
        "bookmark-all-tabs" => Command::BookmarkAllTabs,
        "bookmarks-bar" => Command::BookmarksBar,
        "bookmarks" => Command::Page("sc://bookmarks/"),
        "history" => Command::Page("sc://history/"),
        "downloads" => Command::Page("sc://downloads/"),
        "settings" => Command::Page("sc://settings/"),
        "clear-data" => Command::Page(clear_data::PAGE),
        _ => return None,
    })
}

fn native_combo(combo: &str) -> Option<(i32, bool, bool, bool)> {
    let key = combo.rsplit('+').next()?;
    let code = match key {
        "Tab" => 9,
        "Escape" => 27,
        "Space" => 32,
        "Enter" => 13,
        "Backspace" => 8,
        "Delete" => 46,
        "Insert" => 45,
        "Home" => 36,
        "End" => 35,
        "PageUp" => 33,
        "PageDown" => 34,
        "Left" => 37,
        "Up" => 38,
        "Right" => 39,
        "Down" => 40,
        ";" => 186,
        "=" => 187,
        "Plus" => 107,
        "," => 188,
        "-" => 189,
        "." => 190,
        "/" => 191,
        "`" => 192,
        "[" => 219,
        "\\" => 220,
        "]" => 221,
        "'" => 222,
        _ if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() => {
            i32::from(key.as_bytes()[0])
        }
        _ => {
            let number = key.strip_prefix('F')?.parse::<i32>().ok()?;
            if !(1..=24).contains(&number) {
                return None;
            }
            111 + number
        }
    };
    Some((
        code,
        combo.contains("Shift+"),
        combo.starts_with("Ctrl+"),
        combo.contains("Alt+"),
    ))
}

pub(super) fn released(id: WindowId, event: &KeyEvent) {
    if event.type_ == KeyEventType::KEYUP && event.windows_key_code == 17 {
        enqueue(id, Command::EndRecentCycle);
    }
}

pub(super) fn recording(window: &BrowserWindow) -> bool {
    browser(window)
        .and_then(|browser| browser.main_frame())
        .is_some_and(|frame| {
            shortcuts::recording_address(&CefString::from(&frame.url()).to_string())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bookmark_all_tabs_shortcut_dispatches_the_native_action() {
        assert!(matches!(
            command("bookmark-all-tabs"),
            Some(Command::BookmarkAllTabs)
        ));
    }

    #[test]
    fn native_keys_cover_all_default_combos_and_expected_virtual_codes() {
        for definition in shortcuts::SHORTCUTS {
            for key in definition.keys {
                assert!(native_combo(key).is_some(), "{key}");
            }
        }
        assert_eq!(
            native_combo("Ctrl+Shift+F12"),
            Some((123, true, true, false))
        );
        assert_eq!(native_combo("Ctrl+Alt+9"), Some((57, false, true, true)));
        assert_eq!(native_combo("Ctrl+Plus"), Some((107, false, true, false)));
        assert!(matches!(command("screenshot"), Some(Command::Screenshot)));
    }
}
