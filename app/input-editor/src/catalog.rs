//! Native Mac plugin rows. All write plans originate in the common catalog.
use hng_plugins::{self as p, api, Kind, OnHub, PS3_BD_REMOTE_ID};
use serde_json::{json, Value};

fn plan(call: api::Call, title: &str) -> Value {
    json!({"title":title,"route":&call.path[5..],"body":call.body})
}
// These receipts belong to the Mac sheet. Never report a write as confirmed based
// solely on HTTP success. Volatile storage and RSS changes do not change identity.
fn check_transition(current: &OnHub, check: &Value) -> Result<(), &'static str> {
    let bad = "Refresh the Plugin Library to verify the change.";
    let id = check["id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or(bad)?;
    let original = &check["before"];
    let before = OnHub::inventory(&original["hub"]).map_err(|_| bad)?;
    let old = before.plugins.iter().find(|p| p.id == id);
    let new = current.plugins.iter().find(|p| p.id == id);
    if before.update_pending(id) || current.update_pending(id) {
        return Err(bad);
    }
    if check["phase"] == "preflight" {
        if old != new
            || before.intentionally_stopped(id) != current.intentionally_stopped(id)
            || before.bundled_action(id) != current.bundled_action(id)
        {
            return Err("Plugin changed. Check the refreshed list.");
        }
        return Ok(());
    }
    if check["phase"] != "readback" || api::check_install_ack(&check["receipt"]).is_err() {
        return Err(bad);
    }
    let action = &check["plan"];
    if let Some(activation) = before.bundled_action(id).filter(|_| id == PS3_BD_REMOTE_ID) {
        let title = match activation {
            p::BundledAction::Restore => "Restore",
            p::BundledAction::Enable => "Enable",
        };
        if *action == plan(api::activate_bundled(id, activation), title) {
            return current.active(id).then_some(()).ok_or(bad);
        }
    }
    let market =
        api::read_marketplace(200, original["market"].to_string().as_bytes()).unwrap_or_default();
    let entry = p::release_library(market, &before)
        .into_iter()
        .find(|e| e.id() == id)
        .ok_or(bad)?;
    if *action == plan(api::remove(id), "Remove") {
        return (id != p::matter::MATTER_ID
            && !entry.protected_apple_tv()
            && old.is_some()
            && new.is_none())
        .then_some(())
        .ok_or(bad);
    }
    let offer = entry
        .offer
        .as_ref()
        .filter(|_| entry.can_install())
        .ok_or(bad)?;
    let label = format!(
        "{} {}",
        if old.is_some() { "Update" } else { "Install" },
        offer.version
    );
    if *action != plan(api::install(offer), &label) || !current.verified_after(offer, &before) {
        return Err(bad);
    }
    Ok(())
}

pub fn catalog(request: &Value) -> Result<Value, String> {
    let mut hub = OnHub::inventory(&request["hub"]).map_err(|_| "Invalid plugin inventory")?;
    hub.resources.system(&request["system"]);
    hub.resources.market(&request["market"]);
    let market =
        api::read_marketplace(200, request["market"].to_string().as_bytes()).unwrap_or_default();
    if let Some(check) = request.get("check") {
        check_transition(&hub, check)?;
    }
    let mut rows = vec![];
    let mut bridge = Value::Null;
    for entry in p::release_library(market, &hub) {
        let kind = entry.kind();
        let is_bridge = entry.id() == p::matter::MATTER_ID;
        if kind.is_none() && !is_bridge {
            continue;
        }
        let pending = hub.update_pending(entry.id());
        let advice = hub.advice(&entry);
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
                if !advice.blocked && !pending {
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
        if entry.installed.is_some() && !entry.protected_apple_tv() && !is_bridge && !pending {
            actions.push(plan(api::remove(entry.id()), "Remove"));
        }
        let setup = !pending
            && match entry.id() {
                "apple-tv" => hub.active(entry.id()) && entry.device_setup().is_some(),
                p::matter::MATTER_ID => entry.installed.as_ref().is_some_and(|i| {
                    i.compatible
                        && i.enabled
                        && entry.offer.as_ref().is_some_and(|o| p::same_source(i, o))
                }),
                _ => false,
            };
        if pending {
            state.push_str(" · Update pending");
        }
        let row = json!({
            "installed":entry.installed.is_some(), "fit":advice.label,"usage":advice.detail,
            "blocked":advice.blocked,"id":entry.id(),"name":entry.name(),"detail":entry.description(),
            "input":kind == Some(Kind::Remote), "state":state,"source":origin,"actions":actions,
            "setupReady":setup
        });
        if is_bridge {
            bridge = row;
        } else {
            rows.push(row);
        }
    }
    if !hub.update_pending(PS3_BD_REMOTE_ID) {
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
                rows.push(json!({"installed":false,"id":PS3_BD_REMOTE_ID,"name":"PS3 Blu-ray remote","detail":"Use Bluetooth to control your devices and activities.","input":true,"state":"Bundled","source":"","actions":[plan]}));
            }
        }
    }
    Ok(
        json!({"rows":rows, "bridge":bridge, "storage":hub.storage_usage(), "memory":hub.resources.memory_usage()}),
    )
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

#[test]
fn native_shelf_withholds_install_on_storage_shortage() {
    let v = catalog(
        &json!({"hub":{"plugins":[],"platform":"v4","ipv6_available":true,
        "storage":{"total_bytes":1048576,"free_bytes":1}},
        "system":{"mem_total_kb":32768,"mem_available_kb":1024}}),
    )
    .unwrap();
    assert!(v["memory"].as_str().unwrap().contains("1.0 MB available"));
    let apple = v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "apple-tv")
        .unwrap();
    assert_eq!(apple["fit"], "Not enough space");
    assert_eq!(apple["actions"], json!([]));
}

#[test]
fn duplicate_installed_ids_cannot_offer_write_plans() {
    // The release library intentionally collapses overlapping offers. Installed
    // rows must be checked before that merge or one could hide the other.
    for id in ["local-only", "apple-tv", PS3_BD_REMOTE_ID, "harmony-matter"] {
        let first = json!({"id":id, "name":"First", "version":"1.0.0"});
        let second = json!({"id":id, "name":"Other", "version":"2.0.0"});
        for plugins in [
            json!([first, first]),
            json!([first, second]),
            json!([second, first]),
        ] {
            let request = json!({"hub":{"plugins":plugins, "bundled":[PS3_BD_REMOTE_ID]}});
            assert!(catalog(&request).is_err(), "ambiguous inventory for {id}");
            assert!(serde_json::from_value::<OnHub>(request["hub"].clone()).is_err());
        }
    }
}

#[test]
fn bridge_is_separate_and_only_a_verified_install_can_pair() {
    let mut request = json!({"hub":{"platform":"v4","ipv6_available":true,"plugins":[]}});
    let v = catalog(&request).unwrap();
    assert_eq!(v["bridge"]["id"], p::matter::MATTER_ID);
    assert!(!v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["id"] == p::matter::MATTER_ID));
    assert_eq!(v["bridge"]["setupReady"], false);
    assert_eq!(v["bridge"]["actions"][0]["route"], "plugins/install");
    request["hub"]["plugins"] = json!([{
        "id":p::matter::MATTER_ID,"name":"Bridge","version":"0.3.1","enabled":true,
        "manifest":{"fork_source":true}
    }]);
    let installed = catalog(&request).unwrap();
    assert_eq!(installed["bridge"]["setupReady"], true);
    assert!(!installed["bridge"]["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["title"] == "Remove"));
    for field in ["enabled", "compatible", "update_pending", "source"] {
        let mut changed = request.clone();
        let plugin = &mut changed["hub"]["plugins"][0];
        match field {
            "source" => plugin["manifest"]["fork_source"] = json!(false),
            "update_pending" => plugin[field] = json!(true),
            _ => plugin[field] = json!(false),
        }
        assert_eq!(
            catalog(&changed).unwrap()["bridge"]["setupReady"],
            false,
            "{field}"
        );
    }
}

#[test]
fn bridge_write_needs_both_receipt_and_inventory() {
    let before = json!({"hub":{"platform":"v4","ipv6_available":true,"plugins":[]}});
    let row = &catalog(&before).unwrap()["bridge"];
    let offer = p::built_in()
        .into_iter()
        .find(|o| o.id == p::matter::MATTER_ID)
        .unwrap();
    let mut request = json!({"hub":before["hub"],"check":{
        "phase":"readback","id":p::matter::MATTER_ID,"before":before,
        "plan":row["actions"][0],"receipt":{"ok":true}
    }});
    assert!(catalog(&request).is_err());
    request["hub"]["plugins"] = json!([{
        "id":p::matter::MATTER_ID,"name":"Bridge","version":offer.version,"enabled":true,
        "running":true,"manifest":{"fork_source":true}
    }]);
    assert!(catalog(&request).is_ok());
    for receipt in [
        json!({}),
        json!({"ok":1}),
        json!({"ok":true,"error":"busy"}),
    ] {
        let mut changed = request.clone();
        changed["check"]["receipt"] = receipt;
        assert!(catalog(&changed).is_err());
    }
    request["hub"]["plugins"][0]["version"] = json!("0.0.1");
    assert!(catalog(&request).is_err());
}

#[test]
fn recheck_and_verify_bundled_and_removed_plugins() {
    let id = PS3_BD_REMOTE_ID;
    let before = json!({"hub":{"bundled":[id],"plugins":[]}});
    let mut request =
        json!({"hub":before["hub"],"check":{"id":id,"before":before,"phase":"preflight"}});
    assert!(catalog(&request).is_ok());
    request["hub"]["plugins"] =
        json!([{"id":id,"name":"Handset","version":"1.0.0","enabled":true,"running":true}]);
    assert!(catalog(&request).is_err());
    request["check"]["phase"] = json!("readback");
    request["check"]["plan"] = plan(
        api::activate_bundled(id, p::BundledAction::Restore),
        "Restore",
    );
    request["check"]["receipt"] = json!({"ok":true});
    assert!(catalog(&request).is_ok());
    request["check"]["before"]["hub"] = request["hub"].clone();
    request["check"]["plan"] = plan(api::remove(id), "Remove");
    assert!(catalog(&request).is_err());
    request["hub"]["plugins"] = json!([]);
    assert!(catalog(&request).is_ok());
}
