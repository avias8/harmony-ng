//! Input settings as the Hub stores them: one profile per device and one
//! target per device in each activity. The Hub plans and sends every switch.
//! This module only checks and describes settings, it never works out key presses.
use crate::model::{id, text};
use serde_json::{json, Value};

pub const CAPABILITY: &str = "input_switching";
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

pub fn supported(status: &Value) -> bool {
    status["capabilities"]
        .as_array()
        .is_some_and(|list| list.iter().any(|c| c == CAPABILITY))
}
/// Home Assistant entities are switched by Home Assistant, not by commands.
pub fn offered(device: &Value) -> bool {
    device["type"] != "HomeAssistant"
}
/// Worth offering in a device list. Matter buttons stand for actions, not for
/// equipment. A hidden device still counts: activities keep using it.
pub fn listed(device: &Value) -> bool {
    let matter = device["plugin"] == "harmony-matter" || device["type"] == "plugin:harmony-matter";
    offered(device) && !matter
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
/// The Hub's acceptance rule for a whole profile.
pub fn valid_profile(p: &Value) -> bool {
    let (Some(fields), Some(method), Some(inputs)) =
        (p.as_object(), Method::read(p), p["inputs"].as_array())
    else {
        return false;
    };
    let least = if method == Method::Direct { 1 } else { 2 };
    (least..=MAX_INPUTS).contains(&inputs.len())
        && inputs
            .iter()
            .enumerate()
            .all(|(i, v)| v.as_str().is_some_and(valid_name) && !inputs[..i].contains(v))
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
pub fn profile(device: &Value) -> Option<&Value> {
    device
        .get("inputSwitching")
        .filter(|p| offered(device) && valid_profile(p))
}
pub fn names(device: &Value) -> Vec<&str> {
    profile(device)
        .and_then(|p| p["inputs"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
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
/// The commands a profile sends, other than its navigation settings.
pub fn check_profile(device: &Value, profile: &Value) -> Vec<String> {
    let direct = Method::read(profile) == Some(Method::Direct);
    let mut keys: Vec<&str> = ["open", "next", "previous", "confirm"]
        .iter()
        .filter_map(|k| profile[*k].as_str())
        .collect();
    if direct {
        keys.extend(
            profile["inputs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        );
    }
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
        match Method::read(p) {
            Some(Method::Direct) => p["inputs"].as_array().is_some_and(|l| l.iter().any(is)),
            Some(Method::Cycle) => is(&p["next"]),
            Some(_) => is(&p["open"]),
            None => false,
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
}
