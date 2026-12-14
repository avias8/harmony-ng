//! The input mapper only reads Hub state and writes the reviewed key map.
//! No activity, device, plugin install or commissioning actions are issued.
use super::*;
use crate::{
    mapper::{Action as Edit, Draft, Source},
    model::{Command, Hub},
};
use p::api::{Call, Method, TIMEOUT};
use serde_json::json;
const BAD: &str = "Check the Hub, remote and administrator access, then reopen the mapper.";
const STALE: &str = "The Hub, remote or assignments changed. Reopen the mapper before saving.";
const LOST: &str = "Save could not be confirmed. Reopen the mapper to check what was saved.";
const MATTER: &str = p::matter::MATTER_ID;

#[derive(Clone, PartialEq)]
pub enum Tab {
    Activities,
    Matter,
    Devices,
}
#[derive(Clone)]
pub struct Editor {
    pub draft: Draft,
    pub hub: Hub,
    unit: Option<String>,
    pub tab: Tab,
    pub matter_ready: bool,
    pub discard: bool,
    pub blocked: bool,
}

pub fn matter_device(raw: &Value) -> bool {
    raw["plugin"] == MATTER || (raw["plugin"].is_null() && raw["type"] == "plugin:harmony-matter")
}
fn button_id(name: &str) -> Option<u8> {
    let n = name.strip_prefix("Button")?.parse::<u8>().ok()?;
    ((1..=7).contains(&n) && name == format!("Button{n}")).then_some(n)
}
pub fn targets(h: &Hub) -> Vec<(String, Command)> {
    let mut out = vec![];
    for d in h.devices.iter().filter(|d| matter_device(&d.raw)) {
        for c in &d.commands {
            let Some(n) = button_id(&c.name) else {
                continue;
            };
            if !d.distinct(c) || c.body()["plugin"].as_str().is_some_and(|p| p != MATTER) {
                continue;
            }
            let row = d.raw["commands"]
                .as_array()
                .and_then(|rows| rows.iter().find(|v| v["name"] == c.name));
            if let Some(code) = row
                .and_then(|v| v["keyCode"].as_str())
                .filter(|code| !code.is_empty())
            {
                if code != format!("PLUGIN:{MATTER}:Button{n}") {
                    continue;
                }
            }
            let label = row
                .and_then(|r| r["label"].as_str())
                .filter(|s| !s.trim().is_empty() && s.len() <= 64 && !s.contains(char::is_control));
            let mut text = format!("Button {n}");
            if let Some(label) = label {
                text.push_str(" · ");
                text.push_str(label)
            }
            if d.name != "Matter buttons" {
                text = format!("{} · {text}", d.name)
            }
            out.push((text, c.clone()))
        }
    }
    out
}
impl Editor {
    pub fn load(link: &Link, remote: &Remote) -> Result<Self> {
        if remote.kind != r::Kind::Ps3 {
            return Err(BAD.into());
        }
        let status = link.get("/api/status")?;
        let unit = status["hub_id"].as_str().map(str::to_owned);
        let mut hub = Hub::from_json(
            status,
            link.get("/api/activities")?["activities"].take(),
            link.get("/api/inventory")?["devices"].take(),
            json!({"state":0,"activity":"-1"}),
        )
        .filter(|h| h.admin)
        .ok_or(BAD)?;

        if link.demo {
            let cmds:Vec<_>=(1..=6).map(|i|json!({"name":format!("Button{i}"),"keyCode":format!("PLUGIN:harmony-matter:Button{i}")})).collect();
            hub.devices.push(crate::model::Device::from_row(json!({"id":"demo-matter","plugin":MATTER,"name":"Matter buttons","hideOnRemote":true,"commands":cmds})).unwrap());
        }
        let mut source =
            Source::read(remote, &link.get("/api/bt-status")?).map_err(|e| e.message())?;
        let plugins = link.get("/api/plugins")?;
        if !plugins["plugins"].is_array() {
            return Err(BAD.into());
        }
        source.installed(&plugins).map_err(|e| e.message())?;
        let active = link.demo
            || plugins["plugins"].as_array().is_some_and(|rows| {
                rows.iter().any(|p| {
                    p["id"] == MATTER
                        && p["enabled"] == true
                        && p["running"] == true
                        && p["compatible"] != false
                })
            });
        let map = link.get("/api/remote-mapping")?;
        let mut draft = Draft::open(remote.clone(), source, map, &hub).map_err(|e| e.message())?;
        draft.target = hub
            .devices
            .iter()
            .find(|d| !matter_device(&d.raw))
            .map(|d| d.id.clone());
        Ok(Self {
            draft,
            hub,
            unit,
            matter_ready: active,
            tab: Tab::Activities,
            discard: false,
            blocked: false,
        })
    }
    pub fn save(&self, link: &Link) -> Result<()> {
        if self.blocked || !self.draft.dirty() || !self.hub.admin {
            return Err(BAD.into());
        }
        let fresh = Self::load(link, &self.draft.remote)?;
        if self.hub.name != fresh.hub.name
            || self.unit != fresh.unit
            || self.draft.source != fresh.draft.source
            || self.matter_ready != fresh.matter_ready
            || self.draft.before != fresh.draft.before
            || !self
                .hub
                .activities
                .iter()
                .map(|a| (&a.id, &a.name))
                .eq(fresh.hub.activities.iter().map(|a| (&a.id, &a.name)))
            || !self
                .hub
                .devices
                .iter()
                .map(|d| &d.raw)
                .eq(fresh.hub.devices.iter().map(|d| &d.raw))
        {
            return Err(STALE.into());
        }
        let reply = link
            .call(Call {
                method: Method::Post,
                path: "/api/remote-mapping-save",
                body: Some(self.draft.map.to_string()),
                timeout: TIMEOUT,
            })
            .map_err(|_| LOST)?;
        if reply["ok"] != true
            || link.get("/api/remote-mapping").map_err(|_| LOST)? != self.draft.map
        {
            return Err(LOST.into());
        }
        Ok(())
    }
    pub fn label(&self, k: &str) -> String {
        if let Some(s) = self
            .draft
            .source
            .profile
            .as_ref()
            .and_then(|p| p.buttons.get(k))
            .filter(|s| s.as_str() != k)
        {
            return s.clone();
        }
        match k {
            "select" => "Enter".into(),
            "selectbutton" => "Select".into(),
            "home" => "PS".into(),
            "back" => "Circle".into(),
            _ => crate::remote_art::key_words(k),
        }
    }
    pub fn describe(&self, k: &str) -> String {
        let d = &self.draft;
        let (b, prefix) = if d.binding(k).is_object() {
            (d.binding(k), "")
        } else if let Some(b) = d.inherited(k) {
            (b, "Inherited · ")
        } else {
            return "Unassigned".into();
        };
        let action = b["action"].as_str().or(b["type"].as_str());
        let text = match action {
            Some("activity_start") => format!(
                "Start {}",
                b["activityId"]
                    .as_str()
                    .and_then(|id| self.hub.activity(id))
                    .map_or("unknown activity", |a| &a.name)
            ),
            Some("activity_stop") => "Stop current activity".into(),
            _ => {
                let dev = b["deviceId"].as_str().and_then(|id| self.hub.device(id));
                let command = b["command"].as_str().unwrap_or("Existing command");
                if dev.is_some_and(|x| matter_device(&x.raw)) {
                    format!(
                        "Matter · {}",
                        targets(&self.hub)
                            .into_iter()
                            .find(|(_, c)| c.name == command && b["deviceId"] == c.device)
                            .map(|(text, _)| text)
                            .unwrap_or_else(|| command.into())
                    )
                } else {
                    format!("{} · {command}", dev.map_or("Device", |d| &d.name))
                }
            }
        };
        format!("{prefix}{text}")
    }
    fn edit(&mut self, action: Edit) -> Result<()> {
        if let Edit::Bind(ref c) = action {
            if self
                .hub
                .device(&c.device)
                .is_some_and(|dev| matter_device(&dev.raw))
                && (!self.matter_ready || !targets(&self.hub).iter().any(|(_, v)| v == c))
            {
                return Err("Check Matter in Setup first.".into());
            }
        }
        self.draft.edit(&self.hub, action).map_err(|e| e.message())
    }
}
impl Panel {
    pub(super) fn map_input(&mut self, remote: Remote, cx: &mut Context<Self>) {
        self.work(
            "Checking remote and assignments…",
            cx,
            move |link| Editor::load(&link, &remote),
            |s, e, cx| s.go(Screen::Input(Box::new(e)), cx),
        )
    }
    pub(super) fn input_change(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Editor),
    ) {
        if let Screen::Input(e) = &mut self.screen {
            if !e.blocked {
                change(e);
                self.problem = None;
                self.notice = None;
                cx.notify()
            }
        }
    }
    pub(super) fn input_edit(&mut self, edit: Edit, cx: &mut Context<Self>) {
        if let Screen::Input(e) = &mut self.screen {
            if !e.blocked {
                self.problem = e.edit(edit).err();
                self.notice = None;
                cx.notify()
            }
        }
    }
    pub(super) fn save_input(&mut self, cx: &mut Context<Self>) {
        let Screen::Input(e) = &mut self.screen else {
            return;
        };
        if e.blocked || !e.draft.dirty() {
            return;
        }
        let pending = e.clone();
        e.blocked = true;
        self.changed = true;
        self.work(
            "Saving and checking assignments…",
            cx,
            move |link| pending.save(&link),
            |s, _, cx| {
                if let Screen::Input(e) = &mut s.screen {
                    e.blocked = false;
                    e.draft.before = e.draft.map.clone();
                    e.draft.saved = true;
                    cx.notify()
                }
            },
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Link, Remote) {
        let link = Link::preview(vec![], vec![p::PS3_BD_REMOTE_ID.into()]);
        let remote = link.remotes().unwrap().list.ps3.unwrap();
        (link, remote)
    }
    #[test]
    fn photo_activity_matter_save_reopen_and_clear() {
        let (link, remote) = fixture();
        let mut e = Editor::load(&link, &remote).unwrap();
        assert_eq!(crate::input_art::PS3.len(), 51);
        for &(key, _, _) in crate::input_art::PS3 {
            assert!(e.draft.allows(key))
        }
        e.draft.selected = "home".into();
        e.edit(Edit::Start("2".into())).unwrap();
        e.draft.selected = "red".into();
        let targets = targets(&e.hub);
        assert_eq!(targets.len(), 6);
        e.edit(Edit::Bind(targets[1].1.clone())).unwrap();
        e.draft.scope = crate::mapper::Scope::Activity("2".into());
        assert!(e.describe("red").contains("Inherited"));
        e.edit(Edit::Bind(targets[2].1.clone())).unwrap();
        e.save(&link).unwrap();
        let mut saved = Editor::load(&link, &remote).unwrap();
        assert_eq!(
            saved.draft.map["activities"]["-1"]["ps3:home"]["activityId"],
            "2"
        );
        assert_eq!(
            saved.draft.map["activities"]["-1"]["ps3:red"]["command"],
            "Button2"
        );
        assert_eq!(
            saved.draft.map["activities"]["2"]["ps3:red"]["command"],
            "Button3"
        );
        assert!(saved.describe("red").contains("Matter"));
        saved.draft.selected = "red".into();
        saved.edit(Edit::Clear).unwrap();
        saved.save(&link).unwrap();
        assert!(Editor::load(&link, &remote)
            .unwrap()
            .draft
            .binding("red")
            .is_null());
    }
    #[test]
    fn stale_draft_never_overwrites_newer_map() {
        let (link, remote) = fixture();
        let mut e = Editor::load(&link, &remote).unwrap();
        let mut old = e.clone();
        e.edit(Edit::Stop).unwrap();
        old.edit(Edit::Start("1".into())).unwrap();
        e.save(&link).unwrap();
        assert_eq!(old.save(&link), Err(STALE.into()));
        assert_eq!(link.get("/api/remote-mapping").unwrap(), e.draft.map);
    }
    #[test]
    fn dormant_bridge_and_unregistered_art_block_edits() {
        let (link, remote) = fixture();
        let mut e = Editor::load(&link, &remote).unwrap();
        e.matter_ready = false;
        let c = targets(&e.hub)[0].1.clone();
        assert!(e.edit(Edit::Bind(c)).is_err());
        let mut plugins = link.get("/api/plugins").unwrap();
        plugins["plugins"][0]["manifest"]["remote_definition"]["mapper"]["image"] =
            json!("b".repeat(64));
        assert!(e.draft.source.installed(&plugins).is_err());
        assert!(!e.draft.dirty());
    }
    #[test]
    fn only_real_button_commands_are_candidates() {
        let mut h = crate::demo_home::home();
        h.devices.push(crate::model::Device::from_row(json!({"id":"40","name":"Bridge","plugin":"harmony-matter","commands":[{"name":"Button1","label":"Curtains"},{"name":"Button02"},{"name":"Button8"},{"name":"Button3","keyCode":"PLUGIN:other:Button3"},{"name":"PowerOn"}]})).unwrap());
        let result = targets(&h);
        assert_eq!(result.len(), 1);
        assert!(result[0].0.contains("Curtains"));
        assert_eq!(result[0].1.body()["deviceId"], "40");
    }
}
