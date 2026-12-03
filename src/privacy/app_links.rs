use crate::navigation::app_scheme;

use super::permissions::{PermissionStore, web_origin};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppLinkPrompt {
    pub address: String,
    pub scheme: String,
    pub app_name: String,
    pub host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppLinkRequest {
    Ignored,
    Unavailable(String),
    Open(String),
    Prompt(AppLinkPrompt),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLinkChoice {
    Open,
    Always,
    Cancel,
}

struct Pending {
    prompt: AppLinkPrompt,
    origin: Option<String>,
    tab: Option<u64>,
}

#[derive(Default)]
pub struct AppLinks {
    pending: Option<Pending>,
}

impl AppLinks {
    pub fn request(
        &mut self,
        store: &PermissionStore,
        address: &str,
        requester: Option<&str>,
        tab: Option<u64>,
        active: Option<u64>,
        installed_app: impl FnOnce(&str) -> Option<String>,
    ) -> AppLinkRequest {
        let Some(scheme) = app_scheme(address) else {
            return AppLinkRequest::Ignored;
        };
        if tab.is_some() && tab != active {
            return AppLinkRequest::Ignored;
        }
        let Some(app_name) = installed_app(address).filter(|name| !name.is_empty()) else {
            return if tab.is_none() {
                AppLinkRequest::Unavailable(format!("No app here opens {scheme}: links"))
            } else {
                AppLinkRequest::Ignored
            };
        };
        let origin = requester.and_then(web_origin);
        if origin
            .as_ref()
            .is_some_and(|origin| store.get(origin, &format!("app:{scheme}")) == Some(true))
        {
            return AppLinkRequest::Open(address.into());
        }
        let prompt = AppLinkPrompt {
            address: address.into(),
            scheme,
            app_name,
            host: origin
                .as_ref()
                .and_then(|origin| origin.split_once("://").map(|pair| pair.1.into())),
        };
        self.pending = Some(Pending {
            prompt: prompt.clone(),
            origin,
            tab,
        });
        AppLinkRequest::Prompt(prompt)
    }

    pub fn answer(&mut self, store: &mut PermissionStore, choice: AppLinkChoice) -> Option<String> {
        let request = self.pending.take()?;
        if choice == AppLinkChoice::Cancel {
            return None;
        }
        if choice == AppLinkChoice::Always
            && let Some(origin) = request.origin
        {
            store.set(&origin, &format!("app:{}", request.prompt.scheme), true);
        }
        Some(request.prompt.address)
    }

    pub fn dismiss(&mut self) {
        self.pending = None;
    }

    pub fn active_changed(&mut self, active: Option<u64>) {
        if self
            .pending
            .as_ref()
            .is_some_and(|request| request.tab.is_some() && request.tab != active)
        {
            self.dismiss();
        }
    }

    pub fn navigated(&mut self, tab: u64, address: &str) {
        if self.pending.as_ref().is_some_and(|request| {
            request.tab == Some(tab) && web_origin(address) != request.origin
        }) {
            self.dismiss();
        }
    }

    pub fn closed(&mut self, tab: u64) {
        if self
            .pending
            .as_ref()
            .is_some_and(|request| request.tab == Some(tab))
        {
            self.dismiss();
        }
    }
}
