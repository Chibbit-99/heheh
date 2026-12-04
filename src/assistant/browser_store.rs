//! Persistent assistant settings; credential encryption is provided by the host.
use crate::assistant::{
    Protocol, ProviderConfig, ProviderSecret,
    shared::{
        AiState, AiStatus, ConfiguredProvider, DEFAULT_SKILLS, HOSTED_AI_URL, HOSTED_MODEL,
        HOSTED_NAME, HOSTED_PROVIDER_ID, ModelRef, ModelRole, ProviderUsage, Skill, estimate_cost,
    },
};
use crate::library::KeyValue;
use crate::memory::{MAX_MEMORY_NOTES, MemoryNote};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use url::Url;

const PROVIDERS: &str = "ai:providers";
const ROLES: &str = "ai:roles";
const USAGE: &str = "ai:usage";
const DISABLED: &str = "ai:disabled-hosts";
const SKILLS: &str = "ai:skills";
const MEMORY: &str = "ai:memory";

/// Secret implementations must use the platform's protected storage.
pub trait SecretStorage {
    fn read(&self, id: &str) -> Result<ProviderSecret, String>;
    fn write(&mut self, id: &str, secret: &ProviderSecret) -> Result<(), String>;
    fn remove(&mut self, id: &str) -> Result<(), String>;
    fn protected(&self) -> bool;
}

#[derive(Clone, Debug)]
pub struct ProviderInput {
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    pub base_url: String,
    pub models: Vec<String>,
    pub api_key: Option<String>,
    pub headers: Option<String>,
}

fn load<T: DeserializeOwned + Default>(kv: &KeyValue, key: &str) -> T {
    kv.get(key)
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}
fn save<T: Serialize>(kv: &mut KeyValue, key: &str, value: &T) {
    kv.set(
        key,
        serde_json::to_value(value).expect("assistant settings serialize"),
    );
}
fn parse_headers(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            let name = name.trim();
            (!name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
            .then(|| (name.to_owned(), value.trim().to_owned()))
        })
        .collect()
}

pub struct BrowserStore<'a, S> {
    kv: &'a mut KeyValue,
    secrets: &'a mut S,
    hosted_url: Option<String>,
}
impl<'a, S: SecretStorage> BrowserStore<'a, S> {
    pub fn new(kv: &'a mut KeyValue, secrets: &'a mut S, hosted_url: Option<String>) -> Self {
        Self {
            kv,
            secrets,
            hosted_url,
        }
    }
    pub fn default_hosted_url() -> Option<String> {
        Some(HOSTED_AI_URL.into())
    }
    pub fn providers(&self) -> Vec<ConfiguredProvider> {
        load(self.kv, PROVIDERS)
    }
    pub fn roles(&self) -> BTreeMap<ModelRole, ModelRef> {
        load(self.kv, ROLES)
    }
    pub fn disabled_hosts(&self) -> Vec<String> {
        load(self.kv, DISABLED)
    }
    pub fn memory(&self) -> Vec<MemoryNote> {
        load(self.kv, MEMORY)
    }
    pub fn add_memory(&mut self, id: String, text: &str, created_at: i64) -> Option<MemoryNote> {
        let text = text.trim();
        let mut notes = self.memory();
        if text.is_empty() || notes.len() >= MAX_MEMORY_NOTES {
            return None;
        }
        let note = MemoryNote {
            id,
            text: text.to_owned(),
            created_at,
        };
        notes.insert(0, note.clone());
        save(self.kv, MEMORY, &notes);
        Some(note)
    }
    pub fn update_memory(&mut self, id: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let mut notes = self.memory();
        for note in &mut notes {
            if note.id == id {
                note.text = text.to_owned();
            }
        }
        save(self.kv, MEMORY, &notes);
    }
    pub fn remove_memory(&mut self, id: &str) {
        let mut notes = self.memory();
        notes.retain(|note| note.id != id);
        save(self.kv, MEMORY, &notes);
    }
    pub fn skills(&self) -> Vec<Skill> {
        self.kv
            .get(SKILLS)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_else(|| {
                DEFAULT_SKILLS
                    .iter()
                    .map(|skill| skill.instantiate(skill.id.unwrap_or_default()))
                    .collect()
            })
    }
    pub fn state(&self) -> AiState {
        AiState {
            providers: self.providers(),
            roles: self.roles(),
            usage: load(self.kv, USAGE),
            disabled_hosts: self.disabled_hosts(),
            keys_protected: self.secrets.protected(),
            hosted_available: self.hosted_url.is_some(),
            skills: self.skills(),
        }
    }
    pub fn status(&self) -> AiStatus {
        let roles = self.roles();
        let reference = roles.get(&ModelRole::Chat);
        let providers = self.providers();
        let provider = reference.and_then(|r| providers.iter().find(|p| p.id == r.provider_id));
        AiStatus {
            ready: provider.is_some(),
            model: provider.map(|p| {
                if p.connection.hosted {
                    p.connection.name.clone()
                } else {
                    reference.unwrap().model.clone()
                }
            }),
            provider_name: provider.map(|p| p.connection.name.clone()),
            disabled_hosts: self.disabled_hosts(),
            hosted_available: self.hosted_url.is_some(),
            skills: self.skills(),
        }
    }
    pub fn save_provider(&mut self, input: ProviderInput) -> Result<(), String> {
        let url = Url::parse(&input.base_url)
            .map_err(|_| "Check the address: it should look like https://example.com/v1")?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err("The address must start with http or https.".into());
        }
        let first_party = input.protocol == Protocol::Anthropic
            && url.origin().ascii_serialization() == "https://api.anthropic.com";
        let mut providers = self.providers();
        let previous = providers.iter().find(|p| p.id == input.id).cloned();
        let mut has_key = previous.as_ref().is_some_and(|p| p.has_key);
        if input.api_key.is_some() || input.headers.is_some() {
            let mut secret = self.secrets.read(&input.id).unwrap_or_default();
            if let Some(key) = input.api_key {
                secret.api_key = key;
            }
            if let Some(headers) = input.headers {
                secret.headers = parse_headers(&headers);
            }
            self.secrets.write(&input.id, &secret)?;
            has_key = !secret.api_key.is_empty();
        }
        providers.retain(|p| p.id != input.id);
        let name = if input.name.trim().is_empty() {
            url.host_str().unwrap_or_default().to_owned()
        } else {
            input.name.trim().to_owned()
        };
        providers.push(ConfiguredProvider {
            id: input.id.clone(),
            connection: ProviderConfig {
                name,
                base_url: input.base_url.trim().into(),
                protocol: input.protocol,
                first_party,
                hosted: false,
            },
            models: input.models,
            has_key,
        });
        save(self.kv, PROVIDERS, &providers);
        if first_party && !self.roles().contains_key(&ModelRole::Chat) {
            self.set_role(
                ModelRole::Chat,
                ModelRef {
                    provider_id: input.id,
                    model: "claude-opus-5-5".into(),
                },
            )?;
        }
        Ok(())
    }
    pub fn remove_provider(&mut self, id: &str) -> Result<(), String> {
        self.secrets.remove(id)?;
        let mut providers = self.providers();
        providers.retain(|p| p.id != id);
        save(self.kv, PROVIDERS, &providers);
        let mut roles = self.roles();
        roles.retain(|_, r| r.provider_id != id);
        save(self.kv, ROLES, &roles);
        Ok(())
    }
    pub fn set_role(&mut self, role: ModelRole, reference: ModelRef) -> Result<(), String> {
        if !self
            .providers()
            .iter()
            .any(|p| p.id == reference.provider_id)
        {
            return Err("Unknown provider".into());
        }
        let mut roles = self.roles();
        roles.insert(role, reference);
        save(self.kv, ROLES, &roles);
        Ok(())
    }
    pub fn set_site_disabled(&mut self, host: &str, disabled: bool) {
        let mut hosts = self.disabled_hosts();
        hosts.retain(|h| h != host);
        if disabled {
            hosts.push(host.into());
            hosts.sort();
        }
        save(self.kv, DISABLED, &hosts);
    }
    pub fn save_skills(&mut self, skills: &[Skill]) {
        save(self.kv, SKILLS, &skills);
    }
    pub fn add_usage(&mut self, provider_id: &str, model: &str, input: u64, output: u64) {
        let first_party = self
            .providers()
            .iter()
            .any(|p| p.id == provider_id && p.connection.first_party);
        let cost = first_party
            .then(|| estimate_cost(model, input, output))
            .flatten();
        let mut usage: BTreeMap<String, ProviderUsage> = load(self.kv, USAGE);
        let current = usage.entry(provider_id.into()).or_insert(ProviderUsage {
            input_tokens: 0,
            output_tokens: 0,
            estimated_usd: Some(0.0),
        });
        current.input_tokens += input;
        current.output_tokens += output;
        current.estimated_usd = current.estimated_usd.zip(cost).map(|(old, new)| old + new);
        save(self.kv, USAGE, &usage);
    }
    pub fn enable_hosted(&mut self) -> Result<(), String> {
        let url = self
            .hosted_url
            .clone()
            .ok_or("scTerra AI is not available in this build.")?;
        let mut providers = self.providers();
        providers.retain(|p| p.id != HOSTED_PROVIDER_ID);
        providers.push(ConfiguredProvider {
            id: HOSTED_PROVIDER_ID.into(),
            connection: ProviderConfig {
                name: HOSTED_NAME.into(),
                base_url: url,
                protocol: Protocol::Openai,
                first_party: false,
                hosted: true,
            },
            models: vec![HOSTED_MODEL.into()],
            has_key: false,
        });
        save(self.kv, PROVIDERS, &providers);
        self.set_role(
            ModelRole::Chat,
            ModelRef {
                provider_id: HOSTED_PROVIDER_ID.into(),
                model: HOSTED_MODEL.into(),
            },
        )
    }
}
