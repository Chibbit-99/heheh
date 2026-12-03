//! Inert Apple bundle eligibility and release-metadata selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UpdateFile<'a> {
    pub url: &'a str,
    pub sha512: &'a str,
    pub size: Option<u64>,
}

/// Match the first metadata entry ending with the original architecture-specific
/// ZIP suffix. This does not validate the URL or establish artifact trust.
pub fn zip_for_arch<'files, 'meta>(
    files: &'files [UpdateFile<'meta>],
    arch: &str,
) -> Option<&'files UpdateFile<'meta>> {
    let suffix = format!("-{arch}-mac.zip");
    files.iter().find(|file| file.url.ends_with(&suffix))
}

/// Results supplied by the caller for the bundle and its containing folder.
/// The policy neither probes the filesystem nor modifies either path.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BundleAccess {
    pub bundle_writable: bool,
    pub parent_writable: bool,
}

fn js_trim_space(ch: char) -> bool {
    matches!(
        ch,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// Follow the original string-based eligibility checks. A missing or
/// unreadable failure marker is supplied as None.
pub fn can_replace_app(
    bundle: &str,
    current_version: &str,
    failed_marker: Option<&str>,
    access: BundleAccess,
) -> bool {
    bundle.ends_with(".app")
        && !bundle.starts_with("/Volumes/")
        && !bundle.contains("/AppTranslocation/")
        && failed_marker.is_none_or(|marker| marker.trim_matches(js_trim_space) != current_version)
        && access.bundle_writable
        && access.parent_writable
}
