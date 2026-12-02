use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn forced_name(self) -> Option<&'static str> {
        match self {
            Self::System => None,
            Self::Light => Some("light"),
            Self::Dark => Some("dark"),
        }
    }

    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

pub struct NativeTheme {
    pub background: u32,
    pub foreground: u32,
}

pub const LIGHT: NativeTheme = NativeTheme {
    background: 0xfff9f9f9,
    foreground: 0xff111111,
};
pub const DARK: NativeTheme = NativeTheme {
    background: 0xff171717,
    foreground: 0xfff2f2f2,
};
