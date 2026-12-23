//! Configuration drafts. Preserve unedited firmware fields. Re-read before
//! saving since another controller can edit the same Hub at any time.
use crate::model::{id, number, text, Activity, Device};
use hng_desktop::inputs;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Activity,
    Device,
}

pub const START: &str = "startSequence";
pub const STOP: &str = "stopSequence";
pub const DELAYS: [(&str, &str, i64, i64); 4] = [
    ("powerOnDelay", "Power on", 1500, 120000),
    ("interDeviceDelay", "Between devices", 500, 10000),
    ("interKeyDelay", "Between keys", 100, 10000),
    ("holdInterKeyDelay", "Key repeat", 200, 10000),
];
pub const OPTIONS: [(&str, &str); 3] = [
    ("isPowerAlwaysOn", "Keep powered on"),
    ("hideOnRemote", "Hide on touchscreen"),
    ("hideInDevicesTab", "Hide on Hub website"),
];
const STALE: &str =
    "This configuration changed on the Hub. Discard the draft and refresh before editing again.";
const INVALID: &str = "The Hub returned an incomplete configuration. Refresh before editing.";
type Check<T> = Result<T, &'static str>;

#[derive(Clone, Debug)]
pub struct Draft {
    pub kind: Kind,
    pub original: Option<Value>,
    pub value: Value,
}

impl Draft {
    pub fn new(order: i64) -> Self {
        Self {
            kind: Kind::Activity,
            original: None,
            value: json!({"order":order.clamp(1,99),"name":"","deviceIds":[],"startSequence":[],"stopSequence":[]}),
        }
    }
    pub fn activity(a: &Activity) -> Check<Self> {
        if !a.raw["name"].is_string()
            || !a.raw["deviceIds"]
                .as_array()
                .is_some_and(|v| v.iter().all(|n| id(n).is_some()))
            || ![START, STOP].iter().all(|k| {
                a.raw[k]
                    .as_array()
                    .is_some_and(|seq| seq.iter().all(Value::is_object))
            })
        {
            return Err(INVALID);
        }
        Ok(Self {
            kind: Kind::Activity,
            original: Some(a.raw.clone()),
            value: a.raw.clone(),
        })
    }
    pub fn device(d: &Device) -> Self {
        Self {
            kind: Kind::Device,
            original: Some(d.raw.clone()),
            value: d.raw.clone(),
        }
    }
    pub fn routes(&self) -> (&'static str, &'static str, &'static str) {
        match self.kind {
            Kind::Activity => ("activities", "activities", "activity-save"),
            Kind::Device => ("inventory", "devices", "device-save"),
        }
    }
    pub fn includes(&self, key: &str) -> bool {
        self.value["deviceIds"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|n| id(n).as_deref() == Some(key))
    }
    pub fn toggle(&mut self, key: &str) -> Check<()> {
        let included = self.includes(key);
        if included
            && [START, STOP].iter().any(|k| {
                self.value[k]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|step| id(&step["deviceId"]).as_deref() == Some(key))
            })
        {
            return Err("Remove this device’s start and stop commands first.");
        }
        let members = self.value["deviceIds"].as_array_mut().ok_or(INVALID)?;
        if included {
            members.retain(|v| id(v).as_deref() != Some(key));
            inputs::set_target(&mut self.value, key, None)?;
        } else {
            members.push(json!(key));
        }
        Ok(())
    }
    /// Ask for an input on an included device, or leave it alone with `None`.
    pub fn set_input(&mut self, device: &str, input: Option<&str>) -> Check<()> {
        if !self.includes(device) {
            return Err("Include this device before choosing its input.");
        }
        inputs::set_target(&mut self.value, device, input)
    }
    pub fn input(&self, device: &str) -> Option<&str> {
        inputs::target(&self.value, device)
    }
    pub fn inputs_changed(&self) -> bool {
        self.kind == Kind::Activity
            && !inputs::same_targets(self.original.as_ref().unwrap_or(&Value::Null), &self.value)
    }
    /// The inputs this draft adds or changes, by device.
    pub fn new_inputs(&self) -> Vec<(&str, &str)> {
        let before = self.original.as_ref().unwrap_or(&Value::Null);
        self.value["inputTargets"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(device, name)| Some((device.as_str(), name.as_str()?)))
            .filter(|(device, name)| inputs::target(before, device) != Some(*name))
            .collect()
    }
    /// The device owns its list of inputs, and another app can change it
    /// while this draft is open.
    pub fn check_inputs(&self, status: &Value, inventory: &Value) -> Check<()> {
        let rows = inventory.as_array().ok_or(INVALID)?;
        let shape = inputs::Shape::of(status, rows);
        for (device, name) in self.new_inputs() {
            let known = rows
                .iter()
                .find(|row| id(&row["id"]).as_deref() == Some(device))
                .is_some_and(|row| inputs::names(row, shape).contains(&name));
            if !known {
                return Err("The inputs of a device changed on the Hub. Discard the draft and refresh before choosing an input.");
            }
        }
        Ok(())
    }
    pub fn steps(&self, seq: &str) -> &[Value] {
        self.value[seq]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    pub fn add(&mut self, seq: &str, step: Value) -> Check<()> {
        if step["type"] == "Delay" {
            if !number(&step["delay"]).is_some_and(|ms| (1..=120000).contains(&ms)) {
                return Err("Choose a delay from 1 to 120000 milliseconds.");
            }
        } else if !id(&step["deviceId"]).is_some_and(|key| self.includes(&key))
            || text(&step, "command").is_empty()
        {
            return Err("Select a command from a device in this activity.");
        }
        self.value[seq].as_array_mut().ok_or(INVALID)?.push(step);
        Ok(())
    }
    pub fn timing(&mut self, seq: &str, index: usize, delay: i64, hold: i64) -> Check<()> {
        let row = self.value[seq].get_mut(index).ok_or(INVALID)?;
        if !matches!(text(row, "type"), "" | "Delay" | "Command" | "BTCommand")
            || !(0..=120000).contains(&delay)
            || (row["type"] == "Delay" && delay == 0)
            || !(0..=10000).contains(&hold)
            || (!can_hold(row) && hold != 0)
        {
            return Err("Check delay and hold time. A delay step must be at least 1 ms.");
        }
        let fields = row.as_object_mut().ok_or(INVALID)?;
        for (key, ms) in [("delay", delay), ("hold", hold)] {
            if ms == 0 {
                fields.remove(key);
            } else {
                fields.insert(key.into(), json!(ms));
            }
        }
        Ok(())
    }
    pub fn move_or_delete(&mut self, seq: &str, index: usize, change: isize) {
        if let Some(steps) = self.value[seq].as_array_mut() {
            if index >= steps.len() {
                return;
            }
            if change == 0 {
                steps.remove(index);
            } else if let Some(dest) = index
                .checked_add_signed(change)
                .filter(|i| *i < steps.len())
            {
                steps.swap(index, dest);
            }
        }
    }
    pub fn validate(&self, latest: &Value) -> Check<Option<Value>> {
        let list = latest.as_array().ok_or(INVALID)?;
        let name = text(&self.value, "name");
        if name.trim().is_empty() || name.len() > 255 || name.contains(char::is_control) {
            return Err("Use a name between 1 and 255 bytes with no control characters.");
        }
        let Some(original) = &self.original else {
            if self.kind != Kind::Activity
                || !self.value["deviceIds"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty())
            {
                return Err("Add at least one device to this activity.");
            }
            if !number(&self.value["order"]).is_some_and(|v| (1..=99).contains(&v)) {
                return Err("Choose an order from 1 to 99.");
            }
            let mut body = self.value.clone();
            if inputs::same_targets(&body, &Value::Null) {
                body.as_object_mut().ok_or(INVALID)?.remove("inputTargets");
            }
            return Ok(Some(body));
        };
        let key = id(&original["id"]).filter(|s| s != "-1").ok_or(INVALID)?;
        let mut same = list.iter().filter(|r| id(&r["id"]).as_ref() == Some(&key));
        let current = same.next().ok_or(STALE)?;
        if same.next().is_some() || current["type"] != original["type"] {
            return Err(STALE);
        }
        if self.kind == Kind::Activity {
            if ["name", "order", "deviceIds", START, STOP]
                .iter()
                .any(|k| current[k] != original[k])
                || !inputs::same_targets(current, original)
            {
                return Err(STALE);
            }
            if original["order"] != self.value["order"]
                && !number(&self.value["order"]).is_some_and(|v| (1..=99).contains(&v))
            {
                return Err("Choose an order from 1 to 99.");
            }
            let mut row = current.clone();
            for field in ["name", "order", "deviceIds", START, STOP] {
                if original[field] != self.value[field] {
                    row[field] = self.value[field].clone();
                }
            }
            if self.inputs_changed() {
                row["inputTargets"] = match &self.value["inputTargets"] {
                    Value::Null => json!({}),
                    map => map.clone(),
                };
            }
            return Ok((row != *current).then_some(row));
        }
        let mut body = json!({"deviceId":key});
        for field in ["name", "controlPort"]
            .into_iter()
            .chain(OPTIONS.map(|r| r.0))
            .chain(DELAYS.map(|r| r.0))
        {
            if self.value[field] == original[field] {
                continue;
            }
            if current[field] != original[field] {
                return Err(STALE);
            }
            if field == "controlPort"
                && (original[field].as_i64().is_none()
                    || !number(&self.value[field]).is_some_and(|v| (0..=0x7f).contains(&v)))
            {
                return Err("IR emitter mask out of range.");
            }
            if let Some((_, _, _, max)) = DELAYS.iter().find(|(key, ..)| *key == field) {
                if !number(&self.value[field]).is_some_and(|v| (0..=*max).contains(&v)) {
                    return Err("Check the device delays.");
                }
            }
            body[field] = self.value[field].clone();
        }
        Ok((body.as_object().unwrap().len() > 1).then_some(body))
    }
}

pub fn can_hold(row: &Value) -> bool {
    matches!(text(row, "type"), "Command" | "")
        && !["BT:", "HID:"]
            .iter()
            .any(|s| text(row, "command").starts_with(s))
        && row["transport"] != "bt"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retain_unknown_fields_and_require_review_after_conflicts() {
        let row = json!({"id":2,"name":"Music","deviceIds":[7],"startSequence":[{"type":"Command","deviceId":7,"command":"On","extra":true},{"type":"Switched"}],
            "stopSequence":[],"binding":"old"});
        let mut draft = Draft::activity(&Activity {
            id: "2".into(),
            name: "Music".into(),
            members: vec!["7".into()],
            raw: row.clone(),
        })
        .unwrap();
        assert!(draft.toggle("7").is_err());
        assert!(draft.timing(START, 1, 0, 200).is_err());
        draft.timing(START, 0, 250, 100).unwrap();
        let mut latest = json!([row]);
        latest[0]["binding"] = json!("new");
        let body = draft.validate(&latest).unwrap().unwrap();
        assert_eq!(body["binding"], "new");
        assert_eq!(body[START][0]["hold"], 100);
        assert_eq!(body[START][0]["extra"], true);
        assert_eq!(body[START][1]["type"], "Switched");
        latest[0]["name"] = json!("different");
        assert_eq!(draft.validate(&latest), Err(STALE));
    }
    #[test]
    fn create_without_id_and_only_patch_changed_device_settings() {
        let mut new = Draft::new(7);
        new.value["name"] = json!("Listen");
        assert!(new.validate(&json!([])).is_err());
        new.toggle("2").unwrap();
        new.add(START,json!({"type":"Command","deviceId":2,"command":"PowerOn","commandId":"p","transport":"ir"})).unwrap();
        assert!(new.add(STOP, json!({"type":"Delay","delay":0})).is_err());
        let body = new.validate(&json!([])).unwrap().unwrap();
        assert!(body.get("id").is_none());
        assert_eq!(body[START][0]["commandId"], "p");
        let before = json!({"id":"2","type":"TV","name":"Old","controlPort":1,"private":true});
        let mut draft = Draft {
            kind: Kind::Device,
            original: Some(before.clone()),
            value: before.clone(),
        };
        draft.value["name"] = json!("New");
        let mut latest = json!([before]);
        latest[0]["controlPort"] = json!(7);
        assert_eq!(
            draft.validate(&latest).unwrap().unwrap(),
            json!({"deviceId":"2","name":"New"})
        );
        draft.value["controlPort"] = json!(2);
        assert_eq!(draft.validate(&latest), Err(STALE));
    }
    #[test]
    fn validates_seven_bit_pro_2400_emitter_masks() {
        let before = json!({"id":"2","type":"IR","name":"Projector","controlPort":7});
        let latest = json!([before]);
        for valid in [0, 8, 32, 127] {
            let mut draft = Draft {
                kind: Kind::Device,
                original: Some(before.clone()),
                value: before.clone(),
            };
            draft.value["controlPort"] = json!(valid);
            assert_eq!(
                draft.validate(&latest).unwrap().unwrap(),
                json!({"deviceId":"2","controlPort":valid})
            );
        }
        let mut invalid = Draft {
            kind: Kind::Device,
            original: Some(before.clone()),
            value: before,
        };
        invalid.value["controlPort"] = json!(128);
        assert_eq!(
            invalid.validate(&latest),
            Err("IR emitter mask out of range.")
        );
    }
    fn watch(targets: Value) -> Draft {
        Draft::activity(
            &Activity::from_row(json!({"id":"2","name":"Watch","type":"Custom","icon":"Default","deviceIds":["1","2"],
                "startSequence":[{"type":"Command","deviceId":"1","command":"PowerOn"}],"stopSequence":[],"inputTargets":targets}))
            .unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn inputs_are_separate_for_each_device_and_leave_with_it() {
        let mut draft = watch(json!({"1":"TV"}));
        let row = draft.value.clone();
        assert!(draft.set_input("3", Some("TV")).is_err());
        draft.set_input("2", Some("Game")).unwrap();
        assert_eq!(draft.new_inputs(), [("2", "Game")]);
        let mut latest = json!([row]);
        latest[0]["binding"] = json!("new");
        let body = draft.validate(&latest).unwrap().unwrap();
        assert_eq!(body["inputTargets"], json!({"1":"TV","2":"Game"}));
        assert_eq!(
            (&body["binding"], &body[START]),
            (&json!("new"), &row[START])
        );
        // "Leave unchanged" sends an empty map. Leaving it out would keep the
        // old input on the Hub.
        draft.set_input("2", None).unwrap();
        draft.set_input("1", None).unwrap();
        let body = draft.validate(&latest).unwrap().unwrap();
        assert_eq!(body["inputTargets"], json!({}));
        let mut draft = watch(json!({"2":"Game"}));
        draft.toggle("2").unwrap();
        assert_eq!(draft.input("2"), None);
        latest[0]["inputTargets"] = json!({"1":"HDMI 1"});
        assert_eq!(draft.validate(&latest), Err(STALE));
    }
    #[test]
    fn untouched_and_empty_inputs_never_look_like_an_edit() {
        let mut draft = watch(json!({}));
        let mut latest = json!([draft.value.clone()]);
        latest[0].as_object_mut().unwrap().remove("inputTargets");
        assert_eq!(draft.validate(&latest), Ok(None));
        draft.set_input("1", Some("TV")).unwrap();
        draft.set_input("1", None).unwrap();
        assert!(!draft.inputs_changed());
        let mut new = Draft::new(1);
        new.value["name"] = json!("Listen");
        new.toggle("1").unwrap();
        new.set_input("1", Some("TV")).unwrap();
        assert!(new.inputs_changed());
        new.set_input("1", None).unwrap();
        let body = new.validate(&json!([])).unwrap().unwrap();
        assert!(body.get("inputTargets").is_none());
    }
    #[test]
    fn a_new_input_has_to_exist_on_the_device() {
        let row = |inputs: Value| json!([{"id":"1","name":"TV","inputSwitching":{"mode":"direct","inputs":inputs}}]);
        let mut draft = watch(json!({"2":"Old name"}));
        assert!(draft
            .check_inputs(&json!({}), &row(json!(["HDMI1"])))
            .is_ok());
        draft.set_input("1", Some("HDMI1")).unwrap();
        assert!(draft
            .check_inputs(&json!({}), &row(json!(["HDMI1"])))
            .is_ok());
        assert!(draft
            .check_inputs(&json!({}), &row(json!(["HDMI2"])))
            .is_err());
        assert!(draft.check_inputs(&json!({}), &json!([])).is_err());
    }
}
