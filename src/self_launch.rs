//! Pure local relaunch selection; spawning and OS lifecycle hooks belong to the caller.
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

/// Preserve inherited variables except CHROME_DESKTOP, then apply explicit overrides.
/// Inputs come from the caller so this never reads or mutates the live environment.
pub fn self_env(
    inherited: impl IntoIterator<Item = (OsString, OsString)>,
    overrides: impl IntoIterator<Item = (OsString, OsString)>,
) -> BTreeMap<OsString, OsString> {
    inherited
        .into_iter()
        .filter(|(key, _)| key.as_os_str() != OsStr::new("CHROME_DESKTOP"))
        .chain(overrides)
        .collect()
}

#[cfg(unix)]
fn strip_bin_suffix(path: &Path) -> Option<&Path> {
    use std::os::unix::ffi::OsStrExt;
    let without_suffix = path.as_os_str().as_bytes().strip_suffix(b"-bin")?;
    Some(Path::new(OsStr::from_bytes(without_suffix)))
}

#[cfg(not(unix))]
fn strip_bin_suffix(path: &Path) -> Option<&Path> {
    path.to_str()?.strip_suffix("-bin").map(Path::new)
}

/// AppImage first, then an existing sibling Linux launcher, otherwise the executable.
/// The caller supplies the filesystem lookup; this function never launches anything.
pub fn self_launcher(
    executable: &Path,
    app_image: Option<&Path>,
    is_linux: bool,
    exists: impl FnOnce(&Path) -> bool,
) -> PathBuf {
    if let Some(path) = app_image.filter(|path| !path.as_os_str().is_empty()) {
        return path.to_path_buf();
    }
    if is_linux
        && let Some(path) = strip_bin_suffix(executable)
        && exists(path)
    {
        return path.to_path_buf();
    }
    executable.to_path_buf()
}
