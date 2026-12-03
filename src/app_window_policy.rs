//! Inert controls for an installed site's compact browser window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TabSnapshot<'a> {
    pub id: u64,
    pub title: &'a str,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    Back,
    Forward,
    Reload,
    Stop,
    OpenInBrowser,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ControlView {
    pub control: Control,
    pub label: &'static str,
    pub shortcut: Option<&'static str>,
    pub enabled: bool,
}

impl Control {
    fn available(self, tab: Option<TabSnapshot<'_>>) -> bool {
        match self {
            Self::Back => tab.is_some_and(|tab| tab.can_go_back),
            Self::Forward => tab.is_some_and(|tab| tab.can_go_forward),
            Self::Reload => tab.is_some_and(|tab| !tab.is_loading),
            Self::Stop => tab.is_some_and(|tab| tab.is_loading),
            Self::OpenInBrowser => true,
        }
    }

    fn view(self, tab: Option<TabSnapshot<'_>>) -> ControlView {
        let (label, shortcut) = match self {
            Self::Back => ("Back", Some("Alt ←")),
            Self::Forward => ("Forward", Some("Alt →")),
            Self::Reload => ("Reload", Some("Ctrl R")),
            Self::Stop => ("Stop", None),
            Self::OpenInBrowser => ("Open in scTerra", None),
        };
        ControlView {
            control: self,
            label,
            shortcut,
            enabled: self.available(tab),
        }
    }
}

/// Selection only. The caller owns any actual browser action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Intent {
    Back(u64),
    Forward(u64),
    Reload(u64),
    Stop(u64),
    OpenInBrowser,
}

#[derive(Debug, Eq, PartialEq)]
pub struct AppWindowBar<'a> {
    tab_id: Option<u64>,
    title: Option<&'a str>,
    controls: [ControlView; 4],
}

impl<'a> AppWindowBar<'a> {
    pub fn new(tab: Option<TabSnapshot<'a>>) -> Self {
        let load_control = if tab.is_some_and(|tab| tab.is_loading) {
            Control::Stop
        } else {
            Control::Reload
        };
        Self {
            tab_id: tab.map(|tab| tab.id),
            title: tab.map(|tab| tab.title),
            controls: [
                Control::Back,
                Control::Forward,
                load_control,
                Control::OpenInBrowser,
            ]
            .map(|control| control.view(tab)),
        }
    }

    pub fn title(&self) -> Option<&'a str> {
        self.title
    }

    pub fn controls(&self) -> &[ControlView; 4] {
        &self.controls
    }

    /// Return the intent only when a rendered control is still available.
    /// The fresh snapshot must be for the same installed site's window.
    pub fn select(&self, control: Control, current: Option<TabSnapshot<'_>>) -> Option<Intent> {
        if !self
            .controls
            .iter()
            .any(|item| item.control == control && item.enabled)
        {
            return None;
        }
        if control == Control::OpenInBrowser {
            return Some(Intent::OpenInBrowser);
        }
        let tab = current?;
        if self.tab_id != Some(tab.id) || !control.available(Some(tab)) {
            return None;
        }
        match control {
            Control::Back => Some(Intent::Back(tab.id)),
            Control::Forward => Some(Intent::Forward(tab.id)),
            Control::Reload => Some(Intent::Reload(tab.id)),
            Control::Stop => Some(Intent::Stop(tab.id)),
            Control::OpenInBrowser => Some(Intent::OpenInBrowser),
        }
    }
}
