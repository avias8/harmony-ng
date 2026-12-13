//! Declarative input profiles. A plugin describes its controls and setup;
//! it never picks a write endpoint, a map namespace or a device action.
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub transport: String,
    pub buttons: BTreeMap<String, String>,
    pub steps: Vec<String>,
}

fn plain(v: &Value, max: usize) -> Option<&str> {
    v.as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= max && !s.contains(char::is_control))
}

fn ident(v: &Value, max: usize) -> Option<&str> {
    plain(v, max).filter(|s| {
        s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
    })
}

impl Profile {
    pub fn parse(manifest: &Value) -> Option<Self> {
        if manifest["kind"] != "remote" || manifest.get("device_definition").is_some() {
            return None;
        }
        let id = ident(&manifest["id"], 64)?.to_owned();
        let def = &manifest["remote_definition"];
        let transport = ident(&def["transport"], 64)?.to_owned();
        let map = &def["mapper"];
        if def.get("mapper").is_some() && map["version"] != 1 {
            return None;
        }
        let mut buttons = BTreeMap::new();
        let raw = def["buttons"].as_object()?;
        if !(1..=64).contains(&raw.len()) {
            return None;
        }
        for v in raw.values() {
            let name = ident(v, 23)?;
            buttons.insert(name.into(), name.into());
        }
        if let Some(labels) = map.get("labels") {
            for (name, label) in labels.as_object()? {
                *buttons.get_mut(name)? = plain(label, 64)?.into();
            }
        }
        let mut steps = Vec::new();
        if let Some(items) = map.get("setup_steps") {
            let rows = items.as_array()?;
            if rows.len() > 6 {
                return None;
            }
            for row in rows {
                steps.push(plain(row, 180)?.into())
            }
        } else if let Some(hint) = def.get("pairing_hint") {
            steps.push(plain(hint, 180)?.into());
        }
        Some(Self {
            id,
            transport,
            buttons,
            steps,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn a_second_input_can_supply_setup_and_button_names_without_a_new_ui() {
        let mut m = json!({"id":"test-pad","kind":"remote","remote_definition":{
          "transport":"example-v1","buttons":{"01":"go","02":"next"},
          "mapper":{"version":1,"labels":{"go":"Start music"},"setup_steps":["Wake the pad.","Choose a button."]}}});
        let p = Profile::parse(&m).unwrap();
        assert_eq!(p.buttons["go"], "Start music");
        assert_eq!(p.steps.len(), 2);
        m["kind"] = json!("device");
        assert!(Profile::parse(&m).is_none());
        m["kind"] = json!("remote");
        m["remote_definition"]["mapper"]["labels"]["unknown"] = json!("Phantom");
        assert!(Profile::parse(&m).is_none());
        m["remote_definition"]["mapper"] = json!({"version":2});
        assert!(Profile::parse(&m).is_none());
        m["remote_definition"]["mapper"] = json!({"version":1,"setup_steps":["x".repeat(181)]});
        assert!(Profile::parse(&m).is_none());
    }
}
