use scterra::named_profiles::{DEFAULT_PROFILE, ProfileName};
use std::{ffi::OsString, path::Path};

#[test]
fn uses_default_for_missing_empty_or_invalid_first_profile_flag() {
    for args in [
        vec![],
        vec!["--profile", "Research"],
        vec!["--profile=", "--profile=Research"],
        vec!["--profile=../outside", "--profile=Research"],
        vec!["other=--profile=Research"],
    ] {
        assert_eq!(ProfileName::from_args(args).as_str(), DEFAULT_PROFILE);
    }

    let selected = ProfileName::from_args(["scterra", "--profile=Work - 2_", "--profile=Personal"]);
    assert_eq!(selected.as_str(), "Work - 2_");
}

#[test]
fn only_accepts_original_ascii_name_characters_and_length() {
    for good in ["-", "_", " ", "Work - 2_", "Profile42"] {
        assert!(ProfileName::new(good).is_some(), "{good:?}");
    }
    assert!(ProfileName::new(&"a".repeat(40)).is_some());
    assert!(ProfileName::new(&"a".repeat(41)).is_none());
    for bad in [
        "", ".", "..", "../work", "a/b", "a\\b", "/abs", "C:drive", "name\n", "name\t", "é",
        "foo;bar", "a\0b",
    ] {
        assert!(ProfileName::new(bad).is_none(), "{bad:?}");
    }
}

#[test]
fn keeps_the_default_path_and_builds_args_without_shell_quoting() {
    let base = Path::new("user-data");
    let dev = Path::new("app checkout");
    let default = ProfileName::default();
    assert_eq!(default.storage_path(base), base);
    assert_eq!(default.relaunch_args(None), Vec::<OsString>::new());
    assert_eq!(
        default.relaunch_args(Some(dev)),
        [dev.as_os_str().to_owned()]
    );
    let named = ProfileName::new("My Work - 1").unwrap();
    assert_eq!(
        named.storage_path(base),
        base.join("profiles").join("My Work - 1")
    );
    assert_eq!(
        named.relaunch_args(None),
        [OsString::from("--profile=My Work - 1")]
    );
    assert_eq!(
        named.relaunch_args(Some(dev)),
        [
            dev.as_os_str().to_owned(),
            OsString::from("--profile=My Work - 1")
        ]
    );
}

#[test]
fn lists_default_first_and_sorts_directory_names_like_javascript() {
    let selected = ProfileName::new("Work").unwrap();
    let list = selected.list(["Work", "\u{e000}", "alpha", "Zed", "😀"]);
    assert_eq!(list.current, selected);
    assert_eq!(
        list.names,
        ["Default", "Work", "Zed", "alpha", "😀", "\u{e000}"]
    );
    assert_eq!(selected.list([]).names, ["Default"]);
}
