use scterra::self_launch::{self_env, self_launcher};
use std::{
    ffi::{OsStr, OsString},
    path::Path,
};

fn pair(key: &str, value: &str) -> (OsString, OsString) {
    (key.into(), value.into())
}

#[test]
fn preserves_path_and_overrides_but_omits_inherited_desktop_name() {
    let env = self_env(
        [
            pair("CHROME_DESKTOP", "scterra.desktop"),
            pair("PATH", "/usr/bin"),
        ],
        [pair("EXTRA", "1")],
    );
    assert_eq!(env.get(OsStr::new("CHROME_DESKTOP")), None);
    assert_eq!(env[OsStr::new("PATH")], "/usr/bin");
    assert_eq!(env[OsStr::new("EXTRA")], "1");

    let explicit = self_env(
        [pair("CHROME_DESKTOP", "old.desktop"), pair("EXTRA", "old")],
        [
            pair("CHROME_DESKTOP", "selected.desktop"),
            pair("EXTRA", "new"),
        ],
    );
    assert_eq!(explicit[OsStr::new("CHROME_DESKTOP")], "selected.desktop");
    assert_eq!(explicit[OsStr::new("EXTRA")], "new");
}

#[test]
fn picks_appimage_or_existing_linux_wrapper_and_otherwise_uses_binary() {
    let bin = Path::new("/opt/scTerra/scterra-bin");
    let wrapper = Path::new("/opt/scTerra/scterra");
    let image = Path::new("/home/me/scTerra.AppImage");
    assert_eq!(
        self_launcher(bin, Some(image), true, |_| panic!("AppImage wins")),
        image
    );
    assert_eq!(
        self_launcher(bin, None, true, |path| path == wrapper),
        wrapper
    );
    assert_eq!(self_launcher(bin, None, true, |_| false), bin);
    assert_eq!(
        self_launcher(wrapper, None, true, |_| panic!("not a -bin executable")),
        wrapper
    );
    assert_eq!(
        self_launcher(bin, None, false, |_| panic!("Linux-specific wrapper")),
        bin
    );
    assert_eq!(
        self_launcher(bin, Some(Path::new("")), true, |path| path == wrapper),
        wrapper
    );
}

#[cfg(unix)]
#[test]
fn preserves_non_utf8_native_paths() {
    use std::os::unix::ffi::OsStrExt;
    let bin = Path::new(OsStr::from_bytes(b"/root/\xff/scterra-bin"));
    let wrapper = Path::new(OsStr::from_bytes(b"/root/\xff/scterra"));
    assert_eq!(
        self_launcher(bin, None, true, |path| path == wrapper),
        wrapper
    );
}
