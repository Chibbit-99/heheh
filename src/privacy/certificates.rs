use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

const MAX_HOSTS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CertificateSummary {
    pub issuer: String,
    pub subject: String,
    pub valid_from: i64,
    pub valid_to: i64,
}

/// Certificate details observed from the engine for the page information panel.
#[derive(Default)]
pub struct CertificateCache {
    recency: VecDeque<String>,
    hosts: BTreeMap<String, CertificateSummary>,
}

impl CertificateCache {
    pub fn observe(&mut self, hostname: &str, certificate: CertificateSummary) {
        if let Some(index) = self.recency.iter().position(|host| host == hostname) {
            self.recency.remove(index);
        }
        self.recency.push_back(hostname.into());
        self.hosts.insert(hostname.into(), certificate);
        if self.recency.len() > MAX_HOSTS
            && let Some(old) = self.recency.pop_front()
        {
            self.hosts.remove(&old);
        }
    }

    pub fn certificate_of(&self, host: &str) -> Option<&CertificateSummary> {
        self.hosts.get(host)
    }
}
