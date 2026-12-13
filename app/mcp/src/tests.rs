use super::*;
use crate::api::Api;
use hng_core::hub::unit_id::UnitId;
use serde_json::Value;
use std::cell::RefCell;

const UNIT: &str = "12345678901234-123456";
fn config(enabled: bool) -> Config {
    let cfg = json!({"hubs":{"lab":{"address":"192.168.1.5",
        "fingerprint":UnitId::from_serial(UNIT).unwrap().fingerprint(),
        "activities":["12"],"power_off":true},
        "other":{"address":"192.168.1.6","fingerprint":"1234567890abcdef1234567890abcdef"}}});
    Config::parse(&serde_json::to_vec(&cfg).unwrap(), enabled).unwrap()
}

#[test]
fn controls_require_both_policy_and_startup_flag() {
    for enabled in [false, true] {
        let service = Harmony::new(config(enabled));
        assert_eq!(
            service.tool_router.has_route("harmony_start_activity"),
            enabled
        );
        assert_eq!(service.tool_router.has_route("harmony_power_off"), enabled);
        let cfg = service.config;
        assert!(cfg.hub("https://example.com").is_err());
        let other = cfg.hub("other").unwrap();
        assert!(api::run(other, Operation::PowerOff).is_err());
        assert!(api::run(other, Operation::Start("12")).is_err());
        assert!(api::run(cfg.hub("lab").unwrap(), Operation::Start("13")).is_err());
    }
}

#[test]
fn policy_rejects_unapproved_targets_and_unknown_fields() {
    for address in [
        "127.0.0.1",
        "0.0.0.0",
        "169.254.169.254",
        "8.8.8.8",
        "192.168.1.5",
        "bad.test",
    ] {
        let cfg = json!({"blocked_addresses":["192.168.1.5"],"hubs":{"lab":{
            "address":address, "fingerprint":"1234567890abcdef1234567890abcdef"}}});
        assert!(Config::parse(cfg.to_string().as_bytes(), true).is_err());
    }
    assert!(Config::parse(br#"{"allow_all":true}"#, true).is_err());
}

struct Fake {
    id: &'static str,
    busy: bool,
    calls: RefCell<Vec<(&'static str, Value)>>,
}
impl Fake {
    fn new() -> Self {
        Self {
            id: UNIT,
            busy: false,
            calls: Default::default(),
        }
    }
}
impl Api for Fake {
    fn get(&self, path: &'static str) -> Reply {
        Ok(match path {
            "/api/status" => {
                json!({"hub_id":self.id,"user":"SECRET","version":"4.0.0","updating":false,"busy":false})
            }
            "/api/activity" => {
                json!({"activity":"3","busy":self.busy,"sending":false,"queued":null})
            }
            "/api/activities" => {
                json!({"activities":[{"id":"12","name":"Movies","startSequence":["SECRET"]}]})
            }
            "/api/inventory" => {
                json!({"devices":[{"id":"8","name":"TV","commands":[{"body":"SECRET"}],"password":"SECRET"}]})
            }
            "/api/plugins" => {
                json!({"plugins":[{"id":"apple-tv","name":"Apple TV","version":"0.2.0","settings":"SECRET"}]})
            }
            "/api/rf/status" => {
                json!({"slots":[{"active":true,"slot":1,"remote_id":"SECRET","battery":{"percent":62}}]})
            }
            "/api/bt-status" => json!({"address":"SECRET"}),
            _ => panic!("unexpected endpoint"),
        })
    }
    fn post(&self, path: &'static str, body: Value) -> Reply {
        self.calls.borrow_mut().push((path, body));
        Ok(json!({"success":true,"state":"starting"}))
    }
}

#[test]
fn projection_does_not_return_private_fields_or_change_a_hub() {
    let cfg = config(false);
    let hub = cfg.hub("lab").unwrap();
    let fake = Fake::new();
    for op in [
        Operation::Status,
        Operation::Activities,
        Operation::Devices,
        Operation::Plugins,
        Operation::Remotes,
    ] {
        let data = api::execute(hub, &fake, op).unwrap().to_string();
        assert!(!data.contains("SECRET") && !data.contains(UNIT));
    }
    assert!(api::execute(hub, &fake, Operation::PowerOff).is_err());
    assert!(api::execute(hub, &fake, Operation::Start("12")).is_err());
    assert!(fake.calls.borrow().is_empty());
}

#[test]
fn commands_recheck_identity_state_and_activity_before_posting() {
    let cfg = config(true);
    let hub = cfg.hub("lab").unwrap();
    let mut fake = Fake::new();
    fake.id = "12345678901234-654321";
    assert!(api::execute(hub, &fake, Operation::PowerOff).is_err());
    fake.id = UNIT;
    fake.busy = true;
    assert!(api::execute(hub, &fake, Operation::Start("12")).is_err());
    fake.busy = false;
    assert!(api::execute(hub, &fake, Operation::Start("13")).is_err());
    assert!(fake.calls.borrow().is_empty());
    api::execute(hub, &fake, Operation::Start("12")).unwrap();
    api::execute(hub, &fake, Operation::PowerOff).unwrap();
    assert_eq!(
        *fake.calls.borrow(),
        vec![
            ("/api/activity", json!({"activity":"12"})),
            ("/api/poweroff", json!({}))
        ]
    );
}

#[test]
fn guidance_uses_the_owner_key_flow_and_all_shared_home_guides() {
    let guide = local::guide();
    let steps = guide["steps"].to_string();
    assert!(steps.contains("already accepts the owner key"));
    assert!(!steps.contains("enables SSH"));
    for home in ["apple_home", "google_home", "alexa"] {
        assert!(!guide["matter"][home].as_array().unwrap().is_empty());
    }
}
