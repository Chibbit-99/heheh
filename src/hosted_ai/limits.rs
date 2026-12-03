use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use super::config::Config;

const MINUTE: u64 = 60;
const DAY: u64 = 86_400;
const SLOT_SECONDS: u64 = 15 * MINUTE;

pub fn client_address(remote: IpAddr, forwarded: Option<&str>, hops: usize) -> IpAddr {
    let address = if hops == 0 {
        remote
    } else {
        forwarded
            .into_iter()
            .flat_map(|chain| chain.rsplit(','))
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .nth(hops - 1)
            .and_then(|part| part.parse().ok())
            .unwrap_or(remote)
    };
    match address.to_canonical() {
        IpAddr::V6(address) => IpAddr::V6((u128::from(address) & (u128::MAX << 64)).into()),
        address => address,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub code: &'static str,
    pub retry_after_seconds: u64,
}

#[derive(Default)]
struct AddressCount {
    minute: u64,
    minute_requests: u64,
    day_requests: u64,
    day_tokens: u64,
    active: HashMap<u64, u64>,
}

#[derive(Default)]
struct Counts {
    day: u64,
    tokens: u64,
    next_slot: u64,
    addresses: HashMap<IpAddr, AddressCount>,
}

pub struct Limiter {
    config: Config,
    counts: Mutex<Counts>,
    now: Box<dyn Fn() -> u64 + Send + Sync>,
}

pub struct Permit {
    limiter: Arc<Limiter>,
    address: IpAddr,
    slot: u64,
    tokens: u64,
}

impl Limiter {
    pub fn new(config: Config) -> Arc<Self> {
        Self::with_clock(config, || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        })
    }

    pub fn with_clock(config: Config, now: impl Fn() -> u64 + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            config,
            counts: Mutex::default(),
            now: Box::new(now),
        })
    }

    fn reset_day(counts: &mut Counts, day: u64, now: u64) {
        if counts.day == day {
            return;
        }
        counts.day = day;
        counts.tokens = 0;
        counts.addresses.retain(|_, address| {
            address.day_requests = 0;
            address.day_tokens = 0;
            address
                .active
                .retain(|_, start| now.saturating_sub(*start) < SLOT_SECONDS);
            !address.active.is_empty()
        });
    }

    pub fn admit(self: &Arc<Self>, address: IpAddr) -> Result<Permit, Limit> {
        let now = (self.now)();
        let day = now / DAY;
        let tomorrow = DAY - now % DAY;
        let mut counts = self.counts.lock().unwrap_or_else(|err| err.into_inner());
        Self::reset_day(&mut counts, day, now);
        if counts.tokens >= self.config.global_tokens_per_day {
            return Err(Limit {
                code: "busy",
                retry_after_seconds: tomorrow,
            });
        }
        counts.next_slot = counts.next_slot.wrapping_add(1);
        let slot = counts.next_slot;
        let count = counts.addresses.entry(address).or_default();
        if count.day_tokens >= self.config.tokens_per_day {
            return Err(Limit {
                code: "daily_limit",
                retry_after_seconds: tomorrow,
            });
        }
        count
            .active
            .retain(|_, start| now.saturating_sub(*start) < SLOT_SECONDS);
        if count.active.len() >= self.config.concurrent_per_ip {
            return Err(Limit {
                code: "rate_limited",
                retry_after_seconds: 5,
            });
        }
        let minute = now / MINUTE;
        if count.minute != minute {
            count.minute = minute;
            count.minute_requests = 0;
        }
        count.minute_requests = count.minute_requests.saturating_add(1);
        if count.minute_requests > self.config.requests_per_minute {
            return Err(Limit {
                code: "rate_limited",
                retry_after_seconds: MINUTE,
            });
        }
        count.day_requests = count.day_requests.saturating_add(1);
        if count.day_requests > self.config.requests_per_day {
            return Err(Limit {
                code: "daily_limit",
                retry_after_seconds: tomorrow,
            });
        }
        count.active.insert(slot, now);
        Ok(Permit {
            limiter: self.clone(),
            address,
            slot,
            tokens: 0,
        })
    }
}

impl Permit {
    pub fn charge(&mut self, tokens: u64) {
        self.tokens = tokens;
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let now = (self.limiter.now)();
        let mut counts = self
            .limiter
            .counts
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        Limiter::reset_day(&mut counts, now / DAY, now);
        counts.tokens = counts.tokens.saturating_add(self.tokens);
        let count = counts.addresses.entry(self.address).or_default();
        count.day_tokens = count.day_tokens.saturating_add(self.tokens);
        count.active.remove(&self.slot);
    }
}
