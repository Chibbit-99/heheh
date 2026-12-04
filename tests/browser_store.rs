pub use scterra::{assistant, library, memory};
#[path = "../src/assistant/browser_store.rs"]
mod browser_store;

use browser_store::{BrowserStore, ProviderInput, SecretStorage};
use scterra::assistant::{
    Protocol, ProviderSecret,
    shared::{ModelRef, ModelRole},
};
use scterra::library::KeyValue;
use std::collections::BTreeMap;

#[derive(Default)]
struct Secrets(BTreeMap<String, ProviderSecret>);
impl SecretStorage for Secrets {
    fn read(&self, id: &str) -> Result<ProviderSecret, String> {
        Ok(self.0.get(id).cloned().unwrap_or_default())
    }
    fn write(&mut self, id: &str, secret: &ProviderSecret) -> Result<(), String> {
        self.0.insert(id.into(), secret.clone());
        Ok(())
    }
    fn remove(&mut self, id: &str) -> Result<(), String> {
        self.0.remove(id);
        Ok(())
    }
    fn protected(&self) -> bool {
        true
    }
}
fn provider() -> ProviderInput {
    ProviderInput {
        id: "own".into(),
        name: " ".into(),
        protocol: Protocol::Anthropic,
        base_url: "https://api.anthropic.com/v1".into(),
        models: vec!["claude-opus-5-5".into()],
        api_key: Some("secret".into()),
        headers: Some("X-Valid: yes\nnot valid: no".into()),
    }
}
#[test]
fn stores_settings_separately_from_credentials_and_uses_first_party_default() {
    let mut kv = KeyValue::default();
    let mut secrets = Secrets::default();
    {
        let mut store = BrowserStore::new(
            &mut kv,
            &mut secrets,
            BrowserStore::<Secrets>::default_hosted_url(),
        );
        store.save_provider(provider()).unwrap();
        assert_eq!(store.status().model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(
            store.status().provider_name.as_deref(),
            Some("api.anthropic.com")
        );
        store.set_site_disabled("z.example", true);
        store.set_site_disabled("a.example", true);
        store.set_site_disabled("z.example", true);
        assert_eq!(store.disabled_hosts(), vec!["a.example", "z.example"]);
        store.add_usage("own", "claude-opus-5-5", 1_000_000, 1_000_000);
        assert_eq!(store.state().usage["own"].estimated_usd, Some(24.0));
        let skills = store.skills();
        assert!(!skills.is_empty());
        store.save_skills(&[]);
        assert!(store.skills().is_empty());
        store.save_skills(&skills);
    }
    assert!(!serde_json::to_string(&kv).unwrap().contains("secret"));
    assert_eq!(
        secrets.0["own"].headers.get("X-Valid").map(String::as_str),
        Some("yes")
    );
    assert!(!secrets.0["own"].headers.contains_key("not valid"));
}

#[test]
fn memory_is_trimmed_ordered_and_bounded() {
    let mut kv = KeyValue::default();
    let mut secrets = Secrets::default();
    let mut store = BrowserStore::new(&mut kv, &mut secrets, None);
    assert!(store.add_memory("a".into(), "  ", 1).is_none());
    store.add_memory("a".into(), " first ", 1).unwrap();
    store.add_memory("b".into(), "second", 2).unwrap();
    store.update_memory("a", "  edited  ");
    store.update_memory("b", " ");
    assert_eq!(store.memory()[0].text, "second");
    assert_eq!(store.memory()[1].text, "edited");
    store.remove_memory("a");
    assert_eq!(store.memory().len(), 1);
    for n in 1..100 {
        store.add_memory(n.to_string(), "note", n).unwrap();
    }
    assert!(store.add_memory("extra".into(), "note", 101).is_none());
}
#[test]
fn retains_existing_secret_and_removes_provider_roles() {
    let mut kv = KeyValue::default();
    let mut secrets = Secrets::default();
    let mut store = BrowserStore::new(&mut kv, &mut secrets, None);
    store.save_provider(provider()).unwrap();
    let mut updated = provider();
    updated.api_key = None;
    updated.headers = None;
    store.save_provider(updated).unwrap();
    assert!(store.state().providers[0].has_key);
    store
        .set_role(
            ModelRole::Fast,
            ModelRef {
                provider_id: "own".into(),
                model: "fast".into(),
            },
        )
        .unwrap();
    store.remove_provider("own").unwrap();
    assert!(store.roles().is_empty());
    assert!(!store.status().ready);
}
#[test]
fn hosted_requires_availability_and_preserves_site_preferences() {
    let mut kv = KeyValue::default();
    let mut secrets = Secrets::default();
    let mut store = BrowserStore::new(&mut kv, &mut secrets, None);
    assert!(store.enable_hosted().is_err());
    store.set_site_disabled("example.com", true);
    assert_eq!(store.status().disabled_hosts, vec!["example.com"]);
}
