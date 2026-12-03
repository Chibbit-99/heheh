use scterra::mac_update_policy::{BundleAccess, UpdateFile, can_replace_app, zip_for_arch};

const INSTALLED: &str = "/Applications/scTerra.app";
const WRITABLE: BundleAccess = BundleAccess {
    bundle_writable: true,
    parent_writable: true,
};

#[test]
fn picks_first_exact_architecture_zip_without_parsing_metadata() {
    let files = [
        UpdateFile {
            url: "scTerra-1.0.0-arm64-mac.dmg",
            sha512: "image",
            size: None,
        },
        UpdateFile {
            url: "scTerra-1.0.0-arm64-mac.zip?download=1",
            sha512: "query",
            size: None,
        },
        UpdateFile {
            url: "scTerra-1.0.0-arm64-mac.zip",
            sha512: "arm-first",
            size: Some(12),
        },
        UpdateFile {
            url: "scTerra-1.0.0-x64-mac.zip",
            sha512: "intel",
            size: Some(13),
        },
        UpdateFile {
            url: "scTerra-1.0.1-arm64-mac.zip",
            sha512: "arm-later",
            size: Some(14),
        },
    ];
    assert_eq!(zip_for_arch(&files, "arm64"), Some(&files[2]));
    assert_eq!(zip_for_arch(&files, "x64"), Some(&files[3]));
    assert_eq!(zip_for_arch(&files[..2], "arm64"), None);
    assert_eq!(zip_for_arch(&files, "ARM64"), None);
}

#[test]
fn refuses_mounted_translocated_or_non_bundle_paths() {
    for path in [
        "/Volumes/scTerra/scTerra.app",
        "/private/var/folders/x/AppTranslocation/y/d/scTerra.app",
        "/Applications/scTerra",
        "/Applications/scTerra.App",
        "/Applications/scTerra.app/",
    ] {
        assert!(!can_replace_app(path, "1.0.0", None, WRITABLE), "{path}");
    }
    assert!(can_replace_app(INSTALLED, "1.0.0", None, WRITABLE));
    assert!(can_replace_app(
        "/VolumesElse/scTerra.app",
        "1.0.0",
        None,
        WRITABLE
    ));
}

#[test]
fn requires_write_access_for_both_bundle_and_parent() {
    for bundle_writable in [false, true] {
        for parent_writable in [false, true] {
            let access = BundleAccess {
                bundle_writable,
                parent_writable,
            };
            assert_eq!(
                can_replace_app(INSTALLED, "1.0.0", None, access),
                bundle_writable && parent_writable
            );
        }
    }
}

#[test]
fn a_trimmed_failure_marker_suppresses_only_that_exact_version() {
    assert!(!can_replace_app(
        INSTALLED,
        "1.0.0",
        Some("1.0.0"),
        WRITABLE
    ));
    assert!(!can_replace_app(
        INSTALLED,
        "1.0.0",
        Some("\u{feff}\t1.0.0\r\n\u{a0}"),
        WRITABLE
    ));
    assert!(can_replace_app(INSTALLED, "1.0.1", Some("1.0.0"), WRITABLE));
    assert!(can_replace_app(
        INSTALLED,
        "1.0.0",
        Some("1.0.0\n1.0.1"),
        WRITABLE
    ));
    assert!(can_replace_app(
        INSTALLED,
        "1.0.0",
        Some("\u{85}1.0.0"),
        WRITABLE
    ));
}
