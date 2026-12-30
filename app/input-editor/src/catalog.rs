//! Native Mac plugin rows. All write plans originate in the common catalog.
use hng_plugins::{self as p, api, Kind, OnHub, PS3_BD_REMOTE_ID};
use serde_json::{json, Value};

fn plan(call: api::Call, title: &str) -> Value {
    json!({"title":title,"route":&call.path[5..],"body":call.body})
}
/// Start, stop, restart and the switch that starts a plugin with the Hub.
fn controls(hub: &OnHub, entry: &p::Entry) -> Vec<Value> {
    let Some(i) = entry
        .installed
        .as_ref()
        .filter(|i| !hub.update_pending(&i.id))
    else {
        return vec![];
    };
    let mut offered = vec![];
    if !i.enabled {
        if i.compatible {
            offered.push(("Turn on", "enable"));
        }
    } else {
        if i.running {
            offered.extend([("Restart", "restart"), ("Stop", "stop")]);
        } else if i.compatible {
            offered.push(("Start", "start"));
        }
        offered.push(("Turn off", "disable"));
    }
    // The catalog already offers Enable for this one.
    if hub.bundled_action(&i.id).is_some() {
        offered.retain(|(_, action)| !matches!(*action, "enable" | "start"));
    }
    offered
        .into_iter()
        .map(|(title, action)| {
            json!({"title":title,"route":"plugins/action",
                "body":json!({"id":i.id,"action":action}).to_string()})
        })
        .collect()
}
/// Whether the Hub's list shows what the action asked for. `pid` tells a restart from none.
fn controlled(
    action: &str,
    old: &p::Installed,
    new: &p::Installed,
    pids: (&Value, &Value),
) -> bool {
    let state = match action {
        "start" | "restart" | "enable" => (true, true),
        "stop" => (old.enabled, false),
        "disable" => (false, false),
        _ => return false,
    };
    let mut rest = new.clone();
    (rest.enabled, rest.running) = (old.enabled, old.running);
    rest == *old
        && (new.enabled, new.running) == state
        && (action != "restart" || !pids.0.is_number() || pids.0 != pids.1)
}
fn pid<'a>(hub: &'a Value, id: &str) -> &'a Value {
    hub["plugins"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["id"] == id))
        .map_or(&Value::Null, |r| &r["pid"])
}
// These receipts belong to the Mac sheet. Never report a write as confirmed based
// solely on HTTP success. Volatile storage and RSS changes do not change identity.
fn check_transition(current: &OnHub, now: &Value, check: &Value) -> Result<(), &'static str> {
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
    if controls(&before, &entry).contains(action) {
        let body: Value =
            serde_json::from_str(action["body"].as_str().unwrap_or_default()).map_err(|_| bad)?;
        let asked = body["action"].as_str().unwrap_or_default();
        let pids = (pid(&original["hub"], id), pid(now, id));
        return match (old, new) {
            (Some(old), Some(new)) if controlled(asked, old, new, pids) => Ok(()),
            _ => Err(bad),
        };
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

fn bridge_source_allowed(installed: &p::Installed, offer: Option<&p::Offer>) -> bool {
    match offer {
        Some(o) => p::same_source(installed, o),
        None => !installed.manifest.as_ref().is_some_and(|m| {
            m.fork_source == Some(false) && m.official_source != Some(true)
        }),
    }
}

pub fn catalog(request: &Value) -> Result<Value, String> {
    let mut hub = OnHub::inventory(&request["hub"]).map_err(|_| "Invalid plugin inventory")?;
    hub.resources.system(&request["system"]);
    hub.resources.market(&request["market"]);
    let market =
        api::read_marketplace(200, request["market"].to_string().as_bytes()).unwrap_or_default();
    if let Some(check) = request.get("check") {
        check_transition(&hub, &request["hub"], check)?;
    }
    let entries = p::release_library(market, &hub);
    let official_catalog = entries
        .iter()
        .any(|e| e.offer.as_ref().is_some_and(|o| o.source == p::Source::Official));
    let mut rows = vec![];
    let mut bridge = Value::Null;
    for entry in entries {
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
                    i.compatible && i.enabled && bridge_source_allowed(i, entry.offer.as_ref())
                }),
                _ => crate::plugin_setup::ready(&hub, &entry),
            };
        if pending {
            state.push_str(" · Update pending");
        }
        let row = json!({
            "installed":entry.installed.is_some(), "fit":advice.label,"usage":advice.detail,
            "blocked":advice.blocked,"id":entry.id(),"name":entry.name(),"detail":entry.description(),
            "input":kind == Some(Kind::Remote), "state":state,"source":origin,"actions":actions,
            "setupReady":setup,"controls":controls(&hub, &entry)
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
        json!({"rows":rows, "bridge":bridge, "officialCatalog":official_catalog, "storage":hub.storage_usage(), "memory":hub.resources.memory_usage()}),
    )
}

#[cfg(test)]
fn official_market() -> Value {
    json!({"marketplace":[
        {"id":p::matter::MATTER_ID,"name":"Matter bridge","version":"0.4.0","compatible":true,
         "verified":true,"repository":p::api::OFFICIAL_CATALOG,"unpacked_bytes":2_168_993,
         "homepage":"https://github.com/Harmony-NG/harmony-ng-plugins/tree/main/harmony-matter",
         "download_url":"https://github.com/Harmony-NG/harmony-ng-plugins/releases/download/harmony-matter-v0.4.0/harmony-matter-plugin-v4-time64.tar.gz",
         "sha256":"436d211fd83ba9356d7e6455c0b2297ab2ac24d3b4039495dfb6b4c4f2d987a4"},
        {"id":"apple-tv","name":"Apple TV","version":"1.1.4","kind":"device","compatible":true,
         "verified":true,"repository":p::api::OFFICIAL_CATALOG,"unpacked_bytes":74_549,
         "homepage":"https://github.com/Harmony-NG/harmony-ng-plugins/tree/main/apple-tv",
         "download_url":"https://github.com/Harmony-NG/harmony-ng-plugins/releases/download/apple-tv-v1.1.4/apple-tv-plugin-v4-time64.tar.gz",
         "sha256":"e69db89d27fc6499e74eb55d914e705d41a2ef3cd30854068bf9c44e11eaed2d"}
    ]})
}

#[test]
fn separate_bundled_input_without_matter() {
    let v = catalog(&json!({"hub":{"plugins":[],"bundled":["ps3-bd-remote"]},"market":official_market()})).unwrap();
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
        &json!({"hub":{"plugins":[],"platform":"v4-time64","ipv6_available":true,
        "storage":{"total_bytes":1048576,"free_bytes":1}},
        "market":official_market(),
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
    let mut request = json!({"hub":{"platform":"v4-time64","ipv6_available":true,"plugins":[]},"market":official_market()});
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
    let before = json!({"hub":{"platform":"v4-time64","ipv6_available":true,"plugins":[]},"market":official_market()});
    let row = &catalog(&before).unwrap()["bridge"];
    let offer = api::read_marketplace(200, official_market().to_string().as_bytes())
        .unwrap()
        .into_iter()
        .find(|o| o.id == p::matter::MATTER_ID)
        .unwrap();
    let mut request = json!({"hub":before["hub"],"market":official_market(),"check":{
        "phase":"readback","id":p::matter::MATTER_ID,"before":before,
        "plan":row["actions"][0],"receipt":{"ok":true}
    }});
    assert!(catalog(&request).is_err());
    request["hub"]["plugins"] = json!([{
        "id":p::matter::MATTER_ID,"name":"Bridge","version":offer.version,"enabled":true,
        "running":true,"manifest":{"official_source":true,"homepage":offer.homepage}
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

#[test]
fn controls_are_offered_by_state_and_need_the_state_they_asked_for() {
    let hub = |enabled: bool, running: bool, pid: u32| {
        let mut row = json!({"id":"roku-ecp","name":"Roku","version":"1.0.0",
            "enabled":enabled,"running":running,"stopped":enabled && !running,
            "device_definition":{"config_fields":[{"key":"ip_address","label":"IP"}]}});
        if running {
            row["pid"] = json!(pid);
        }
        json!({"hub":{"plugins":[row]}})
    };
    let row = |v: &Value| {
        let rows = catalog(v).unwrap()["rows"].clone();
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == "roku-ecp")
            .unwrap()
            .clone()
    };
    let titles = |v: &Value| {
        let row = row(v);
        let all = row["controls"].as_array().unwrap().iter();
        all.map(|c| c["title"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let on = hub(true, true, 10);
    assert_eq!(row(&on)["setupReady"], true);
    assert_eq!(titles(&on), ["Restart", "Stop", "Turn off"]);
    let stopped = hub(true, false, 0);
    assert_eq!(row(&stopped)["setupReady"], false);
    assert_eq!(titles(&stopped), ["Start", "Turn off"]);
    let off = hub(false, false, 0);
    assert_eq!(titles(&off), ["Turn on"]);
    let check = |before: &Value, after: &Value, title: &str| {
        let plan = row(before)["controls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["title"] == title)
            .unwrap()
            .clone();
        let mut request = after.clone();
        request["check"] = json!({"phase":"readback","id":"roku-ecp","before":before,
            "plan":plan,"receipt":{"ok":true,"id":"roku-ecp"}});
        catalog(&request).is_ok()
    };
    assert!(check(&on, &stopped, "Stop") && !check(&on, &on, "Stop"));
    assert!(check(&on, &off, "Turn off") && !check(&on, &stopped, "Turn off"));
    assert!(check(&off, &on, "Turn on") && check(&stopped, &on, "Start"));
    assert!(check(&on, &hub(true, true, 11), "Restart") && !check(&on, &on, "Restart"));
    let mut other = stopped.clone();
    other["hub"]["plugins"][0]["version"] = json!("2.0.0");
    assert!(!check(&on, &other, "Stop"));
}
