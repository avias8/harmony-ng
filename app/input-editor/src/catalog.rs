//! Native Mac plugin rows. All write plans originate in the common catalog.
use hng_plugins::{self as p, api, Kind, OnHub, PS3_BD_REMOTE_ID};
use serde_json::{json, Value};

fn plan(call: api::Call, title: &str) -> Value {
    json!({"title":title,"route":&call.path[5..],"body":call.body})
}
pub fn catalog(request: &Value) -> Result<Value, String> {
    let hub: OnHub =
        serde_json::from_value(request["hub"].clone()).map_err(|_| "Invalid plugin inventory")?;
    let market =
        api::read_marketplace(200, request["market"].to_string().as_bytes()).unwrap_or_default();
    let mut rows = vec![];
    let mut ids = std::collections::HashSet::new();
    for entry in p::release_library(market, &hub) {
        let Some(kind) = entry.kind() else { continue };
        if !ids.insert(entry.id().to_string()) {
            return Err("Duplicate plugin ID".into());
        }
        let mut actions = vec![];
        let mut state = String::new();
        let mut origin = String::new();
        if let Some(i) = entry.installed.as_ref() {
            state = format!(
                "{} · {}",
                i.version,
                if !i.compatible {
                    "Incompatible"
                } else if !i.enabled {
                    "Disabled"
                } else if i.running {
                    "Running"
                } else {
                    "Stopped"
                }
            );
        }
        if let Some(offer) = entry.offer.as_ref() {
            origin = offer.download_url.clone();
            if entry.can_install() {
                if p::fits(offer, hub.storage).is_ok() {
                    actions.push(plan(
                        api::install(offer),
                        &format!(
                            "{} {}",
                            if entry.installed.is_some() {
                                "Update"
                            } else {
                                "Install"
                            },
                            offer.version
                        ),
                    ));
                } else {
                    state.push_str(" Insufficient storage");
                }
            } else if !offer.compatible {
                state.push_str(
                    offer
                        .incompatible_reason
                        .as_deref()
                        .unwrap_or(" Incompatible"),
                );
            }
        }
        if entry.installed.is_some() && !entry.protected_apple_tv() {
            actions.push(plan(api::remove(entry.id()), "Remove"));
        }
        rows.push(json!({"id":entry.id(),"name":entry.name(),"detail":entry.description(),"input":kind==Kind::Remote,"state":state,"source":origin,"actions":actions}));
    }
    if let Some(action) = hub.bundled_action(PS3_BD_REMOTE_ID) {
        let plan = plan(
            api::activate_bundled(PS3_BD_REMOTE_ID, action),
            match action {
                p::BundledAction::Restore => "Restore",
                p::BundledAction::Enable => "Enable",
            },
        );
        if let Some(row) = rows.iter_mut().find(|v| v["id"] == PS3_BD_REMOTE_ID) {
            row["actions"].as_array_mut().unwrap().insert(0, plan);
        } else {
            rows.push(json!({"id":PS3_BD_REMOTE_ID,"name":"PS3 Blu-ray remote","detail":"Use Bluetooth to control your devices and activities.","input":true,"state":"Bundled","source":"","actions":[plan]}));
        }
    }
    Ok(json!({"rows":rows}))
}

#[test]
fn separate_bundled_input_without_matter() {
    let v = catalog(&json!({"hub":{"plugins":[],"bundled":["ps3-bd-remote"]}})).unwrap();
    let rows = v["rows"].as_array().unwrap();
    assert!(rows.iter().all(|r| r["id"] != "harmony-matter"));
    let input = rows.iter().find(|r| r["id"] == PS3_BD_REMOTE_ID).unwrap();
    assert_eq!(input["input"], true);
    assert_eq!(input["actions"][0]["title"], "Restore");
    assert!(rows.iter().any(|r| r["input"] == false));
}
