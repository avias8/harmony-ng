//! Read-only planning. Storage is the plugin filesystem. Memory is a separate,
//! fluctuating estimate. Neither one is a guarantee of successful installation.
use crate::{shown_size, Entry, OnHub, RESERVE};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resources {
    memory: Option<(u64, u64)>, // total and available bytes
    installed: HashMap<String, (Option<u64>, Option<u64>)>,
    estimates: HashMap<(String, String, String), Option<u64>>,
}

#[derive(Default, Debug)]
pub struct Advice {
    pub label: &'static str,
    pub detail: String,
    pub blocked: bool,
}

fn kib(v: &Value) -> Option<u64> {
    v.as_u64()?.checked_mul(1024)
}

fn size(n: Option<u64>) -> String {
    n.map(shown_size).unwrap_or_else(|| "unknown".into())
}

fn usage(total: u64, available: u64) -> String {
    format!(
        "{} of {} used · {} available",
        shown_size(total - available),
        shown_size(total),
        shown_size(available)
    )
}

impl OnHub {
    /// Keep transient measurements out of Installed equality. A changing RSS
    /// must never be treated as a change of pairing or installed version.
    pub fn inventory(raw: &Value) -> Result<Self, serde_json::Error> {
        let mut hub: Self = serde_json::from_value(raw.clone())?;
        if hub
            .storage
            .is_some_and(|s| s.total_bytes == 0 || s.free_bytes > s.total_bytes)
        {
            hub.storage = None;
        }
        for row in raw["plugins"].as_array().into_iter().flatten() {
            let Some(id) = row["id"].as_str() else {
                continue;
            };
            let rss = if row["running"] == true {
                kib(&row["rss_kb"]).filter(|n| *n > 0)
            } else {
                None
            };
            hub.resources
                .installed
                .entry(id.into())
                .and_modify(|p| *p = (None, None))
                .or_insert((row["size_bytes"].as_u64(), rss));
        }
        hub.resources.memory = memory(raw);
        Ok(hub)
    }

    pub fn storage_usage(&self) -> String {
        self.storage
            .filter(|s| s.total_bytes > 0 && s.free_bytes <= s.total_bytes)
            .map(|s| usage(s.total_bytes, s.free_bytes))
            .unwrap_or_else(|| "Unknown".into())
    }

    pub fn advice(&self, entry: &Entry) -> Advice {
        let mut lines = vec![];
        if let Some(item) = &entry.installed {
            let (disk, rss) = self
                .resources
                .installed
                .get(entry.id())
                .copied()
                .unwrap_or_default();
            let ram = if !item.running {
                "not running".into()
            } else {
                size(rss)
            };
            lines.push(format!("Installed {} · RAM {}", size(disk), ram));
        }
        let mut advice = Advice::default();
        if let Some(o) = entry.offer.as_ref().filter(|_| entry.can_install()) {
            let storage = o.unpacked_bytes.filter(|n| *n > 0);
            let ram = self
                .resources
                .estimates
                .get(&(
                    o.id.clone(),
                    o.version.clone(),
                    o.sha256.to_ascii_lowercase(),
                ))
                .copied()
                .flatten();
            let disk_ok = storage
                .zip(self.storage)
                .map(|(n, s)| n.checked_add(RESERVE).is_some_and(|v| v <= s.free_bytes));
            let ram_ok = ram
                .zip(self.resources.memory)
                .map(|(n, (_, free))| n <= free);
            advice.blocked = disk_ok == Some(false);
            advice.label = match (disk_ok, ram_ok) {
                (Some(false), _) => "Not enough space",
                (_, Some(false)) => "Memory may be too low",
                (Some(true), Some(true)) => "Likely to fit",
                _ => "Can’t confirm yet",
            };
            if disk_ok == Some(true) && ram_ok.is_none() {
                lines.push(
                    "There’s enough storage. RAM requirements or availability are unknown.".into(),
                );
            }
            let action = if entry.installed.is_some() {
                "Update"
            } else {
                "Install"
            };
            lines.push(format!(
                "{action} needs {} storage + {} reserve · Estimated RAM {}",
                size(storage),
                shown_size(RESERVE),
                size(ram)
            ));
            if let (Some(n), Some(s)) = (storage.and_then(|n| n.checked_add(RESERVE)), self.storage)
            {
                if n > s.free_bytes {
                    lines.push(format!(
                        "Free at least {} KB more and refresh.",
                        (n - s.free_bytes).div_ceil(1024)
                    ));
                }
            }
        }
        advice.detail = lines.join("\n");
        advice
    }
}

fn memory(raw: &Value) -> Option<(u64, u64)> {
    let total = kib(&raw["mem_total_kb"])?;
    let available = kib(&raw["mem_available_kb"])?;
    (total > 0 && available <= total).then_some((total, available))
}

impl Resources {
    pub fn needs_memory(&self) -> bool {
        self.memory.is_none()
    }

    pub fn system(&mut self, raw: &Value) {
        if self.needs_memory() {
            self.memory = memory(raw);
        }
    }

    pub fn memory_bytes(&self) -> Option<(u64, u64)> {
        self.memory
    }

    pub fn memory_usage(&self) -> String {
        self.memory
            .map(|(total, available)| usage(total, available))
            .unwrap_or_else(|| "Unknown".into())
    }

    /// Only display a forecast for the exact package selected by the catalog.
    pub fn market(&mut self, raw: &Value) {
        self.estimates.clear();
        for row in raw["marketplace"].as_array().into_iter().flatten() {
            if let (Some(id), Some(version), Some(hash)) = (
                row["id"].as_str(),
                row["version"].as_str(),
                row["sha256"].as_str(),
            ) {
                if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                    continue;
                }
                self.estimates
                    .entry((id.into(), version.into(), hash.to_ascii_lowercase()))
                    .and_modify(|n| *n = None)
                    .or_insert(kib(&row["ram_required_kb"]).filter(|n| *n > 0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> (OnHub, Entry, Value) {
        let mut offer = crate::tests::offer("audio", "2.0.0");
        offer.unpacked_bytes = Some(1024);
        let mut hub = OnHub::inventory(&json!({
            "plugins":[], "storage":{"total_bytes": 1048576, "free_bytes":RESERVE+1024},
            "mem_total_kb":32768, "mem_available_kb":1024
        }))
        .unwrap();
        let market = json!({"marketplace":[{"id":"audio","version":"2.0.0","sha256":"0".repeat(64),"ram_required_kb":1024}]});
        hub.resources.market(&market);
        (
            hub,
            Entry {
                installed: None,
                offer: Some(offer),
            },
            market,
        )
    }

    #[test]
    fn reserve_boundary_and_overflow() {
        let (mut hub, mut entry, _) = sample();
        assert_eq!(hub.advice(&entry).label, "Likely to fit");
        hub.storage.as_mut().unwrap().free_bytes -= 1;
        assert!(hub.advice(&entry).blocked);
        assert!(hub.advice(&entry).detail.contains("1 KB more"));
        entry.offer.as_mut().unwrap().unpacked_bytes = Some(u64::MAX);
        assert!(hub.advice(&entry).blocked);
        assert!(crate::fits(entry.offer.as_ref().unwrap(), hub.storage).is_err());
    }

    #[test]
    fn requires_exact_unique_offer() {
        let (mut hub, mut entry, mut raw) = sample();
        raw["marketplace"][0]["sha256"] = json!("a".repeat(64));
        hub.resources.market(&raw);
        assert_eq!(hub.advice(&entry).label, "Can’t confirm yet");
        entry.offer.as_mut().unwrap().sha256 = "A".repeat(64);
        assert_eq!(hub.advice(&entry).label, "Likely to fit");
        let duplicate = raw["marketplace"][0].clone();
        raw["marketplace"].as_array_mut().unwrap().push(duplicate);
        hub.resources.market(&raw);
        assert_eq!(hub.advice(&entry).label, "Can’t confirm yet");
        entry.offer.as_mut().unwrap().compatible = false;
        assert!(hub.advice(&entry).label.is_empty());
    }

    #[test]
    fn older_hub_never_guesses_from_free_or_total() {
        let (_, entry, market) = sample();
        let mut hub=OnHub::inventory(&json!({"plugins":[],"mem_total_kb":65536,"mem_free_kb":1048,"storage":{"total_bytes":1,"free_bytes":2}})).unwrap();
        hub.resources.market(&market);
        hub.resources
            .system(&json!({"mem_total_kb":16,"mem_available_kb":32}));
        assert_eq!(hub.resources.memory_usage(), "Unknown");
        assert_eq!(hub.advice(&entry).label, "Can’t confirm yet");
        hub.resources
            .system(&json!({"mem_total_kb":32768,"mem_available_kb":0}));
        assert_eq!(hub.advice(&entry).label, "Memory may be too low");
        assert!(!hub.advice(&entry).blocked);
    }

    #[test]
    fn runtime_memory_is_independent_of_identity_and_update_cost() {
        let (mut hub, mut entry, _) = sample();
        let mut raw = json!({"plugins":[{"id":"audio","name":"audio","version":"1.0.0","running":true,"size_bytes":4096,"rss_kb":120}]});
        let old = OnHub::inventory(&raw).unwrap();
        entry.installed = Some(old.plugins[0].clone());
        hub.resources.installed = old.resources.installed;
        hub.storage.as_mut().unwrap().free_bytes -= 1;
        let advice = hub.advice(&entry);
        assert!(advice.detail.contains("Installed 4 KB · RAM 120 KB"));
        assert!(advice.blocked);
        raw["plugins"][0]["rss_kb"] = json!(256);
        assert_eq!(old.plugins, OnHub::inventory(&raw).unwrap().plugins);
        raw["plugins"][0]["running"] = json!(false);
        let stopped = OnHub::inventory(&raw).unwrap();
        entry.installed = Some(stopped.plugins[0].clone());
        assert!(stopped.advice(&entry).detail.contains("not running"));
    }
}
