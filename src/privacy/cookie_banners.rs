use std::{collections::HashMap, sync::LazyLock};

use regex::Regex;

use super::site_tweaks::belongs_to_site;

pub const REJECT_WORDS: &str = r"^(?:(?:reject|decline|deny|refuse|disagree)(?: all| everything)?(?: (?:optional |non-essential |additional |unnecessary )?cookies)?|(?:i )?(?:do not|don't) (?:accept|agree)|(?:only |use |accept |allow )?(?:only )?(?:strictly )?(?:necessary|essential|required)(?: cookies)?(?: only)?|continue without (?:accepting|agreeing)|(?:alle )?ablehnen|nur (?:notwendige|essenzielle|erforderliche)(?: cookies)?(?: (?:zulassen|akzeptieren|erlauben|verwenden))?|tout refuser|refuser(?: tout)?|continuer sans accepter|rechazar(?: todo| todas)?|rifiuta(?: tutto| tutti)?|(?:alles |alle )?weigeren|recusar(?: tudo| todos)?|rejeitar(?: tudo| todos)?|odrzuć(?: wszystkie)?|avvisa alla|afvis(?: alle)?|hylkää(?: kaikki)?|avslå(?: alla| alle)?|odmítnout(?: vše)?|elutasít(?:ás)?)$";
static REJECT_LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("(?i){REJECT_WORDS}")).unwrap());
static CONSENT_PAGES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^consent\.(google|youtube)\.[a-z.]+$").unwrap());
const PRESS_WINDOW_MS: u64 = 180_000;
const MAX_SITES: usize = 500;
const PRESS_BUDGET: usize = 2;

pub fn is_reject_label(label: &str) -> bool {
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    label.encode_utf16().count() <= 60 && REJECT_LABEL.is_match(&label)
}

pub fn is_consent_page(host: &str) -> bool {
    CONSENT_PAGES.is_match(host)
}

pub fn is_consent_frame(host: &str) -> bool {
    [
        "privacy-mgmt.com",
        "consent-pref.trustarc.com",
        "cmp.quantcast.com",
        "consentcdn.cookiebot.com",
    ]
    .into_iter()
    .any(|base| belongs_to_site(host, base))
}

/// A site's reject action is rate limited across reloads.
#[derive(Default)]
pub struct ConsentPressBudget {
    presses: HashMap<String, Vec<u64>>,
}

impl ConsentPressBudget {
    pub fn may_press(&self, site: &str, now_ms: u64) -> bool {
        !site.is_empty()
            && self.presses.get(site).is_none_or(|times| {
                times
                    .iter()
                    .filter(|time| now_ms.saturating_sub(**time) < PRESS_WINDOW_MS)
                    .count()
                    < PRESS_BUDGET
            })
    }

    pub fn note_press(&mut self, site: &str, now_ms: u64) {
        if site.is_empty() {
            return;
        }
        self.presses.retain(|_, times| {
            times.retain(|time| now_ms.saturating_sub(*time) < PRESS_WINDOW_MS);
            !times.is_empty()
        });
        if !self.presses.contains_key(site)
            && self.presses.len() >= MAX_SITES
            && let Some(oldest) = self
                .presses
                .iter()
                .min_by_key(|(_, times)| times.last())
                .map(|(site, _)| site.clone())
        {
            self.presses.remove(&oldest);
        }
        let times = self.presses.entry(site.into()).or_default();
        if times.len() >= PRESS_BUDGET {
            times.remove(0);
        }
        times.push(now_ms);
    }
}
