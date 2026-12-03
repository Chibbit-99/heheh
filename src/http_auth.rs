//! Local HTTP authentication prompt metadata. No credentials or callbacks are stored.
use std::{collections::VecDeque, net::Ipv6Addr};
use url::{Host, Url};

pub const MAX_PENDING_PROMPTS: usize = 64;
const MAX_ADDRESS_BYTES: usize = 16 * 1024;
const MAX_REALM_CHARS: usize = 256;

/// Pair a browser-owned view identity with its optional tab. View identity
/// must change on recycle; renderer input is never proof of the active view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Context {
    pub view_id: u64,
    pub tab_id: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestId(pub u64);

pub struct Proxy<'a> {
    pub host: &'a str,
    pub port: u16,
}

/// Display as plain text only. The request URL and user information are never retained.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthPrompt {
    pub request_id: RequestId,
    pub host: String,
    pub realm: String,
    pub insecure: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueError {
    InvalidAddress,
    Full,
    ExhaustedIds,
}

struct Pending {
    context: Context,
    prompt: AuthPrompt,
}

pub struct AuthQueue {
    pending: VecDeque<Pending>,
    next_request: u64,
}

impl Default for AuthQueue {
    fn default() -> Self {
        Self {
            pending: VecDeque::new(),
            next_request: 1,
        }
    }
}

fn plain_realm(realm: &str) -> String {
    realm
        .chars()
        .take(MAX_REALM_CHARS * 4)
        .filter(|c| {
            !c.is_control() && !matches!(*c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        })
        .take(MAX_REALM_CHARS)
        .collect()
}

fn display_target(request_url: &str, proxy: Option<Proxy<'_>>) -> Option<(String, bool)> {
    if request_url.len() > MAX_ADDRESS_BYTES {
        return None;
    }
    let address = Url::parse(request_url).ok()?;
    if !matches!(address.scheme(), "http" | "https")
        || !address.username().is_empty()
        || address.password().is_some()
    {
        return None;
    }
    let host = address.host()?;
    if let Some(proxy) = proxy {
        if proxy.host.len() > 253 || proxy.host.trim() != proxy.host {
            return None;
        }
        let host = proxy
            .host
            .parse::<Ipv6Addr>()
            .ok()
            .map(Host::Ipv6)
            .or_else(|| Host::parse(proxy.host).ok())?;
        return Some((format!("Proxy {host}:{}", proxy.port), false));
    }
    let authority = match address.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };
    Some((authority, address.scheme() == "http"))
}

impl AuthQueue {
    pub fn enqueue(
        &mut self,
        context: Context,
        request_url: &str,
        proxy: Option<Proxy<'_>>,
        realm: &str,
    ) -> Result<RequestId, QueueError> {
        if self.pending.len() >= MAX_PENDING_PROMPTS {
            return Err(QueueError::Full);
        }
        let (host, insecure) =
            display_target(request_url, proxy).ok_or(QueueError::InvalidAddress)?;
        let request_id = RequestId(self.next_request);
        self.next_request = self
            .next_request
            .checked_add(1)
            .ok_or(QueueError::ExhaustedIds)?;
        let prompt = AuthPrompt {
            request_id,
            host,
            realm: plain_realm(realm),
            insecure,
        };
        self.pending.push_back(Pending { context, prompt });
        Ok(request_id)
    }

    pub fn visible(&self, active: Option<Context>) -> Option<&AuthPrompt> {
        let active = active?;
        self.pending
            .iter()
            .find(|item| item.context == active)
            .map(|item| &item.prompt)
    }

    /// Consume only the currently displayed request, once. This does not
    /// authorize or answer any browser challenge.
    pub fn dismiss_visible(&mut self, active: Option<Context>, request_id: RequestId) -> bool {
        let Some(index) = self
            .pending
            .iter()
            .position(|item| Some(item.context) == active)
        else {
            return false;
        };
        if self.pending[index].prompt.request_id != request_id {
            return false;
        }
        self.pending.remove(index).is_some()
    }

    /// Call when its view navigates or is destroyed. Return removed IDs to
    /// the caller so separate browser-owned state can be discarded.
    pub fn abandon_context(&mut self, context: Context) -> Vec<RequestId> {
        let mut removed = Vec::new();
        self.pending.retain(|item| {
            if item.context == context {
                removed.push(item.prompt.request_id);
                false
            } else {
                true
            }
        });
        removed
    }
}
