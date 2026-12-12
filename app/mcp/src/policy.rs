//! The owner supplies the policy when starting the process. No tool can change it.
use hng_core::hub::unit_id::UnitId;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    net::Ipv4Addr,
    path::PathBuf,
};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub release: Option<PathBuf>,
    #[serde(default)]
    pub hubs: BTreeMap<String, Hub>,
    #[serde(default)]
    pub blocked_addresses: BTreeSet<Ipv4Addr>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hub {
    pub address: Ipv4Addr,
    pub fingerprint: String,
    pub token_env: Option<String>,
    #[serde(default)]
    pub activities: BTreeSet<String>,
    #[serde(default)]
    pub power_off: bool,
}

impl Config {
    pub fn parse(bytes: &[u8], controls: bool) -> Result<Self, &'static str> {
        let mut cfg: Self =
            serde_json::from_slice(bytes).map_err(|_| "Invalid Harmony MCP configuration")?;
        let mut addresses = cfg.blocked_addresses.clone();
        let mut identities = BTreeSet::new();
        for (alias, hub) in &mut cfg.hubs {
            if alias.is_empty()
                || alias.len() > 40
                || !alias
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                || !hub.address.is_private()
                || !addresses.insert(hub.address)
                || hub.fingerprint.len() != 32
                || !hub.fingerprint.bytes().all(|b| b.is_ascii_hexdigit())
                || !identities.insert(hub.fingerprint.to_ascii_lowercase())
                || hub.activities.iter().any(|s| !valid_activity(s))
                || hub.token_env.as_ref().is_some_and(|s| {
                    !s.starts_with("HNG_MCP_TOKEN_")
                        || !s
                            .bytes()
                            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                })
            {
                return Err("Invalid, duplicate or blocked Harmony Hub entry");
            }
            if !controls {
                hub.activities.clear();
                hub.power_off = false;
            }
        }
        Ok(cfg)
    }

    pub fn hub(&self, name: &str) -> Result<&Hub, &'static str> {
        self.hubs
            .get(name)
            .ok_or("Unknown Hub. Use harmony_hubs to list approved aliases.")
    }
}

pub fn valid_activity(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_digit())
}

impl Hub {
    pub fn matches(&self, id: UnitId) -> bool {
        self.fingerprint.eq_ignore_ascii_case(&id.fingerprint())
    }
    pub fn matches_serial(&self, id: &str) -> bool {
        UnitId::from_serial(id).is_some_and(|unit| self.matches(unit))
    }
}
