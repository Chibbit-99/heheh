//! Profile-local storage for the custom new-tab background image.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::page_tools::newtab::{MAX_BACKGROUND_BYTES, image_type};

const BACKGROUND_FILE: &str = "newtab-background";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackgroundImage {
    pub bytes: Vec<u8>,
    pub mime_type: &'static str,
}

/// The selected picture is stored only inside this browser profile.
pub fn background_path(profile_dir: &Path) -> PathBuf {
    profile_dir.join(BACKGROUND_FILE)
}

/// Copies a chosen image into the profile after checking its size and format.
pub fn save_background(profile_dir: &Path, source: &Path) -> Result<(), String> {
    let metadata = fs::metadata(source).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_BACKGROUND_BYTES as u64 {
        return Err("That picture is over 25 MB.".into());
    }
    let bytes = fs::read(source).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_BACKGROUND_BYTES {
        return Err("That picture is over 25 MB.".into());
    }
    if image_type(&bytes).is_none() {
        return Err("Use a PNG, JPEG, WebP, GIF or AVIF picture.".into());
    }
    fs::write(background_path(profile_dir), bytes).map_err(|error| error.to_string())
}

/// Removes the custom picture. Missing files and other removal errors are ignored.
pub fn remove_background(profile_dir: &Path) {
    let _ = fs::remove_file(background_path(profile_dir));
}

/// Reads the private image for the internal new-tab page only.
pub fn read_background(profile_dir: &Path) -> Option<BackgroundImage> {
    let bytes = fs::read(background_path(profile_dir)).ok()?;
    let mime_type = image_type(&bytes)?;
    Some(BackgroundImage { bytes, mime_type })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn saves_reads_and_removes_a_profile_background() {
        let directory = tempfile::tempdir().unwrap();
        let profile = directory.path().join("profile");
        fs::create_dir_all(&profile).unwrap();
        let source = directory.path().join("chosen.png");
        let image = b"\x89PNG\r\n\x1a\nexample image bytes";
        fs::write(&source, image).unwrap();

        save_background(&profile, &source).unwrap();
        let saved = read_background(&profile).unwrap();
        assert_eq!(saved.bytes, image);
        assert_eq!(saved.mime_type, "image/png");

        remove_background(&profile);
        assert_eq!(read_background(&profile), None);
        remove_background(&profile);
    }

    #[test]
    fn rejects_oversized_and_unsupported_images() {
        let directory = tempfile::tempdir().unwrap();
        let profile = directory.path().join("profile");
        fs::create_dir_all(&profile).unwrap();

        let invalid = directory.path().join("not-image.txt");
        fs::write(&invalid, b"<svg></svg>").unwrap();
        assert!(
            save_background(&profile, &invalid)
                .unwrap_err()
                .contains("PNG")
        );

        let oversized = directory.path().join("oversized.png");
        let file = File::create(&oversized).unwrap();
        file.set_len(MAX_BACKGROUND_BYTES as u64 + 1).unwrap();
        assert_eq!(
            save_background(&profile, &oversized).unwrap_err(),
            "That picture is over 25 MB."
        );
    }

    #[test]
    fn returns_none_when_the_saved_file_is_missing_or_invalid() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(read_background(directory.path()), None);
        fs::write(background_path(directory.path()), b"not an image").unwrap();
        assert_eq!(read_background(directory.path()), None);
    }
}
