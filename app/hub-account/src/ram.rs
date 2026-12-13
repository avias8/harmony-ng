//! Display-only estimates. Keep classification independent of access and update policy.
use crate::mdns::FoundHub;
use std::collections::HashMap;

pub fn capacity_mb(kib: Option<u64>) -> Option<u8> {
    match kib {
        Some(24576..=32768) => Some(32),
        Some(57344..=65536) => Some(64),
        _ => None,
    }
}

pub fn label(mb: Option<u8>) -> &'static str {
    match mb {
        Some(32) => "32 MB RAM (est.)",
        Some(64) => "64 MB RAM (est.)",
        _ => "RAM unknown",
    }
}

/// Process-local only. Populate with verified status or admin measurements,
/// never with discovery hints, names, addresses or unauthenticated samples.
#[derive(Default, Clone)]
pub struct Confirmed(HashMap<String, u8>);

impl Confirmed {
    pub fn record(&mut self, id: &str, mb: u8) {
        if super::valid_id(id) && matches!(mb, 32 | 64) {
            if let Some(slot) = self.0.get_mut(id) {
                *slot = mb;
            } else {
                self.0.insert(id.to_owned(), mb);
            }
        }
    }
    pub fn lookup(&self, id: &str, nearby: &[FoundHub]) -> Option<u8> {
        if !super::valid_id(id) {
            return None;
        }
        nearby
            .iter()
            .find(|h| h.id == id)
            .and_then(FoundHub::ram_mb)
            .or_else(|| self.0.get(id).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mdns::RamHint;
    #[test]
    fn only_a_stable_identity_survives_dhcp_and_fresh_txt_wins() {
        let mut history = Confirmed::default();
        let mut hub = FoundHub {
            id: "first".into(),
            name: "Room".into(),
            address: [192, 168, 1, 1].into(),
            auth: true,
            version: None,
            ram: None,
        };
        history.record("first", 32);
        history.record("unknown", 64);
        assert_eq!(history.lookup("unknown", &[]), None);
        hub.id = "second".into();
        assert_eq!(history.lookup("second", &[hub.clone()]), None);
        hub.ram = RamHint::new(64, 30);
        assert_eq!(history.lookup("first", &[hub.clone()]), Some(32));
        hub.address = [192, 168, 1, 2].into();
        hub.id = "first".into();
        assert_eq!(history.lookup("first", &[hub.clone()]), Some(64));
        hub.ram = None;
        assert_eq!(history.lookup("first", &[hub]), Some(32));
    }
}
