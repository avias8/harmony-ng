//! Input settings as the Hub stores them: one profile per device and one
//! target per device in each activity. The Hub plans and sends every switch.
//! This module only checks and describes settings, it never works out key presses.
//!
//! Hubs store the names of a device's inputs in one of two places (`Shape`).
//! `settings` reads both into one form, and `save_body` writes it back.
use crate::model::{id, text};
use serde_json::{json, Value};

pub const CAPABILITY: &str = "input_switching";
pub const LIST_CAPABILITY: &str = "input_switching_list";
/// The last firmware that keeps the names inside the profile.
const LAST_WITH_NAMES_INSIDE: [u32; 3] = [4, 1, 9];
pub const MAX_INPUTS: usize = 32;
pub const MAX_TARGETS: usize = 8;
pub const MENU_DELAY: i64 = 600;
pub const STEP_DELAY: i64 = 250;
pub const DELAYS: std::ops::RangeInclusive<i64> = 100..=5000;
pub const UNSUPPORTED: &str = "This Hub’s firmware doesn’t support input switching yet. Update Harmony-NG on the Hub, then come back here. Your devices and activities keep working as they are.";
pub const READ_ONLY: &str =
    "Only a Hub administrator can change input settings. You can review them here.";
pub const TOO_MANY: &str = "An activity can set the input of up to eight devices.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Direct,
    Current,
    Fixed,
    Cycle,
}
impl Method {
    pub const ALL: [Self; 4] = [Self::Direct, Self::Current, Self::Fixed, Self::Cycle];
    pub fn key(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Current => "current",
            Self::Fixed => "fixed",
            Self::Cycle => "cycle",
        }
    }
    pub fn read(profile: &Value) -> Option<Self> {
        Self::ALL.into_iter().find(|m| profile["mode"] == m.key())
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Direct => "Direct input commands",
            Self::Current => "Source menu, opens on the current input",
            Self::Fixed => "Source menu, always opens on the first item",
            Self::Cycle => "One button that steps through inputs",
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Self::Direct => "Each input has its own command, like HDMI1. The most reliable choice when those commands work.",
            Self::Current => "The menu highlights the input you’re watching and wraps around at the end. The Hub remembers the current input.",
            Self::Fixed => "The menu starts at the same item every time, so the Hub doesn’t need to know the current input.",
            Self::Cycle => "There’s no menu. Every press moves to the next input. The Hub remembers the current input.",
        }
    }
    /// The Hub has to remember where the device is.
    pub fn tracks(self) -> bool {
        matches!(self, Self::Current | Self::Cycle)
    }
    pub fn menu(self) -> bool {
        matches!(self, Self::Current | Self::Fixed)
    }
}

fn has(status: &Value, capability: &str) -> bool {
    status["capabilities"]
        .as_array()
        .is_some_and(|list| list.iter().any(|c| c == capability))
}
pub fn supported(status: &Value) -> bool {
    has(status, CAPABILITY)
}

/// Where a Hub keeps the names of a device's inputs. Each kind of firmware
/// refuses the other's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Up to 4.1.9: in the profile, which can also list direct commands.
    #[default]
    Inside,
    /// Later: in the device's own `inputs`, each with an optional command.
    /// The profile only says how to reach an input without one.
    Listed,
}
impl Shape {
    /// The Hub says so itself. Builds from before it did are told apart by a
    /// profile they stored, then by their version.
    pub fn of(status: &Value, devices: &[Value]) -> Self {
        let says = has(status, LIST_CAPABILITY);
        Self::pick(says, text(status, "version"), devices)
    }
    pub fn pick<'a>(
        says: bool,
        firmware: &str,
        devices: impl IntoIterator<Item = &'a Value>,
    ) -> Self {
        let mut stored = devices
            .into_iter()
            .filter_map(|d| d["inputSwitching"].as_object());
        let listed = says
            || match stored.next() {
                Some(profile) => !profile.contains_key("inputs"),
                None => version(firmware) > Some(LAST_WITH_NAMES_INSIDE),
            };
        if listed {
            Self::Listed
        } else {
            Self::Inside
        }
    }
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.trim_start_matches('v').split(['.', '-', '+']);
    let mut next = || parts.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}
/// The input settings of a device in one form for both shapes: the profile
/// with its `inputs`, which are names, or on a Hub that lists them objects with
/// a name and an optional command. A list without a profile reads as `direct`.
pub fn settings(device: &Value, shape: Shape) -> Value {
    let stored = &device["inputSwitching"];
    let inside = stored
        .as_object()
        .map_or(shape == Shape::Inside, |p| p.contains_key("inputs"));
    if inside || !offered(device) {
        return stored.clone();
    }
    let list = device["inputs"].as_array().cloned().unwrap_or_default();
    if stored.is_object() {
        let mut p = stored.clone();
        p["inputs"] = json!(list);
        p
    } else if list.is_empty() {
        Value::Null
    } else {
        json!({"mode":Method::Direct.key(),"inputs":list})
    }
}
/// The fields of a device save that store these settings.
pub fn save_body(settings: &Value, shape: Shape) -> Value {
    if shape == Shape::Inside {
        return json!({"inputSwitching":settings});
    }
    let mut p = settings.clone();
    let list = p.as_object_mut().and_then(|p| p.remove("inputs"));
    if Method::read(&p) == Some(Method::Direct) {
        p = Value::Null;
    }
    json!({"inputSwitching":p,"inputs":list.unwrap_or_else(|| json!([]))})
}
pub fn input_name(input: &Value) -> Option<&str> {
    input.as_str().or_else(|| input["name"].as_str())
}
/// The command that selects this input by itself.
pub fn input_command(input: &Value, method: Option<Method>) -> Option<&str> {
    input["command"]
        .as_str()
        .or_else(|| input.as_str().filter(|_| method == Some(Method::Direct)))
}
fn input_commands(profile: &Value) -> impl Iterator<Item = &str> {
    let method = Method::read(profile);
    profile["inputs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(move |v| input_command(v, method))
}
/// Home Assistant entities are switched by Home Assistant, not by commands.
pub fn offered(device: &Value) -> bool {
    device["type"] != "HomeAssistant"
}
/// What a name says about a device: equipment with inputs to choose between,
/// something that only plays or controls, or nothing useful.
fn described(words: &str) -> Option<bool> {
    const WITHOUT: &[&str] = &[
        "appletv", "firetv", "firestick", "googletvstreamer", "tvbox", "tvstick", "iptv",
        "chromecast", "shield", "roku", "streamer", "streaming", "mediaplayer", "playstation",
        "xbox", "nintendo", "wii", "console", "bluray", "dvd", "vcr", "cdplayer", "turntable",
        "cablebox", "settop", "satellite", "satreceiver", "tivo", "dvr", "directv", "comcast",
        "xfinity", "humax", "thermostat", "airco", "projectorscreen", "projectionscreen",
        "harmonymatter", "matterbuttons", "homeassistant",
    ];
    const WITH: &[&str] = &[
        "television", "fernseher", "receiver", "reciever", "amplifier", "soundbar", "projector",
        "projektor", "beamer",
    ];
    // These win over the names above: a Roku TV is a television, and a home
    // theater has inputs even when it also plays discs.
    const SURE: &[&str] = &[
        "rokutv", "hometheat", "homecinema", "hdmiswitch", "avswitch", "videoswitch",
    ];
    let whole = plain(words);
    let has = |list: &[&str]| list.iter().any(|w| whole.contains(w));
    let parts = || words.split(|c: char| !c.is_ascii_alphanumeric());
    if has(SURE) {
        return Some(true);
    }
    // Whole words only, because an Ambilight TV is still a TV.
    let fixture = |w: &str| {
        ["light", "lights", "lamp", "blind", "blinds", "fan"]
            .iter()
            .any(|f| f.eq_ignore_ascii_case(w))
    };
    if has(WITHOUT) || parts().any(fixture) {
        return Some(false);
    }
    let word = |w: &str| {
        let w = w.to_ascii_lowercase();
        let w = w.trim_end_matches(|c: char| c.is_ascii_digit());
        w.ends_with("tv") || ["avr", "amp", "preamp", "monitor"].contains(&w)
    };
    (has(WITH) || parts().any(word)).then_some(true)
}
/// Whether to offer input setup: televisions, receivers, projectors and other
/// equipment with inputs of its own. Most devices are stored only as "IR", so
/// the name comes first and the commands decide when nothing else does.
/// A device that is already set up always qualifies. So does a hidden one,
/// because activities keep using it.
pub fn listed(device: &Value) -> bool {
    if !offered(device) {
        return false;
    }
    let own = device["plugin"].as_str().is_none_or(str::is_empty);
    let hdmi = commands(device)
        .filter(|c| looks_direct(c) && plain(c).contains("hdmi"))
        .count();
    let set_up = device["inputSwitching"].is_object()
        || device["inputs"].as_array().is_some_and(|l| !l.is_empty());
    if set_up || (own && hdmi >= 2) {
        return true;
    }
    let kind = text(device, "type");
    // The Hub website's own type names don't match its archive, so only
    // these say anything about the device.
    let kind = match plain(kind).as_str() {
        "audio" | "audioreceiver" => Some(true),
        "amplifier" | "gameconsole" | "lighting" => None,
        _ => described(kind),
    };
    let model = format!("{} {}", text(device, "manufacturer"), text(device, "model"));
    described(text(device, "name"))
        .or(kind)
        .or_else(|| described(text(device, "plugin")))
        .or_else(|| described(&model))
        .unwrap_or_else(|| has_inputs(device))
}
/// Several inputs of its own, or an input button on something without disc or
/// recorder buttons. Players can have an input button that isn't for this.
fn has_inputs(device: &Value) -> bool {
    let names: Vec<String> = commands(device).map(plain).collect();
    let any = |words: &[&str]| names.iter().any(|n| words.contains(&n.as_str()));
    let direct = commands(device).filter(|c| looks_direct(c)).count();
    let plays = any(&[
        "eject",
        "openclose",
        "discmenu",
        "topmenu",
        "popupmenu",
        "dvr",
        "mylist",
    ]);
    direct >= 2 || (!plays && (direct == 1 || commands(device).any(looks_like_opener)))
}
/// The Hub's rule for input and command names in a profile.
pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 64
        && !s.starts_with(' ')
        && !s.ends_with(' ')
        && !s
            .bytes()
            .any(|b| b < 32 || b == 127 || b == b'<' || b == b'>')
}
/// The Hub's acceptance rule for whole settings, as `settings` gives them.
pub fn valid_profile(p: &Value) -> bool {
    let (Some(fields), Some(method), Some(inputs)) =
        (p.as_object(), Method::read(p), p["inputs"].as_array())
    else {
        return false;
    };
    let listed = inputs.iter().any(Value::is_object);
    let least = if method == Method::Direct || listed {
        1
    } else {
        2
    };
    let known = |v: &Value| match v {
        // The Hub checked the names of its list by a wider rule.
        Value::Object(_) => {
            v["name"].is_string() && (method != Method::Direct || v["command"].is_string())
        }
        _ => !listed && v.as_str().is_some_and(valid_name),
    };
    (least..=MAX_INPUTS).contains(&inputs.len())
        && inputs
            .iter()
            .enumerate()
            .all(|(i, v)| known(v) && !inputs[..i].contains(v))
        && (method == Method::Direct || fields.contains_key("next"))
        && (!method.menu() || fields.contains_key("open"))
        && fields.iter().all(|(k, v)| match k.as_str() {
            "mode" | "inputs" => true,
            "menuDelayMs" | "stepDelayMs" => v.as_i64().is_some_and(|ms| DELAYS.contains(&ms)),
            "next" => method != Method::Direct && v.as_str().is_some_and(valid_name),
            "open" | "confirm" => method.menu() && v.as_str().is_some_and(valid_name),
            "previous" => method == Method::Current && v.as_str().is_some_and(valid_name),
            _ => false,
        })
}
pub fn profile(device: &Value, shape: Shape) -> Option<Value> {
    Some(settings(device, shape)).filter(|p| offered(device) && valid_profile(p))
}
/// The inputs an activity can ask for.
pub fn names(device: &Value, shape: Shape) -> Vec<&str> {
    if profile(device, shape).is_none() {
        return vec![];
    }
    let inside = device["inputSwitching"]["inputs"].as_array();
    inside
        .or_else(|| device["inputs"].as_array())
        .into_iter()
        .flatten()
        .filter_map(input_name)
        .filter(|name| valid_name(name))
        .collect()
}

pub fn commands(device: &Value) -> impl Iterator<Item = &str> {
    device["commands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().or_else(|| c["name"].as_str()))
        .filter(|s| !s.trim().is_empty())
}
fn power(name: &str) -> bool {
    ["PowerToggle", "Power", "PowerOn", "PowerOff"]
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name))
}
/// The Hub refuses to guess between commands that share a name, and never
/// sends power from an input change.
pub fn check_command(device: &Value, name: &str) -> Result<(), String> {
    if power(name) {
        return Err(format!(
            "“{name}” is a power command. Choose a different command."
        ));
    }
    match commands(device)
        .filter(|c| c.eq_ignore_ascii_case(name))
        .count()
    {
        0 => Err(format!(
            "“{name}” isn’t one of this device’s commands. Choose a different command."
        )),
        1 if valid_name(name) => Ok(()),
        1 => Err(format!(
            "“{name}” can’t be used here. Shorten it to 63 bytes without < or >."
        )),
        _ => Err(format!(
            "This device has more than one “{name}” command. Rename or remove the extra one first."
        )),
    }
}
pub fn usable(device: &Value) -> Vec<String> {
    commands(device)
        .filter(|c| check_command(device, c).is_ok())
        .map(str::to_owned)
        .collect()
}
/// What is wrong with the commands these settings send.
pub fn check_profile(device: &Value, profile: &Value) -> Vec<String> {
    let mut keys: Vec<&str> = ["open", "next", "previous", "confirm"]
        .iter()
        .filter_map(|k| profile[*k].as_str())
        .collect();
    keys.extend(input_commands(profile));
    let mut problems: Vec<String> = keys
        .into_iter()
        .filter_map(|k| check_command(device, k).err())
        .collect();
    problems.dedup();
    problems
}

fn plain(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
fn after_prefix(name: &str) -> Option<&str> {
    ["input", "source"].iter().find_map(|p| {
        name.get(..p.len())
            .filter(|s| s.eq_ignore_ascii_case(p))
            .map(|_| name[p.len()..].trim_start_matches([' ', '-', '_', ':']))
            .filter(|rest| !rest.is_empty())
    })
}
/// Looks like a command for one input. A name is only a hint, so callers must
/// offer it and never assume that the device responds to it.
pub fn looks_direct(name: &str) -> bool {
    let whole = plain(name);
    let prefixed = after_prefix(name).map(plain);
    let part = prefixed.as_deref().unwrap_or(&whole);
    const NAVIGATION: [&str; 13] = [
        "next", "prev", "scroll", "select", "toggle", "list", "menu", "cycle", "mode", "up",
        "down", "left", "right",
    ];
    const CONNECTORS: [&str; 10] = [
        "hdmi",
        "displayport",
        "component",
        "composite",
        "vga",
        "dvi",
        "svideo",
        "optical",
        "phono",
        "usbc",
    ];
    if part.is_empty()
        || part.contains("cec")
        || NAVIGATION
            .iter()
            .any(|w| part.ends_with(w) || (w.len() > 4 && part.contains(w)))
    {
        return false;
    }
    prefixed.is_some()
        || part == "tv"
        || CONNECTORS.iter().any(|c| part.starts_with(c))
        || ["av", "aux"].iter().any(|c| {
            part.strip_prefix(c)
                .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        })
}
/// Looks like the button that opens a source menu or steps through inputs.
pub fn looks_like_opener(name: &str) -> bool {
    matches!(
        plain(name).as_str(),
        "input"
            | "source"
            | "inputs"
            | "sources"
            | "inputsource"
            | "inputselect"
            | "sourceselect"
            | "inputmenu"
            | "sourcemenu"
            | "inputlist"
            | "sourcelist"
            | "inputtoggle"
            | "inputnext"
            | "nextinput"
            | "tvinput"
            | "tvav"
            | "tvvideo"
    )
}
fn pick(device: &Value, words: &[&str]) -> Option<String> {
    let list = usable(device);
    words
        .iter()
        .find_map(|w| list.iter().find(|c| plain(c) == *w))
        .cloned()
}
/// A starting point for each setting, when the device has an obvious candidate.
pub fn suggest(device: &Value, key: &str) -> Option<String> {
    match key {
        "open" => pick(device, &["source", "input", "inputsource"]).or_else(|| {
            usable(device)
                .into_iter()
                .find(|c| looks_like_opener(c) && !plain(c).contains("next"))
        }),
        "cycle" => pick(device, &["inputnext", "nextinput", "inputtoggle"])
            .or_else(|| usable(device).into_iter().find(|c| looks_like_opener(c))),
        "next" => pick(
            device,
            &["directiondown", "down", "cursordown", "arrowdown"],
        ),
        "previous" => pick(device, &["directionup", "up", "cursorup", "arrowup"]),
        "confirm" => pick(device, &["select", "ok", "enter", "directionselect"]),
        _ => None,
    }
}
/// "InputHDMI1" reads as "HDMI 1".
pub fn friendly(command: &str) -> String {
    let source = after_prefix(command).unwrap_or(command);
    let letters: Vec<char> = source.chars().collect();
    let mut out = String::new();
    for (i, &c) in letters.iter().enumerate() {
        let before = i.checked_sub(1).map(|n| letters[n]);
        if before.is_some_and(|p| {
            (p.is_alphabetic() && c.is_ascii_digit()) || (p.is_lowercase() && c.is_uppercase())
        }) {
            out.push(' ');
        }
        out.push(if c == '_' { ' ' } else { c });
    }
    match out.get(..4) {
        Some(p) if p.eq_ignore_ascii_case("hdmi") => format!("HDMI{}", &out[4..]),
        _ => out,
    }
}

pub fn target<'a>(activity: &'a Value, device: &str) -> Option<&'a str> {
    activity["inputTargets"].get(device)?.as_str()
}
/// The Hub can store no map or an empty one. Both leave every input alone.
pub fn same_targets(a: &Value, b: &Value) -> bool {
    let map = |v: &Value| v["inputTargets"].as_object().cloned().unwrap_or_default();
    map(a) == map(b)
}
pub fn set_target(
    activity: &mut Value,
    device: &str,
    input: Option<&str>,
) -> Result<(), &'static str> {
    if !activity["inputTargets"].is_object() {
        if input.is_none() {
            return Ok(());
        }
        activity["inputTargets"] = json!({});
    }
    let map = activity["inputTargets"].as_object_mut().unwrap();
    match input {
        None => {
            map.remove(device);
        }
        Some(_) if !map.contains_key(device) && map.len() >= MAX_TARGETS => return Err(TOO_MANY),
        Some(_) if !valid_name(device) || device.len() >= 32 => {
            return Err("This device can’t be used for input switching.")
        }
        Some(name) => {
            map.insert(device.into(), json!(name));
        }
    }
    Ok(())
}
pub fn includes(activity: &Value, device: &str) -> bool {
    activity["deviceIds"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|v| id(v).as_deref() == Some(device))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// Counted from one, as the step list shows it.
    pub step: usize,
    pub command: String,
}
/// Start steps that already change this input by hand. They are only reported:
/// a step with the same name can serve another purpose, so the user decides.
pub fn conflicts(activity: &Value, device: &str, profile: Option<&Value>) -> Vec<Conflict> {
    let used = |command: &str| {
        let Some(p) = profile else { return false };
        let is = |v: &Value| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(command));
        if input_commands(p).any(|c| c.eq_ignore_ascii_case(command)) {
            return true;
        }
        match Method::read(p) {
            Some(Method::Direct) | None => false,
            Some(Method::Cycle) => is(&p["next"]),
            Some(_) => is(&p["open"]),
        }
    };
    activity["startSequence"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, s)| {
            matches!(text(s, "type"), "" | "Command" | "BTCommand")
                && id(&s["deviceId"]).as_deref() == Some(device)
        })
        .map(|(i, s)| (i + 1, text(s, "command")))
        .filter(|(_, c)| !c.is_empty() && (used(c) || looks_direct(c) || looks_like_opener(c)))
        .map(|(step, command)| Conflict {
            step,
            command: command.into(),
        })
        .collect()
}
pub fn conflict_text(list: &[Conflict]) -> Option<String> {
    let steps: Vec<_> = list
        .iter()
        .map(|c| format!("{} ({})", c.step, c.command))
        .collect();
    match steps.len() {
        0 => None,
        1 => Some(format!("Start step {} may change this input too. If it does, remove it from the activity so the Hub only switches once.", steps[0])),
        _ => Some(format!("Start steps {} may change this input too. If they do, remove them from the activity so the Hub only switches once.", steps.join(", "))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tv() -> Value {
        json!({"id":"1","name":"TV","commands":["Source","DirectionDown","DirectionUp","Select","PowerOn",
            {"name":"InputHDMI1"},{"name":"InputHdmi2"},{"name":"InputTV"},"Twin","twin"]})
    }
    fn menu() -> Value {
        json!({"mode":"current","inputs":["TV","HDMI 1"],"open":"Source","next":"DirectionDown",
            "previous":"DirectionUp","confirm":"Select","menuDelayMs":600,"stepDelayMs":250})
    }
    #[test]
    fn accepts_exactly_the_profiles_the_hub_accepts() {
        let cases = [
            json!({"mode":"direct","inputs":["HDMI1"]}),
            json!({"mode":"fixed","inputs":["TV","HDMI 1"],"open":"Source","next":"Down"}),
            json!({"mode":"cycle","inputs":["TV","HDMI 1"],"next":"Input","menuDelayMs":100}),
            menu(),
        ];
        assert!(cases.iter().all(valid_profile));
        let change = |base: &Value, key: &str, v: Value| {
            let mut p = base.clone();
            p[key] = v;
            p
        };
        for bad in [
            Value::Null,
            json!({}),
            change(&cases[0], "inputs", json!([])),
            change(&cases[0], "next", json!("Down")),
            change(&cases[0], "mode", json!("Direct")),
            change(&cases[1], "previous", json!("Up")),
            change(&cases[1], "inputs", json!(["TV"])),
            change(&cases[1], "inputs", json!(["TV", "TV"])),
            change(&cases[1], "open", json!("")),
            change(&cases[2], "open", json!("Source")),
            change(&cases[3], "inputs", json!(["TV", " HDMI"])),
            change(&cases[3], "inputs", json!(["TV", "a<b"])),
            change(&cases[3], "inputs", json!(["TV", "é".repeat(32)])),
            change(
                &cases[3],
                "inputs",
                json!((0..33).map(|n| n.to_string()).collect::<Vec<_>>()),
            ),
            change(&cases[3], "menuDelayMs", json!(99)),
            change(&cases[3], "stepDelayMs", json!(5001)),
            change(&cases[3], "stepDelayMs", json!("250")),
            change(&cases[3], "unknown", json!(1)),
        ] {
            assert!(!valid_profile(&bad), "{bad}");
        }
        assert!(valid_profile(&change(
            &cases[3],
            "inputs",
            json!(["tv", "TV", "é".repeat(31)])
        )));
    }
    #[test]
    fn tells_the_two_kinds_of_hub_apart() {
        let hub = |version: &str, more: &[&str]| {
            let list: Vec<_> = [CAPABILITY].iter().chain(more).collect();
            json!({"version":version,"capabilities":list})
        };
        let old = json!({"inputSwitching":{"mode":"cycle","inputs":["A","B"],"next":"Source"}});
        let new =
            json!({"inputSwitching":{"mode":"cycle","next":"Source"},"inputs":[{"name":"A"}]});
        for (status, devices, want) in [
            (hub("4.1.9", &[]), vec![], Shape::Inside),
            (hub("4.0.2", &[]), vec![tv()], Shape::Inside),
            (hub("4.1.9", &[LIST_CAPABILITY]), vec![], Shape::Listed),
            (hub("4.1.10", &[]), vec![], Shape::Listed),
            (hub("v4.2.0-beta", &[]), vec![], Shape::Listed),
            (hub("", &[]), vec![], Shape::Inside),
            (hub("4.1.9", &[]), vec![tv(), new], Shape::Listed),
            (hub("5.0.0", &[]), vec![old], Shape::Inside),
        ] {
            assert_eq!(Shape::of(&status, &devices), want, "{status}");
        }
    }
    #[test]
    fn reads_and_writes_both_shapes() {
        use Shape::{Inside, Listed};
        let list = json!([{"name":"TV"},{"name":"HDMI 1","command":"InputHDMI1"}]);
        let walk = json!({"mode":"cycle","next":"Source"});
        let mut device = tv();
        device["inputs"] = list.clone();
        // An old Hub has such a list too, but activities can't use it there.
        assert!(names(&device, Inside).is_empty() && listed(&device));
        device["inputSwitching"] = walk.clone();
        let read = settings(&device, Listed);
        assert!(valid_profile(&read) && check_profile(&device, &read).is_empty());
        assert_eq!(names(&device, Listed), ["TV", "HDMI 1"]);
        assert_eq!(
            save_body(&read, Listed),
            json!({"inputSwitching":walk,"inputs":list})
        );
        let direct = json!([{"name":"HDMI 1","command":"InputHDMI1"}]);
        device["inputSwitching"] = Value::Null;
        device["inputs"] = direct.clone();
        let read = settings(&device, Listed);
        assert_eq!(Method::read(&read), Some(Method::Direct));
        assert_eq!(names(&device, Listed), ["HDMI 1"]);
        let body = json!({"inputSwitching":null,"inputs":direct});
        assert_eq!(save_body(&read, Listed), body);
        let step = json!({"startSequence":[{"deviceId":"1","command":"inputhdmi1"}]});
        assert_eq!(conflicts(&step, "1", Some(&read)).len(), 1);
        assert_eq!(
            save_body(&Value::Null, Listed),
            json!({"inputSwitching":null,"inputs":[]})
        );
        assert_eq!(save_body(&menu(), Inside), json!({"inputSwitching":menu()}));
        device["inputSwitching"] = menu();
        assert_eq!(settings(&device, Listed), menu());
        device["type"] = json!("HomeAssistant");
        assert!(names(&device, Listed).is_empty());
    }
    #[test]
    fn suggests_names_without_treating_navigation_as_an_input() {
        for yes in [
            "HDMI1",
            "InputHDMI1",
            "InputHdmi2",
            "InputTV",
            "TV",
            "Input HDMI 3",
            "AV1",
            "Source_DVI",
            "InputMedia",
            "DisplayPort",
        ] {
            assert!(looks_direct(yes), "{yes}");
        }
        for no in [
            "Input",
            "Source",
            "InputNext",
            "InputScrollDown",
            "InputSelect",
            "SourceMenu",
            "HdmiCecOn",
            "VolumeUp",
            "Select",
            "TVGuide",
            "AVMode",
            "Auxiliary",
            "InputUp",
        ] {
            assert!(!looks_direct(no), "{no}");
        }
        assert!(looks_like_opener("Source") && looks_like_opener("Input"));
        assert!(!looks_like_opener("InputHDMI1"));
        for (from, to) in [
            ("InputHDMI1", "HDMI 1"),
            ("InputHdmi2", "HDMI 2"),
            ("HDMI4", "HDMI 4"),
            ("InputTV", "TV"),
            ("InputBluRay", "Blu Ray"),
        ] {
            assert_eq!(friendly(from), to);
        }
        for (key, want) in [
            ("open", "Source"),
            ("next", "DirectionDown"),
            ("previous", "DirectionUp"),
            ("confirm", "Select"),
        ] {
            assert_eq!(suggest(&tv(), key).as_deref(), Some(want));
        }
        assert_eq!(suggest(&json!({"commands":["Play"]}), "open"), None);
    }
    #[test]
    fn refuses_missing_ambiguous_and_power_commands() {
        let tv = tv();
        assert!(check_command(&tv, "inputhdmi1").is_ok());
        assert!(check_command(&tv, "HDMI1")
            .unwrap_err()
            .contains("isn’t one"));
        assert!(check_command(&tv, "Twin")
            .unwrap_err()
            .contains("more than one"));
        assert!(check_command(&tv, "poweron").unwrap_err().contains("power"));
        let list = usable(&tv);
        assert!(!list
            .iter()
            .any(|c| ["Twin", "twin", "PowerOn"].contains(&c.as_str())));
        let mut p = menu();
        assert!(check_profile(&tv, &p).is_empty());
        p["next"] = json!("Twin");
        p["confirm"] = json!("Gone");
        assert_eq!(check_profile(&tv, &p).len(), 2);
        assert_eq!(
            check_profile(&tv, &json!({"mode":"direct","inputs":["InputTV","HDMI9"]})).len(),
            1
        );
    }
    #[test]
    fn targets_stay_per_device_and_bounded() {
        let mut a = json!({"name":"Watch","deviceIds":[1,"2"],"keep":true});
        let before = a.clone();
        set_target(&mut a, "1", None).unwrap();
        assert_eq!(a, before);
        set_target(&mut a, "1", Some("HDMI 1")).unwrap();
        set_target(&mut a, "2", Some("Game")).unwrap();
        assert_eq!(
            (target(&a, "1"), target(&a, "2")),
            (Some("HDMI 1"), Some("Game"))
        );
        set_target(&mut a, "1", None).unwrap();
        assert_eq!(a["inputTargets"], json!({"2":"Game"}));
        set_target(&mut a, "2", None).unwrap();
        assert!(same_targets(&a, &before));
        assert!(includes(&a, "1") && includes(&a, "2") && !includes(&a, "3"));
        for n in 0..MAX_TARGETS {
            set_target(&mut a, &n.to_string(), Some("TV")).unwrap();
        }
        assert_eq!(set_target(&mut a, "x", Some("TV")), Err(TOO_MANY));
        set_target(&mut a, "0", Some("HDMI")).unwrap();
        assert!(set_target(&mut json!({}), &"x".repeat(32), Some("TV")).is_err());
    }
    #[test]
    fn reports_manual_steps_on_this_device_only() {
        let a = json!({"startSequence":[
            {"type":"Command","deviceId":"1","command":"PowerOn"},
            {"type":"Delay","delay":10},
            {"type":"Command","deviceId":1,"command":"InputHDMI1"},
            {"type":"Command","deviceId":"2","command":"InputTV"},
            {"deviceId":"1","command":"DirectionDown"},
            {"deviceId":"1","command":"Source"}
        ]});
        let found = conflicts(&a, "1", Some(&menu()));
        assert_eq!(found.iter().map(|c| c.step).collect::<Vec<_>>(), [3, 6]);
        assert!(conflict_text(&found)
            .unwrap()
            .contains("3 (InputHDMI1), 6 (Source)"));
        assert_eq!(conflict_text(&[]), None);
        let odd = json!({"mode":"cycle","inputs":["A","B"],"next":"DirectionDown"});
        assert_eq!(conflicts(&a, "1", Some(&odd)).len(), 3);
        let direct = json!({"mode":"direct","inputs":["Movie"]});
        let b = json!({"startSequence":[{"deviceId":"2","command":"movie"}]});
        assert_eq!(conflicts(&b, "2", Some(&direct)).len(), 1);
        assert!(conflicts(&b, "2", None).is_empty());
    }
    #[test]
    fn only_a_listed_capability_enables_writes() {
        assert!(supported(&json!({"capabilities":["a","input_switching"]})));
        for old in [
            json!({}),
            json!({"capabilities":"input_switching"}),
            json!({"capabilities":["x"]}),
        ] {
            assert!(!supported(&old));
        }
        assert!(!offered(&json!({"type":"HomeAssistant"})));
        assert!(listed(&json!({"type":"TV","hideOnRemote":true})));
        assert!(!listed(&json!({"plugin":"harmony-matter"})));
    }
    #[test]
    fn offers_setup_only_for_equipment_with_inputs() {
        let ir = |name: &str, commands: &str| {
            let commands: Vec<_> = commands.split_whitespace().collect();
            json!({"type":"IR","name":name,"commands":commands})
        };
        for d in [
            ir("TCL 65R646", "PowerToggle Input HDMI1 HDMI2 Home OK"),
            ir("TCL 85S450G", "Guide Record Source VolumeUp Netflix"),
            ir("Living Room TV", "PowerToggle"),
            ir("Reciever", "VolumeUp"),
            ir("BenQ projector", "PowerOn"),
            ir("Den", "InputHdmi1 InputHdmi2 InputAux"),
            ir("HDMI switch", "1 2 3"),
            ir("Roku TV", "Home"),
            ir("Philips Ambilight TV", "Home"),
            ir("Sony DVD home theater", "Eject"),
            ir("Roku 5207", "InputHdmi1 InputHdmi2 Home"),
            json!({"type":"Television","name":"Bedroom"}),
            json!({"type":"Audio","name":"Downstairs"}),
            json!({"type":"IR","name":"Upstairs","manufacturer":"Epson","model":"Projector 5050"}),
            json!({"type":"TV","hideOnRemote":true}),
        ] {
            assert!(listed(&d), "{d}");
        }
        for d in [
            ir("Apple TV", "Menu Select Home"),
            ir("Amazon Fire TV", "Home Input"),
            ir("DirecTV HR44", "Guide Record Input"),
            ir("PlayStation 5", "Home"),
            ir("Sony Blu-ray", "Eject TopMenu Input"),
            ir("Pioneer 320", "Eject Input"),
            ir("Ceiling fan", "PowerToggle Speed1"),
            ir("TV light", "PowerToggle"),
            ir("AC unit", "PowerToggle Mode Timer"),
            json!({"type":"plugin:apple-tv","name":"Upstairs","plugin":"apple-tv"}),
            json!({"type":"IR","name":"Bedroom","plugin":"roku-ecp","commands":["InputHDMI1","InputHDMI2"]}),
            json!({"type":"Console","name":"Games","commands":["Home"]}),
            json!({"plugin":"harmony-matter","name":"Buttons"}),
            json!({"type":"HomeAssistant","name":"Living Room TV"}),
        ] {
            assert!(!listed(&d), "{d}");
        }
        // Setup that exists must stay reachable, whatever the device is called.
        let mut player = ir("Blu-ray", "Eject Source");
        player["inputSwitching"] = json!({"mode":"direct","inputs":["Source"]});
        assert!(listed(&player));
    }
}
