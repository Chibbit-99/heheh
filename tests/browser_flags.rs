use scterra::browser_flags::{StartupFlags, UnknownFlag, read_flags, set_flag, startup_flags};
use scterra::privacy::containers::BROWSER_FLAGS;

#[test]
fn filters_json_to_the_shared_catalog_without_reordering() {
    let mixed = r#"["aurora",null,"no-gpu",42,"unknown",true,["no-gpu"],"aurora","NO-GPU"]"#;
    assert_eq!(read_flags(mixed), ["aurora", "no-gpu", "aurora"]);
    let all: Vec<_> = BROWSER_FLAGS.iter().map(|flag| flag.id).collect();
    assert_eq!(read_flags(&serde_json::to_string(&all).unwrap()), all);
}

#[test]
fn treats_invalid_or_non_array_json_as_empty() {
    for input in [
        "",
        "[",
        "[]",
        r#""no-gpu""#,
        "true",
        "null",
        r#"{"no-gpu":true}"#,
    ] {
        assert!(read_flags(input).is_empty(), "{input}");
        assert_eq!(startup_flags(input), StartupFlags::default());
    }
    assert_eq!(set_flag("[", "no-gpu", true).unwrap(), r#"["no-gpu"]"#);
}

#[test]
fn toggles_only_known_ids_and_appends_the_enabled_flag_once() {
    let input = r#"["no-gpu","aurora","no-gpu","aurora","unknown","no-smooth-scrolling"]"#;
    assert_eq!(
        set_flag(input, "no-gpu", true).unwrap(),
        r#"["aurora","aurora","no-smooth-scrolling","no-gpu"]"#
    );
    assert_eq!(
        set_flag(input, "no-gpu", false).unwrap(),
        r#"["aurora","aurora","no-smooth-scrolling"]"#
    );
    assert_eq!(set_flag(input, "unknown", true), Err(UnknownFlag));
    assert_eq!(set_flag(input, "unknown", false), Err(UnknownFlag));
}

#[test]
fn only_maps_the_two_original_early_startup_effects() {
    assert_eq!(
        startup_flags(r#"["no-gpu","aurora","force-dark-pages"]"#),
        StartupFlags {
            disable_hardware_acceleration: true,
            disable_smooth_scrolling: false
        }
    );
    assert_eq!(
        startup_flags(r#"["no-smooth-scrolling"]"#),
        StartupFlags {
            disable_hardware_acceleration: false,
            disable_smooth_scrolling: true
        }
    );
    assert_eq!(
        startup_flags(r#"["no-smooth-scrolling","no-gpu"]"#),
        StartupFlags {
            disable_hardware_acceleration: true,
            disable_smooth_scrolling: true
        }
    );
    assert_eq!(
        startup_flags(r#"["force-dark-pages","aurora"]"#),
        StartupFlags::default()
    );
}
