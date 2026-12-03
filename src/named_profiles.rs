//! Pure named-profile selection, storage paths and relaunch arguments.
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

pub const DEFAULT_PROFILE: &str = "Default";
const FLAG: &str = "--profile=";

/// Names that the launcher accepts as a single profile-directory component.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProfileName(String);

impl Default for ProfileName {
    fn default() -> Self {
        Self(DEFAULT_PROFILE.into())
    }
}

impl ProfileName {
    pub fn new(name: &str) -> Option<Self> {
        ((1..=40).contains(&name.len())
            && name
                .bytes()
                .all(|c| matches!(c, b'_' | b' ' | b'-') || c.is_ascii_alphanumeric()))
        .then(|| Self(name.into()))
    }

    /// Only the first profile flag is honored, even if its name is invalid.
    pub fn from_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Self {
        args.into_iter()
            .find_map(|arg| arg.strip_prefix(FLAG))
            .and_then(Self::new)
            .unwrap_or_default()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Leave the default profile in the original directory. This is path
    /// selection only; the caller must handle directory creation and I/O.
    pub fn storage_path(&self, base: &Path) -> PathBuf {
        if self.0 == DEFAULT_PROFILE {
            base.to_path_buf()
        } else {
            base.join("profiles").join(&self.0)
        }
    }

    /// Optional development entry point first, then a named-profile argument.
    /// These are process arguments, not a shell command or a shell-escaped string.
    pub fn relaunch_args(&self, dev_entry: Option<&Path>) -> Vec<OsString> {
        let mut args = Vec::new();
        if let Some(path) = dev_entry {
            args.push(path.as_os_str().to_owned());
        }
        if self.0 != DEFAULT_PROFILE {
            args.push(format!("{FLAG}{}", self.0).into());
        }
        args
    }

    /// Match the original list ordering. The caller supplies names of
    /// directories only; this helper never enumerates the filesystem.
    pub fn list<'a>(&self, directory_names: impl IntoIterator<Item = &'a str>) -> ProfileList {
        let mut names = vec![DEFAULT_PROFILE.to_owned()];
        names.extend(directory_names.into_iter().map(str::to_owned));
        names[1..].sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        ProfileList {
            current: self.clone(),
            names,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct ProfileList {
    pub current: ProfileName,
    pub names: Vec<String>,
}
