//! Stateless Mac adapter to the plugin setup rules shared with the desktop app, and the rules for
//! changing the plugin settings of a saved device. The view owns the snapshots until the final
//! readback. Nothing here sends requests.
use hng_plugins::{
    matter::MATTER_ID,
    pair::{self, ConfigField, DeviceDefinition, Next, PairKind, PairSpec},
    release_library, Entry, Installed, OnHub,
};
use serde_json::{json, Map, Value};

type Config = Map<String, Value>;
type Result<T> = std::result::Result<T, String>;
const CHANGED: &str = "The plugin changed or stopped. Refresh and start again.";
const MOVED: &str = "This device changed on the Hub. Reload its settings and try again.";
const UNCONFIRMED: &str = "Save unconfirmed. Refresh before trying again.";
const BAD: &str = "Refresh the Hub and try again.";
const ELSEWHERE: &str = "This setting can only be changed in Hub setup.";

/// A device save copies a declared top-level key into the plugin's settings, unless the key means
/// something else to that route (http_api_devices.c). The first line is what the firmware leaves
/// out by name, the second what the same route reads for the device itself.
const RESERVED: &str = "id deviceId name type manufacturer model icon plugin config expectedPairHost commands controlPort interDeviceDelay interKeyDelay holdInterKeyDelay defaultInterDeviceDelay powerOnDelay pressMinRepeats repeatPerHold isPowerAlwaysOn mqttEnabled mqttTopic mqttPulseMs bdaddr btHost btAutoReconnect btReconnectDurationSec btReconnectDelaySec btTriggerDeviceId btTriggerCommandName btVendorId btProductId btName powerOnSequence powerOffSequence netHost netPort netTls netTlsVerify netTimeoutMs httpHeaders httpAuthType httpUser httpPassword httpToken stateSource stateProbe inputs \
hideOnRemote hideInDevicesTab http tcp transports plugins inputSwitching";

fn is_host(key: &str) -> bool {
    matches!(key, "host" | "ip_address")
}
fn is_port(key: &str) -> bool {
    key == "port" || key.ends_with("_port")
}
/// Some plugins declare the key their pairing made as plain text.
fn secret(f: &ConfigField) -> bool {
    let key = f.key.to_ascii_lowercase();
    f.secret()
        || [
            "token",
            "secret",
            "password",
            "psk",
            "credential",
            "api_key",
            "regist_key",
            "client_key",
        ]
        .iter()
        .any(|word| key.contains(word))
        || ["private_key", "access_key", "auth_key", "pairing_key", "secret_key", "passcode"]
            .iter()
            .any(|word| key.contains(word))
}
fn on(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => s == "1" || s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => (f as i64).to_string(),
            _ => n.to_string(),
        },
        other => other.to_string(),
    }
}
fn shown(f: &ConfigField, v: Option<&Value>) -> String {
    let v = v.or(f.default.as_ref()).unwrap_or(&Value::Null);
    if f.kind == "boolean" {
        on(v).to_string()
    } else {
        text(v)
    }
}
fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}
/// Today's firmware sends plugin settings as stored. Later ones may hide a secret, as they do for
/// the credentials of HTTP devices: such a value is never sent back or taken for a real one.
fn masked(config: &Config, key: &str) -> bool {
    let mut chars = key.chars();
    let flag = chars.next().map_or(String::new(), |c| {
        format!("has{}{}", c.to_ascii_uppercase(), chars.as_str())
    });
    match config.get(key) {
        Some(Value::String(s)) if !s.is_empty() => s.chars().all(|c| "*•●".contains(c)),
        _ => config.get(&flag) == Some(&json!(true)),
    }
}

fn clean(mut d: DeviceDefinition) -> DeviceDefinition {
    d.config_fields.retain(|f| !f.key.is_empty());
    for f in &mut d.config_fields {
        f.kind = f.kind.to_ascii_lowercase();
        if f.label.trim().is_empty() {
            f.label = f.key.clone();
        }
    }
    d
}
fn installed(raw: &Value, id: &str) -> Result<Entry> {
    let hub = OnHub::inventory(raw).map_err(|_| BAD)?;
    if hub.update_pending(id) {
        return Err("Finish the pending plugin update first.".into());
    }
    release_library(vec![], &hub)
        .into_iter()
        .find(|e| e.installed.as_ref().is_some_and(|i| i.id == id))
        .ok_or_else(|| "This plugin isn’t installed on the Hub.".into())
}
/// Whether the generic form can set up this plugin.
pub fn ready(hub: &OnHub, entry: &Entry) -> bool {
    !matches!(entry.id(), "apple-tv" | MATTER_ID)
        && hub.active(entry.id())
        && entry.device_setup().is_some()
        && !unknown_pairing(entry)
}
fn unknown_pairing(entry: &Entry) -> bool {
    entry
        .installed
        .as_ref()
        .and_then(|i| i.manifest.as_ref()?.pairing.as_ref())
        .is_some_and(|s| s.supported && s.kind == PairKind::Unknown)
}
fn plugin(raw: &Value, id: &str) -> Result<Installed> {
    let hub = OnHub::inventory(raw).map_err(|_| BAD)?;
    let entry = installed(raw, id)?;
    if unknown_pairing(&entry) {
        return Err("This plugin pairs in its own way. Set it up in Hub setup.".into());
    }
    if !ready(&hub, &entry) {
        return Err("Turn on and start this plugin before setting it up.".into());
    }
    entry.installed.ok_or_else(|| CHANGED.into())
}

fn check(f: &ConfigField, raw: &str) -> Result<()> {
    let value = raw.trim();
    let name = &f.label;
    if value.len() > 1024 || raw.chars().any(char::is_control) {
        return Err(format!(
            "Check {name}. It’s too long or has unusual characters."
        ));
    }
    if value.is_empty() {
        return Ok(());
    }
    if f.kind == "number" && !value.parse::<f64>().is_ok_and(f64::is_finite) {
        return Err(format!("Enter a number for {name}."));
    }
    if is_port(&f.key) && !value.parse::<u16>().is_ok() {
        return Err(format!("Enter a port from 1 to 65535 for {name}."));
    }
    if is_host(&f.key) && value.contains(char::is_whitespace) {
        return Err(format!("Check {name}. An address has no spaces."));
    }
    if secret(f) && value.chars().all(|c| "*•●".contains(c)) {
        return Err(format!("Enter the real value for {name}."));
    }
    Ok(())
}
fn typed(i: &Value) -> Config {
    i["typed"].as_object().cloned().unwrap_or_default()
}
/// The settings as typed, with what the pairing found where the person kept it.
fn config(i: &Value, d: &DeviceDefinition) -> Result<Config> {
    let typed = typed(i);
    let entry = |f: &ConfigField| {
        typed
            .get(&f.key)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let mut rows = vec![];
    for f in &d.config_fields {
        check(f, entry(f))?;
        rows.push((f.key.clone(), entry(f).to_owned()));
    }
    let mut config = d.config(&rows);
    for f in &d.config_fields {
        // spaces can be part of a password
        if f.kind == "password" && !entry(f).trim().is_empty() {
            config.insert(f.key.clone(), json!(entry(f)));
        }
        if let Some(found) = i["found"].get(&f.key) {
            if text(found) == entry(f) {
                config.insert(f.key.clone(), found.clone());
            }
        }
    }
    Ok(config)
}
fn need(fields: Vec<&ConfigField>, config: &Config) -> Result<()> {
    match fields.iter().find(|f| !config.contains_key(&f.key)) {
        Some(f) => Err(format!("Enter {} to continue.", f.label)),
        None => Ok(()),
    }
}
fn host(d: &DeviceDefinition, spec: &PairSpec, config: &Config) -> Result<String> {
    let host = d
        .host_field()
        .and_then(|f| config.get(&f.key))
        .map(text)
        .unwrap_or_default();
    if spec.needs_host() && host.is_empty() {
        return Err("Enter the device’s address to pair.".into());
    }
    // the Hub cuts a longer one
    if host.len() > 63 {
        return Err("Use an address of up to 63 characters.".into());
    }
    Ok(host)
}
fn field(f: &ConfigField, value: String, essential: bool, required: bool) -> Value {
    json!({"key":f.key, "label":f.label, "kind":f.kind, "placeholder":f.placeholder,
        "value":value, "secret":secret(f), "essential":essential, "required":required,
        "saved":false, "editable":true})
}

/// The plugins of a device, the one its plain settings belong to first.
fn plugins_of(d: &Value) -> Vec<String> {
    let id = d["plugin"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| s.strip_prefix("plugin:").unwrap_or(s))
        .or_else(|| d["type"].as_str()?.strip_prefix("plugin:"));
    let mut ids: Vec<String> = id.map(str::to_owned).into_iter().collect();
    if combined(d) {
        for key in d["plugins"].as_object().into_iter().flat_map(Map::keys) {
            if !ids.contains(key) {
                ids.push(key.clone());
            }
        }
    }
    ids
}
fn combined(d: &Value) -> bool {
    d["type"] == "Combined"
}
fn rows(raw: &Value) -> Result<&Vec<Value>> {
    raw["devices"].as_array().ok_or_else(|| BAD.into())
}
fn device<'a>(raw: &'a Value, id: &str) -> Result<&'a Value> {
    let mut found = rows(raw)?.iter().filter(|d| text(&d["id"]) == id);
    match (found.next(), found.next()) {
        (Some(d), None) if !id.is_empty() => Ok(d),
        _ => Err(MOVED.into()),
    }
}
fn settings(d: &Value) -> Config {
    d["config"].as_object().cloned().unwrap_or_default()
}
/// Why the settings of this plugin cannot be saved without touching others.
fn locked(d: &Value, id: &str, def: &DeviceDefinition) -> Option<&'static str> {
    if !combined(d) {
        return None;
    }
    if plugins_of(d).first().map(String::as_str) != Some(id) || d["plugin"].as_str() != Some(id) {
        // plain keys always go to the main plugin, and would replace this one's settings
        return Some("The Hub can’t change these separately here. Use Hub setup.");
    }
    let main = settings(d);
    let kept = d["plugins"][id].as_object().is_none_or(|own| {
        own.iter().all(|(k, v)| match main.get(k) {
            Some(m) => same(m, v),
            None => def.config_fields.iter().any(|f| {
                f.key == *k && (text(v).is_empty() || shown(f, Some(v)) == shown(f, None))
            }),
        })
    });
    (!kept).then_some("The Hub has two versions of these settings. Use Hub setup.")
}
fn editable(d: &DeviceDefinition, f: &ConfigField) -> bool {
    !RESERVED.split(' ').any(|r| r.eq_ignore_ascii_case(&f.key))
        && d.config_fields.iter().filter(|o| o.key == f.key).count() == 1
}
fn section(plugins: &Value, d: &Value, id: &str) -> Value {
    let name = |i: Option<&Installed>| {
        i.map(|i| {
            i.device_definition
                .as_ref()
                .map(|d| d.display_name.clone())
                .filter(|n| !n.trim().is_empty())
                .unwrap_or(i.name.clone())
        })
        .unwrap_or_else(|| id.to_owned())
    };
    let entry = match installed(plugins, id) {
        Ok(e) => e,
        Err(why) => {
            return json!({"id":id,"name":name(None),"fields":[],"locked":why,"pairs":false})
        }
    };
    let i = entry.installed.as_ref();
    let def = clean(
        i.and_then(|i| i.device_definition.clone())
            .unwrap_or_default(),
    );
    let spec = i.and_then(Installed::pairing);
    let stored = if plugins_of(d).first().map(String::as_str) == Some(id) {
        settings(d)
    } else {
        d["plugins"][id].as_object().cloned().unwrap_or_default()
    };
    let locked = locked(d, id, &def);
    let fields: Vec<Value> = def
        .config_fields
        .iter()
        .map(|f| {
            let known = stored.get(&f.key);
            let kept = secret(f)
                && (masked(&stored, &f.key) || known.is_some_and(|v| !text(v).is_empty()));
            // a stored secret never leaves this function
            let value = if secret(f) {
                String::new()
            } else {
                shown(f, known)
            };
            let mut row = field(f, value, f.essential(spec), false);
            row["saved"] = json!(kept);
            row["editable"] = json!(locked.is_none() && editable(&def, f));
            if locked.is_none() && !editable(&def, f) {
                row["note"] = json!(ELSEWHERE);
            }
            row
        })
        .collect();
    json!({"id":id,"name":name(i),"fields":fields,"locked":locked,
        "pairs":pair::must_pair(spec)})
}
/// What the save sends: the changed settings only, as plain keys the Hub merges itself. Everything
/// else, with every secret and unknown key, stays on the Hub and never passes through here.
fn changes(i: &Value, d: &Value, id: &str, def: &DeviceDefinition) -> Result<Config> {
    let stored = settings(d);
    let typed = typed(i);
    let mut out = Config::new();
    for (key, value) in &typed {
        let raw = value.as_str().ok_or(BAD)?;
        let f = def
            .config_fields
            .iter()
            .find(|f| f.key == *key)
            .ok_or(CHANGED)?;
        let before = shown(f, stored.get(key));
        if secret(f) {
            if raw.trim().is_empty() {
                continue;
            }
        } else if raw == before || raw.trim() == before.trim() {
            continue;
        }
        if locked(d, id, def).is_some() || !editable(def, f) {
            return Err(ELSEWHERE.into());
        }
        check(f, raw)?;
        if is_host(key) && raw.trim().is_empty() {
            return Err(format!("Enter {} to continue.", f.label));
        }
        // the Hub would keep the empty text in place of a number
        if f.kind == "number" && f.default.is_none() && raw.trim().is_empty() {
            return Err(format!("Enter a number for {}.", f.label));
        }
        let one = DeviceDefinition {
            config_fields: vec![f.clone()],
            ..Default::default()
        };
        let value = if f.kind == "password" {
            json!(raw)
        } else {
            one.config(&[(key.clone(), raw.to_owned())])
                .remove(key)
                // the Hub fills in the same for a field it is not given
                .or_else(|| f.default.clone())
                .unwrap_or_else(|| json!(""))
        };
        if !(value.is_string() || value.is_number() || value.is_boolean()) {
            return Err(ELSEWHERE.into());
        }
        if !stored.get(key).is_some_and(|old| same(old, &value)) {
            out.insert(key.clone(), value);
        }
    }
    Ok(out)
}
/// The definition a saved device's plugin has now. It may be stopped: only its manifest is used.
fn definition(i: &Value, id: &str) -> Result<DeviceDefinition> {
    let read = |raw: &Value| -> Result<(String, Option<DeviceDefinition>)> {
        let p = installed(raw, id)?.installed.ok_or(CHANGED)?;
        Ok((p.version, p.device_definition))
    };
    let before = read(&i["plugins"])?;
    if read(&i["currentPlugins"])? != before {
        return Err("The plugin changed. Reload its settings and try again.".into());
    }
    before.1.map(clean).ok_or_else(|| CHANGED.into())
}

pub fn render(i: &Value) -> Result<Value> {
    let get = |k: &str| i[k].as_str().unwrap_or_default();
    let op = get("op");
    let id = get("id");
    match op {
        "edit" => {
            let d = device(&i["before"], get("deviceId"))?;
            let ids = if d["type"] == "HomeAssistant" {
                vec![]
            } else {
                plugins_of(d)
            };
            return Ok(json!({"sections":ids.iter()
                .filter(|p| *p != MATTER_ID)
                .map(|p| section(&i["plugins"], d, p)).collect::<Vec<_>>()}));
        }
        "change" | "changed" => {
            let before = device(&i["before"], get("deviceId"))?;
            let def = definition(i, id)?;
            let sent = changes(i, before, id, &def)?;
            if sent.is_empty() {
                return Err("There’s nothing to save.".into());
            }
            let now = device(&i["current"], get("deviceId")).map_err(|_| {
                if op == "change" {
                    MOVED
                } else {
                    UNCONFIRMED
                }
            })?;
            if op == "change" {
                for key in ["config", "plugin", "plugins", "type", "name"] {
                    if before.get(key) != now.get(key) {
                        return Err(MOVED.into());
                    }
                }
                let mut body = Config::from_iter([
                    ("deviceId".to_owned(), json!(get("deviceId"))),
                    ("plugin".to_owned(), json!(id)),
                ]);
                // Lets the Hub refuse the save if the device was replaced after this check.
                if let Some(host) = now["config"]["host"].as_str().filter(|h| !h.is_empty()) {
                    body.insert("expectedPairHost".into(), json!(host));
                }
                body.extend(sent);
                return Ok(json!({"body":Value::Object(body).to_string()}));
            }
            let (old, new) = (settings(before), settings(now));
            let kept = old
                .iter()
                .filter(|(k, _)| !sent.contains_key(*k))
                .all(|(k, v)| new.get(k).is_some_and(|n| same(n, v)));
            let saved = sent.iter().all(|(k, v)| {
                new.get(k).is_some_and(|n| same(n, v))
                    || (def.config_fields.iter().any(|f| f.key == *k && secret(f))
                        && masked(&new, k))
            });
            if pair::read_saved(200, i["receipt"].to_string().as_bytes())
                .ok()
                .as_deref()
                != Some(get("deviceId"))
                || !kept
                || !saved
                || plugins_of(before) != plugins_of(now)
                || text(&before["name"]) != text(&now["name"])
            {
                return Err(UNCONFIRMED.into());
            }
            return Ok(json!({"confirmed":true}));
        }
        _ => {}
    }

    let item = plugin(&i["plugins"], id)?;
    if op != "form" && op != "answer" && plugin(&i["currentPlugins"], id)? != item {
        return Err(CHANGED.into());
    }
    let def = clean(item.device_definition.clone().ok_or(CHANGED)?);
    let spec = item.pairing();
    let required = pair::required(&def, spec);
    match op {
        "form" => {
            let fields: Vec<Value> = def
                .config_fields
                .iter()
                .map(|f| {
                    // a default secret is the plugin's own, not the person's
                    let value = if secret(f) {
                        String::new()
                    } else {
                        shown(f, None)
                    };
                    let must = required.iter().any(|r| r.key == f.key);
                    field(f, value, must || f.essential(spec), must)
                })
                .collect();
            Ok(json!({
                "name": Some(def.display_name.trim()).filter(|n| !n.is_empty()).unwrap_or(&item.name),
                "fields": fields, "hint": item.output_hint(),
                "pairing": spec.map(|s| json!({
                    "kind": match s.kind {
                        PairKind::Confirm => "confirm", PairKind::Listen => "listen", _ => "pin",
                    },
                    "title": s.title, "button": s.button_label, "description": s.description,
                    "instructions": s.instructions, "prompt": s.prompt,
                    "pinLength": s.pin_length, "must": pair::must_pair(spec)
                }))
            }))
        }
        "start" | "pin" => {
            let spec = spec.ok_or(CHANGED)?;
            let config = config(i, &def)?;
            if spec.kind != PairKind::Listen {
                need(required, &config)?;
            }
            let host = host(&def, spec, &config)?;
            let call = if op == "pin" {
                let code = get("code").trim();
                if code.is_empty()
                    || code.len() > 31
                    || !code.bytes().all(|b| b.is_ascii_graphic())
                    || spec.pin_length.is_some_and(|n| code.len() != n as usize)
                {
                    return Err("Check the code and try again.".into());
                }
                pair::pin(id, spec, &host, code)
            } else {
                pair::start(id, spec, &host)
            };
            Ok(json!({"body":call.body, "wait":spec.wait_s(None).min(122)}))
        }
        "status" => Ok(json!({"body":pair::status(id).body})),
        "answer" => {
            let spec = spec.ok_or(CHANGED)?;
            let answer = pair::read(200, i["answer"].to_string().as_bytes()).map_err(|_| BAD)?;
            Ok(
                match pair::next(spec.kind, &answer, i["submitted"] == true) {
                    Next::EnterCode => json!({"next":"code"}),
                    Next::Wait => {
                        json!({"next":"wait","wait":spec.wait_s(answer.timeout_s).min(122)})
                    }
                    // The plugin's sentence may quote its settings, so it is not shown.
                    Next::Failed(_) => json!({"next":"failed"}),
                    Next::Done(mut found) => {
                        found.retain(|k, v| {
                            k != "pin"
                                && (v.is_string() || v.is_number() || v.is_boolean())
                                && def.config_fields.iter().any(|f| f.key == *k)
                        });
                        let filled: Config = found
                            .iter()
                            .map(|(k, v)| (k.clone(), json!(text(v))))
                            .collect();
                        json!({"next":"done","found":found,"filled":filled})
                    }
                },
            )
        }
        "save" | "verify" => {
            if pair::must_pair(spec) && i["paired"] != true {
                return Err("Pair the device first.".into());
            }
            let config = config(i, &def)?;
            need(required, &config)?;
            let name = get("name").trim();
            if name.is_empty()
                || name.len() > 255
                || name
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '<' | '>'))
            {
                return Err("Enter a valid device name.".into());
            }
            let before = rows(&i["before"])?;
            if op == "save" {
                if before.iter().any(|d| {
                    d["name"]
                        .as_str()
                        .is_some_and(|n| n.trim().to_lowercase() == name.to_lowercase())
                }) {
                    return Err("You already have a device with that name. Choose another.".into());
                }
                return Ok(json!({"body":pair::save_device(id, &def, name, &config).body}));
            }
            let new = pair::read_saved(200, i["receipt"].to_string().as_bytes())
                .map_err(|_| UNCONFIRMED)?;
            let after = device(&i["current"], &new).map_err(|_| UNCONFIRMED)?;
            let stored = settings(after);
            let kept = config
                .iter()
                .all(|(k, v)| stored.get(k).is_some_and(|s| same(s, v)) || masked(&stored, k));
            if before.iter().any(|d| text(&d["id"]) == new)
                || after["name"] != name
                || plugins_of(after) != [id]
                || !kept
            {
                return Err(UNCONFIRMED.into());
            }
            Ok(json!({"confirmed":true}))
        }
        _ => Err(BAD.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hub() -> Value {
        json!({"plugins":[
            {"id":"tv","name":"TV plugin","version":"1.0.0","enabled":true,"running":true,
             "manifest":{"pairing":{"type":"pin_display","pin_length":6}},
             "device_definition":{"display_name":"Android TV","config_fields":[
                {"key":"host","label":"Address","type":"string"},
                {"key":"port","label":"Port","type":"Number","default":6466},
                {"key":"cert_token","label":"Certificate (auto-filled by pairing)","type":"string"},
                {"key":"wake","label":"Wake","type":"Boolean","default":true},
                {"key":"model","label":"Model","type":"string","default":"x"}],
              "default_commands":[{"name":"Home","keyCode":"PLUGIN:tv:Home"}]}},
            {"id":"psk","name":"Bravia","version":"1.0.0","enabled":true,"running":true,
             "device_definition":{"config_fields":[
                {"key":"host","label":"Address"},{"key":"psk","label":"Key","type":"password"}]}}
        ]})
    }
    fn stored() -> Value {
        json!({"devices":[{"id":7,"name":"Den TV","type":"plugin:tv","plugin":"tv","config":{
            "host":"tv.local","port":6466,"cert_token":"SECRET","wake":"1","model":"x","extra":{"a":1}}}]})
    }
    fn run(mut v: Value, more: Value) -> Result<Value> {
        for (k, x) in more.as_object().unwrap() {
            v[k] = x.clone();
        }
        render(&v)
    }
    fn body(v: Value) -> Value {
        serde_json::from_str(v["body"].as_str().unwrap()).unwrap()
    }
    fn edit() -> Value {
        json!({"op":"change","id":"tv","deviceId":"7","plugins":hub(),"currentPlugins":hub(),
            "before":stored(),"current":stored()})
    }

    #[test]
    fn form_and_pairing_steps() {
        let base = json!({"id":"tv","plugins":hub(),"currentPlugins":hub(),"before":stored()});
        let form = run(base.clone(), json!({"op":"form"})).unwrap();
        assert_eq!(form["name"], "Android TV");
        assert_eq!(form["pairing"]["pinLength"], 6);
        let show = |i: usize, k: &str| form["fields"][i][k].clone();
        assert_eq!(
            (show(0, "essential"), show(0, "required")),
            (json!(true), json!(true))
        );
        assert_eq!(
            (show(1, "essential"), show(1, "value")),
            (json!(false), json!("6466"))
        );
        assert_eq!(
            (show(3, "kind"), show(3, "value")),
            (json!("boolean"), json!("true"))
        );
        assert_eq!(show(2, "secret"), true);

        assert!(run(base.clone(), json!({"op":"start","typed":{}})).is_err());
        let typed = json!({"host":" tv.local ","port":"70000","wake":"false"});
        assert!(run(base.clone(), json!({"op":"start","typed":typed})).is_err());
        let typed = json!({"host":" tv.local ","port":"6467","wake":"false"});
        let start = run(base.clone(), json!({"op":"start","typed":typed})).unwrap();
        assert_eq!(
            body(start),
            json!({"id":"tv","action":"start","host":"tv.local"})
        );
        assert!(run(base.clone(), json!({"op":"pin","typed":typed,"code":"12"})).is_err());
        let pin = run(
            base.clone(),
            json!({"op":"pin","typed":typed,"code":"ab12cd"}),
        )
        .unwrap();
        assert_eq!(body(pin)["pin"], "AB12CD");

        let answer = |a: Value, sent: bool| {
            run(
                base.clone(),
                json!({"op":"answer","answer":a,"submitted":sent}),
            )
            .unwrap()
        };
        assert_eq!(
            answer(json!({"ok":true,"stage":"need_pin"}), false)["next"],
            "code"
        );
        assert_eq!(
            answer(json!({"ok":true,"stage":"need_pin"}), true)["next"],
            "failed"
        );
        let failed = answer(
            json!({"ok":false,"stage":"error","message":"token abc"}),
            true,
        );
        assert!(!failed.to_string().contains("abc"));
        let done = answer(
            json!({"ok":true,"stage":"done","config":{"cert_token":"K","pin":"1","odd":2}}),
            true,
        );
        assert_eq!(done["found"], json!({"cert_token":"K"}));

        let mut save = json!({"op":"save","name":"Den tv","typed":typed,"found":done["found"]});
        assert!(run(base.clone(), save.clone())
            .unwrap_err()
            .contains("Pair"));
        save["paired"] = json!(true);
        assert!(run(base.clone(), save.clone())
            .unwrap_err()
            .contains("name"));
        save["name"] = json!("Bedroom");
        save["typed"]["cert_token"] = json!("K");
        let sent = body(run(base.clone(), save.clone()).unwrap());
        let config: Value = serde_json::from_str(sent["config"].as_str().unwrap()).unwrap();
        assert_eq!(
            config,
            json!({"host":"tv.local","port":6467,"wake":false,"cert_token":"K"})
        );
        let mut after = stored();
        after["devices"].as_array_mut().unwrap().push(
            json!({"id":"8","name":"Bedroom","plugin":"tv","type":"plugin:tv","config":config}),
        );
        save["op"] = json!("verify");
        save["receipt"] = json!({"ok":true,"deviceId":"8"});
        save["current"] = after.clone();
        assert!(run(base.clone(), save.clone()).is_ok());
        after["devices"][1]["config"]["host"] = json!("other");
        save["current"] = after;
        assert_eq!(run(base.clone(), save).unwrap_err(), UNCONFIRMED);

        let mut changed = hub();
        changed["plugins"][0]["version"] = json!("2.0.0");
        assert!(run(
            base,
            json!({"op":"start","typed":typed,"currentPlugins":changed})
        )
        .is_err());
    }

    #[test]
    fn unknown_pairing_and_special_plugins_are_left_alone() {
        let mut raw = hub();
        raw["plugins"][0]["manifest"]["pairing"]["type"] = json!("dance");
        assert!(run(json!({"op":"form","id":"tv","plugins":raw}), json!({})).is_err());
        raw["plugins"][0]["id"] = json!("apple-tv");
        assert!(run(
            json!({"op":"form","id":"apple-tv","plugins":raw}),
            json!({})
        )
        .is_err());
        let mut raw = hub();
        raw["plugins"][0]["running"] = json!(false);
        assert!(run(json!({"op":"form","id":"tv","plugins":raw}), json!({})).is_err());
    }

    #[test]
    fn keys_that_unlock_something_are_hidden() {
        for (key, hidden) in [
            ("private_key", true),
            ("PAIRING_KEY", true),
            ("remote_access_key", true),
            ("keyboard", false),
            ("key_delay", false),
        ] {
            let f: ConfigField =
                serde_json::from_value(json!({"key":key,"label":key,"type":"text"})).unwrap();
            assert_eq!(secret(&f), hidden, "{key}");
        }
    }

    #[test]
    fn only_changed_settings_are_sent_and_secrets_stay_hidden() {
        let form = run(edit(), json!({"op":"edit"})).unwrap();
        assert!(!form.to_string().contains("SECRET"));
        let fields = &form["sections"][0]["fields"];
        assert_eq!(fields[2]["saved"], true);
        assert_eq!(fields[3]["value"], "true");
        assert_eq!(
            fields[4]["editable"], false,
            "model is a key of the device itself"
        );

        let same =
            json!({"host":"tv.local","port":"6466","cert_token":"","wake":"true","model":"x"});
        assert!(run(edit(), json!({"typed":same}))
            .unwrap_err()
            .contains("nothing"));
        let mut typed = same.clone();
        typed["port"] = json!("6467");
        let sent = run(edit(), json!({"typed":typed})).unwrap();
        assert!(!sent.to_string().contains("SECRET"));
        assert_eq!(
            body(sent),
            json!({"deviceId":"7","plugin":"tv","expectedPairHost":"tv.local","port":6467})
        );
        typed["port"] = json!("");
        typed["wake"] = json!("false");
        typed["cert_token"] = json!("NEW");
        let sent = body(run(edit(), json!({"typed":typed})).unwrap());
        assert_eq!(sent["port"], Value::Null, "the default is what it has");
        assert_eq!(
            (&sent["wake"], &sent["cert_token"]),
            (&json!(false), &json!("NEW"))
        );
        for (key, value) in [
            ("cert_token", "••••"),
            ("host", ""),
            ("port", "x"),
            ("model", "y"),
        ] {
            let mut bad = same.clone();
            bad[key] = json!(value);
            assert!(run(edit(), json!({"typed":bad})).is_err(), "{key}");
        }
    }

    #[test]
    fn a_stale_or_lost_change_is_not_confirmed() {
        let typed = json!({"port":"6467"});
        for (key, value) in [
            ("name", json!("New")),
            ("config", json!({"host":"b"})),
            ("plugin", json!("psk")),
        ] {
            let mut now = stored();
            now["devices"][0][key] = value;
            assert_eq!(
                run(edit(), json!({"typed":typed,"current":now})).unwrap_err(),
                MOVED
            );
        }
        assert!(run(edit(), json!({"typed":typed,"current":{"devices":[]}})).is_err());
        let receipt = json!({"ok":true,"deviceId":"7"});
        let done = |now: &Value| {
            run(
                edit(),
                json!({"op":"changed","typed":typed,"current":now,"receipt":receipt}),
            )
        };
        let mut now = stored();
        assert!(done(&now).is_err());
        now["devices"][0]["config"]["port"] = json!(6467.0);
        assert!(done(&now).is_ok());
        now["devices"][0]["config"]
            .as_object_mut()
            .unwrap()
            .remove("extra");
        assert!(done(&now).is_err(), "an unknown key was dropped");
    }

    #[test]
    fn a_masked_secret_is_kept_and_never_sent() {
        let mut raw = stored();
        raw["devices"][0]["config"]["cert_token"] = json!("********");
        let mut v = edit();
        v["before"] = raw.clone();
        v["current"] = raw.clone();
        let form = run(v.clone(), json!({"op":"edit"})).unwrap();
        assert_eq!(form["sections"][0]["fields"][2]["saved"], true);
        let sent = run(v.clone(), json!({"typed":{"port":"6467","cert_token":""}})).unwrap();
        assert!(!sent.to_string().contains('*'));
        raw["devices"][0]["config"]["cert_token"] = json!("");
        raw["devices"][0]["config"]["hasCert_token"] = json!(true);
        v["before"] = raw;
        let form = run(v, json!({"op":"edit"})).unwrap();
        assert_eq!(form["sections"][0]["fields"][2]["saved"], true);
    }

    #[test]
    fn a_combined_device_changes_only_its_main_plugin() {
        let main = json!({"host":"tv.local"});
        let mut raw = json!({"devices":[{"id":"7","name":"Den","type":"Combined","plugin":"tv",
            "config":main,"plugins":{"tv":{"host":"tv.local","port":6466,"cert_token":""},"psk":{"host":"b","psk":"S"}}}]});
        let mut v = edit();
        v["before"] = raw.clone();
        v["current"] = raw.clone();
        let form = run(v.clone(), json!({"op":"edit"})).unwrap();
        assert_eq!(form["sections"][0]["locked"], Value::Null);
        assert!(form["sections"][1]["locked"].is_string());
        assert!(run(v.clone(), json!({"typed":{"host":"c"}})).is_ok());
        assert!(run(v.clone(), json!({"id":"psk","typed":{"host":"c"}})).is_err());
        raw["devices"][0]["plugins"]["tv"]["host"] = json!("other");
        v["before"] = raw.clone();
        v["current"] = raw;
        assert!(run(v, json!({"typed":{"host":"c"}})).is_err());
    }
}
