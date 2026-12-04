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

#[cfg(test)]
mod tests {
    use super::*;

    fn cert(issuer: &str, valid_to: i64) -> CertificateSummary {
        CertificateSummary {
            issuer: issuer.into(),
            subject: "example.com".into(),
            valid_from: 1_700_000_000_000,
            valid_to,
        }
    }

    #[test]
    fn remembers_newest_500_hosts_and_refreshes_recency_on_revisit() {
        let mut cache = CertificateCache::default();
        assert_eq!(cache.certificate_of("missing.example"), None);

        for index in 0..MAX_HOSTS {
            let host = format!("host-{index}.example");
            cache.observe(&host, cert("CA-1", index as i64));
        }
        assert_eq!(
            cache.certificate_of("host-0.example"),
            Some(&cert("CA-1", 0))
        );

        // Revisiting host-0 updates its summary and moves it to the back of the LRU queue.
        cache.observe("host-0.example", cert("CA-2", 9_999));
        cache.observe("host-500.example", cert("CA-3", 500));

        assert_eq!(
            cache.certificate_of("host-0.example"),
            Some(&cert("CA-2", 9_999))
        );
        assert_eq!(cache.certificate_of("host-1.example"), None);
        assert_eq!(
            cache.certificate_of("host-500.example"),
            Some(&cert("CA-3", 500))
        );
    }

    #[test]
    fn serializes_certificate_timestamps_with_camel_case_keys() {
        let summary = cert("Let's Encrypt", 1_800_000_000_000);
        let json = serde_json::to_value(&summary).unwrap();
        assert_eq!(json["validFrom"], 1_700_000_000_000_i64);
        assert_eq!(json["validTo"], 1_800_000_000_000_i64);
    }
}
