//! Closed set of Harmony-NG operations. No agent-supplied hosts, paths or request bodies.
use crate::policy::Hub;
use hng_core::{
    hub::{discover, plugins, remotes},
    net::{self, Host, Request},
};
use serde_json::{json, Value};
use std::time::Duration;

pub type Reply = Result<Value, &'static str>;
const INVALID: &str = "Unexpected Hub response. Check the Hub version in Setup.";
const MISMATCH: &str = "Hub identity mismatch. Recheck enrollment locally.";
const OFFLINE: &str = "Hub unavailable. Check Wi-Fi and installation status in Setup.";
const BUSY: &str = "Activity or update in progress, or state unknown. No command sent.";

pub enum Operation<'a> {
    Status,
    Activities,
    Devices,
    Plugins,
    Remotes,
    Start(&'a str),
    PowerOff,
}

pub trait Api {
    fn get(&self, path: &'static str) -> Reply;
    fn post(&self, path: &'static str, body: Value) -> Reply;
}

struct Lan {
    host: Host,
    token: Option<String>,
}

impl Lan {
    fn request(&self, request: Request<'_>) -> Reply {
        let response = net::request(
            &self.host,
            net::API_PORT,
            &request.with_token(self.token.as_deref()),
            Duration::from_secs(4),
        )
        .map_err(|_| OFFLINE)?;
        match response.status {
            200..=299=>serde_json::from_slice(&response.body).map_err(|_| INVALID),
            401|403=>Err("Access denied. The owner can configure a Hub token locally. Do not ask for credentials in chat."),
            _=>Err("Hub rejected this request. Check support and permissions in Setup."),
        }
    }
}
impl Api for Lan {
    fn get(&self, path: &'static str) -> Reply {
        self.request(Request::get(path))
    }
    fn post(&self, path: &'static str, body: Value) -> Reply {
        self.request(Request::post(path, &body.to_string()))
    }
}

pub fn advertised(hub: &Hub, found: &discover::FoundHub) -> bool {
    found.address == hub.address && hub.matches_serial(&found.id)
}

pub fn run(hub: &Hub, op: Operation<'_>) -> Reply {
    authorize(hub, &op)?;
    let host = Host::parse(&hub.address.to_string()).map_err(|_| OFFLINE)?;
    let token = match &hub.token_env {
        None => None,
        Some(key) => {
            // Do not send a bearer credential blindly to an old DHCP lease.
            let found = discover::discover(discover::LISTEN);
            if !found.iter().any(|f| advertised(hub, f))
                || found
                    .iter()
                    .any(|f| f.address == hub.address && !advertised(hub, f))
            {
                return Err("Cannot confirm Hub by mDNS. No token sent.");
            }
            let token = std::env::var(key)
                .ok()
                .filter(|v| {
                    !v.is_empty() && v.len() <= 1024 && v.bytes().all(|b| b.is_ascii_graphic())
                })
                .ok_or("Missing or invalid local token variable.")?;
            Some(token)
        }
    };
    execute(hub, &Lan { host, token }, op)
}

fn authorize(hub: &Hub, op: &Operation<'_>) -> Result<(), &'static str> {
    match op {
        Operation::Start(id) if !hub.activities.contains(*id) => {
            Err("Activity not approved for this Hub.")
        }
        Operation::PowerOff if !hub.power_off => Err("Power off not approved for this Hub."),
        _ => Ok(()),
    }
}

// Project fields individually. Never forward configuration, logs, URLs, raw errors,
// tokens, radio addresses, key events, command payloads or pairing codes.
fn text(v: &Value) -> Option<String> {
    v.as_str()
        .map(|s| s.chars().filter(|c| !c.is_control()).take(96).collect())
}
fn rows<'a>(v: &'a Value, field: &str) -> Result<&'a [Value], &'static str> {
    v[field].as_array().map(Vec::as_slice).ok_or(INVALID)
}

pub(crate) fn execute(hub: &Hub, api: &impl Api, op: Operation<'_>) -> Reply {
    authorize(hub, &op)?;
    let status = api.get("/api/status")?;
    if !status["hub_id"]
        .as_str()
        .is_some_and(|id| hub.matches_serial(id))
    {
        return Err(MISMATCH);
    }
    match op {
        Operation::Status => Ok(json!({
            "verified":true, "version":text(&status["version"]), "activity":text(&status["activity"]),
            "busy":status["busy"].as_bool(), "free_kb":status["free_kb"].as_u64(),
            "uptime_sec":status["uptime_sec"].as_u64(),"update_state":text(&status["update_state"]),
            "auth_enabled":status["auth_enabled"].as_bool(),"mqtt_connected":status.pointer("/mqtt/connected").and_then(Value::as_bool)
        })),
        Operation::Activities => {
            let v = api.get("/api/activities")?;
            let activities=rows(&v,"activities")?.iter().map(|a|{
                let id=text(&a["id"]);
                json!({"id":id,"name":text(&a["name"]),"approved_for_start":id.as_ref().is_some_and(|s|hub.activities.contains(s))})
            }).collect::<Vec<_>>();
            Ok(json!({"current":text(&v["currentId"]),"activities":activities}))
        }
        Operation::Devices => {
            let v = api.get("/api/inventory")?;
            let devices = rows(&v, "devices")?
                .iter()
                .map(|d| {
                    json!({
                        "id":text(&d["id"]), "name":text(&d["name"]), "type":text(&d["type"]),
                        "manufacturer":text(&d["manufacturer"]), "model":text(&d["model"]),
                        "command_count":d["commands"].as_array().map(Vec::len)
                    })
                })
                .collect::<Vec<_>>();
            Ok(json!({"devices":devices}))
        }
        Operation::Plugins => {
            let on: plugins::OnHub = serde_json::from_value(api.get(plugins::api::on_hub().path)?)
                .map_err(|_| INVALID)?;
            let list = on
                .plugins
                .iter()
                .map(|p| {
                    json!({
                        "id":p.id,"name":p.name,"version":p.version,"enabled":p.enabled,
                        "running":p.running,"compatible":p.compatible
                    })
                })
                .collect::<Vec<_>>();
            Ok(json!({"plugins":list, "free_bytes":on.storage.map(|s|s.free_bytes)}))
        }
        Operation::Remotes => {
            let mut list = remotes::Remotes::default();
            let rf = api.get(remotes::api::rf_status().path)?;
            list.apply_rf_status(&rf);
            let bt = api.get(remotes::api::bt_status().path);
            if let Ok(v) = &bt {
                list.apply_bt_status(v);
            }
            let items=list.list().iter().map(|r|json!({
                "model":r.model.name(),"connected":r.connected,"battery_percent":r.battery.map(|b|b.percent),
                "charging":r.battery.map(|b|b.charging),"kind":format!("{:?}",r.kind)
            })).collect::<Vec<_>>();
            Ok(
                json!({"remotes":items,"rf_running":list.rf_running,"bluetooth_status_available":bt.is_ok()}),
            )
        }
        Operation::Start(_) | Operation::PowerOff => {
            if status["updating"] != false || status["busy"] != false {
                return Err(BUSY);
            }
            let current = api.get("/api/activity")?;
            if current["activity"].as_str().is_none()
                || current["busy"] != false
                || current["sending"] != false
                || current.get("queued") != Some(&Value::Null)
            {
                return Err(BUSY);
            }
            let (route, body) = match op {
                Operation::Start(id) => {
                    let list = api.get("/api/activities")?;
                    if !rows(&list, "activities")?.iter().any(|v| v["id"] == id) {
                        return Err("Approved activity not found.");
                    }
                    if current["activity"] == id {
                        return Ok(json!({"sent":false,"already_active":true}));
                    }
                    ("/api/activity", json!({"activity":id}))
                }
                Operation::PowerOff => {
                    if current["activity"] == "-1" {
                        return Ok(json!({"sent":false,"already_off":true}));
                    }
                    ("/api/poweroff", json!({}))
                }
                _ => unreachable!(),
            };
            let response = api.post(route, body).map_err(|_| {
                "Command outcome uncertain. Read status before considering another command."
            })?;
            if response["success"] != true {
                return Err("Hub did not confirm the command. Read status before retrying.");
            }
            Ok(json!({"sent":true,"state":text(&response["state"])}))
        }
    }
}
