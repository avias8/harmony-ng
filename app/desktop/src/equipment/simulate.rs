//! The simulated Hub's devices and activities. It accepts and refuses input
//! settings like the firmware, and models the outcome of a switch. It never
//! works out key presses: that logic lives on the Hub.
use super::io::{Link, Result};
use crate::{
    inputs::{self, Method, Shape},
    model::{id, text},
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub struct Room {
    pub devices: Vec<Value>,
    pub activities: Vec<Value>,
    /// The generation of firmware this Hub acts like.
    pub shape: Shape,
    /// The Hub's estimates. A missing entry is an unknown position.
    pub positions: BTreeMap<String, String>,
    pub next: u64,
}
/// What one device did when an activity started in the preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switched {
    pub device: String,
    pub input: String,
    pub problem: Option<String>,
}
const BAD: &str = "The simulated Hub refused these settings. Check them and try again.";

impl Room {
    pub fn new(devices: Vec<Value>) -> Self {
        Self {
            devices,
            shape: Shape::Inside,
            activities: crate::demo_home::home()
                .activities
                .into_iter()
                .map(|a| a.raw)
                .collect(),
            positions: BTreeMap::new(),
            next: 100,
        }
    }
    pub fn device(&self, key: &str) -> Option<&Value> {
        self.devices
            .iter()
            .find(|d| id(&d["id"]).as_deref() == Some(key))
    }
    pub fn capabilities(&self) -> Vec<&'static str> {
        match self.shape {
            Shape::Inside => vec![inputs::CAPABILITY],
            Shape::Listed => vec![inputs::CAPABILITY, inputs::LIST_CAPABILITY],
        }
    }
    /// The firmware's rules for a device's input settings. Each generation
    /// refuses the other's profile.
    fn accepts(&self, device: &Value) -> bool {
        let p = &device["inputSwitching"];
        let list = device["inputs"].as_array().map_or(&[][..], Vec::as_slice);
        match self.shape {
            Shape::Inside => {
                let names = |p: &Value| p["inputs"].as_array().cloned().unwrap_or_default();
                p.is_null() || (inputs::valid_profile(p) && names(p).iter().all(Value::is_string))
            }
            Shape::Listed if p.is_null() => list.iter().all(|e| e["command"].is_string()),
            Shape::Listed => {
                p.get("inputs").is_none()
                    && Method::read(p) != Some(Method::Direct)
                    && (list.is_empty()
                        || inputs::valid_profile(&inputs::settings(device, self.shape)))
            }
        }
    }
    fn profile_changed(&mut self, key: &str) {
        self.positions.remove(key);
    }
    pub fn save_device(&mut self, body: &Value) -> Result<Value> {
        let key = id(&body["deviceId"]).ok_or(BAD)?;
        let at = self
            .devices
            .iter()
            .position(|d| id(&d["id"]).as_ref() == Some(&key))
            .ok_or(BAD)?;
        let mut row = self.devices[at].clone();
        let before = inputs::settings(&row, self.shape);
        let fields = row.as_object_mut().ok_or(BAD)?;
        for (name, value) in body.as_object().ok_or(BAD)? {
            match name.as_str() {
                "deviceId" | "expectedPairHost" => {}
                "inputSwitching" | "inputs"
                    if value.is_null() || value.as_array().is_some_and(Vec::is_empty) =>
                {
                    fields.remove(name);
                }
                _ => {
                    fields.insert(name.clone(), value.clone());
                }
            }
        }
        if !self.accepts(&row) {
            return Err(BAD.into());
        }
        let changed = inputs::settings(&row, self.shape) != before;
        self.devices[at] = row;
        if changed {
            self.profile_changed(&key)
        }
        Ok(json!({"ok":true,"deviceId":key}))
    }
    pub fn save_activity(&mut self, body: &Value) -> Result<Value> {
        let members = body["deviceIds"].as_array().ok_or(BAD)?;
        if text(body, "name").is_empty() {
            return Err(BAD.into());
        }
        let key = id(&body["id"]);
        let old = match &key {
            Some(key) => Some(
                self.activities
                    .iter()
                    .position(|a| id(&a["id"]).as_ref() == Some(key))
                    .ok_or(BAD)?,
            ),
            None => None,
        };
        let mut targets = match (body.get("inputTargets"), old) {
            (Some(t), _) => t.clone(),
            (None, Some(i)) => self.activities[i]["inputTargets"].clone(),
            _ => Value::Null,
        };
        if targets.is_null() {
            targets = json!({});
        }
        let map = targets.as_object_mut().ok_or(BAD)?;
        if map.len() > inputs::MAX_TARGETS
            || !map
                .iter()
                .all(|(k, v)| k.len() < 32 && v.as_str().is_some_and(inputs::valid_name))
        {
            return Err(BAD.into());
        }
        map.retain(|k, _| members.iter().any(|m| id(m).as_ref() == Some(k)));
        // Like the Hub, replace the whole row. Anything left out is gone.
        let mut row = body.clone();
        row["inputTargets"] = targets;
        for (name, default) in [
            ("type", json!("Custom")),
            ("icon", json!("Default")),
            ("startSequence", json!([])),
            ("stopSequence", json!([])),
        ] {
            if row[name].is_null() {
                row[name] = default;
            }
        }
        match old {
            Some(i) => self.activities[i] = row,
            None => {
                self.next += 1;
                row["id"] = json!(self.next.to_string());
                self.activities.push(row);
            }
        }
        Ok(json!({"ok":true,"message":"Activity saved"}))
    }
    pub fn position(&mut self, body: &Value) -> Result<Value> {
        const UNKNOWN: &str = "Unknown device or input.";
        let key = id(&body["deviceId"]).ok_or(UNKNOWN)?;
        let names: Vec<String> = self
            .device(&key)
            .map(|d| {
                inputs::names(d, self.shape)
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if names.is_empty() {
            return Err(UNKNOWN.into());
        }
        match body.get("input").map(|v| v.as_str()) {
            None => {}
            Some(Some("")) => {
                self.positions.remove(&key);
            }
            Some(Some(name)) if names.iter().any(|n| n == name) => {
                self.positions.insert(key.clone(), name.into());
            }
            _ => return Err(UNKNOWN.into()),
        }
        Ok(json!({"ok":true,"input":self.positions.get(&key).cloned().unwrap_or_default()}))
    }
    /// Start an activity or repair it with Help.
    pub fn start(&mut self, activity: &str) -> Vec<Switched> {
        let Some(row) = self
            .activities
            .iter()
            .find(|a| id(&a["id"]).as_deref() == Some(activity))
            .cloned()
        else {
            return vec![];
        };
        let mut out = vec![];
        for (key, input) in row["inputTargets"].as_object().into_iter().flatten() {
            let (Some(device), Some(input)) = (self.device(key), input.as_str()) else {
                continue;
            };
            let Some(profile) = inputs::profile(device, self.shape) else {
                continue;
            };
            let problem = if !inputs::names(device, self.shape).contains(&input) {
                Some("check the device’s input settings".to_owned())
            } else if !inputs::check_profile(device, &profile).is_empty() {
                Some("check the input command".to_owned())
            } else if Method::read(&profile).is_some_and(Method::tracks)
                && !self.positions.contains_key(key)
            {
                Some("set the current input first".to_owned())
            } else {
                None
            };
            out.push(Switched {
                device: text(device, "name").into(),
                input: input.into(),
                problem: problem.clone(),
            });
            if problem.is_none() {
                self.positions.insert(key.clone(), input.into());
            }
        }
        out
    }
}

impl Link {
    fn room<T>(&self, run: impl FnOnce(&mut Room) -> T) -> Option<T> {
        self.room.as_ref().map(|r| run(&mut r.lock().unwrap()))
    }
    /// Replace the preview's activities and what its Hub believes about inputs.
    pub fn with_activities(self, activities: Vec<Value>, positions: &[(&str, &str)]) -> Self {
        self.room(|r| {
            r.activities = activities;
            r.positions = positions
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
        });
        self
    }
    /// Act like the firmware that lists a device's inputs by themselves.
    pub fn with_input_lists(self) -> Self {
        self.room(|r| r.shape = Shape::Listed);
        self
    }
    /// Carry edits made elsewhere in the demo into the simulated Hub.
    pub fn demo_load(&self, devices: Vec<Value>, activities: Vec<Value>) {
        self.room(|r| {
            let keep: Vec<_> = devices
                .iter()
                .filter(|d| {
                    let read = |d| inputs::settings(d, r.shape);
                    id(&d["id"]).and_then(|k| r.device(&k)).map(read) == Some(read(d))
                })
                .filter_map(|d| id(&d["id"]))
                .collect();
            r.positions.retain(|k, _| keep.contains(k));
            r.devices = devices;
            r.activities = activities;
        });
    }
    pub fn demo_home(&self) -> Option<(Vec<Value>, Vec<Value>)> {
        self.room(|r| (r.devices.clone(), r.activities.clone()))
    }
    pub fn demo_start(&self, activity: &str) -> Vec<Switched> {
        self.room(|r| r.start(activity)).unwrap_or_default()
    }
}
