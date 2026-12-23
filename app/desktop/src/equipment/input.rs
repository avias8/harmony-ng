//! The input mapper only reads Hub state and writes the reviewed key map.
//! No activity, device, plugin install or commissioning actions are issued.
use super::*;
use crate::{
    mapper::{Action as Edit, Draft, Source},
    model::Hub,
};
use p::api::{Call, Method, TIMEOUT};
use serde_json::json;
const BAD: &str = "Check the Hub, remote and administrator access, then reopen the mapper.";
const STALE: &str = "The Hub, remote or assignments changed. Reopen the mapper before saving.";
const LOST: &str = "Save not confirmed. Use Check Hub to read the map without sending it again.";
use crate::mapper::matter::MATTER;

// The plugin transport deliberately only accepts static API paths. Keep the
// route allowlist closed and match the same slot for loading and saving.
pub(super) fn paths(kind: r::Kind) -> Result<(&'static str, &'static str)> {
    macro_rules! rf {
        ($slot:literal) => {
            (
                concat!("/api/rf-mapping?slot=", $slot),
                concat!("/api/rf-mapping-save?slot=", $slot),
            )
        };
    }
    match kind {
        r::Kind::Ps3 => Ok(("/api/remote-mapping", "/api/remote-mapping-save")),
        r::Kind::Rf { slot: slot @ 1..=6 } => {
            Ok([rf!(1), rf!(2), rf!(3), rf!(4), rf!(5), rf!(6)][usize::from(slot) - 1])
        }
        _ => Err(BAD.into()),
    }
}

#[derive(Clone, PartialEq)]
pub enum Tab {
    Activities,
    Matter,
    Devices,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Photo,
    Keys,
    Assign,
}

#[derive(Clone)]
pub struct Editor {
    pub draft: Draft,
    pub hub: Hub,
    unit: String,
    pub tab: Tab,
    pub discard: bool,
    pub blocked: bool,
    pub page: Page,
}

pub(super) use crate::mapper::matter::{matter_device, targets};
impl Editor {
    pub fn load(link: &Link, remote: &Remote) -> Result<Self> {
        if !crate::mapper::supported(remote) {
            return Err(BAD.into());
        }
        let status = link.pin_panel()?;
        let unit = Source::unit_id(&status).ok_or(BAD)?.to_owned();
        if !Source::admin_for(&status, &unit) || !link.matches_unit(&unit) {
            return Err(BAD.into());
        }
        let mut hub = Hub::from_json(
            status,
            link.get("/api/activities")?["activities"].take(),
            link.get("/api/inventory")?["devices"].take(),
            json!({"state":0,"activity":"-1"}),
        )
        .filter(|h| h.admin)
        .ok_or(BAD)?;

        if link.demo && !hub.devices.iter().any(|dev| matter_device(&dev.raw)) {
            let cmds:Vec<_>=(1..=6).map(|i|json!({"name":format!("Button{i}"),"keyCode":format!("PLUGIN:harmony-matter:Button{i}")})).collect();
            hub.devices.push(crate::model::Device::from_row(json!({"id":"demo-matter","plugin":MATTER,"name":"Matter buttons","hideOnRemote":true,"commands":cmds})).unwrap());
        }
        let status_path = if remote.kind == r::Kind::Ps3 {
            "/api/bt-status"
        } else {
            "/api/rf/status"
        };
        let mut source = Source::read(remote, &link.get(status_path)?).map_err(|e| e.message())?;
        let plugins = link.get("/api/plugins")?;
        source.installed(&plugins).map_err(|e| e.message())?;
        let map = link.get(paths(remote.kind)?.0)?;
        let mut draft = Draft::open(remote.clone(), source, map, &hub).map_err(|e| e.message())?;
        draft.plugins = Source::plugin_state(&plugins).map_err(|e| e.message())?;
        draft.plugins.matter_ready |= link.demo;
        Ok(Self {
            tab: if matches!(draft.scope, crate::mapper::Scope::Device(_)) {
                Tab::Devices
            } else {
                Tab::Activities
            },
            draft,
            hub,
            unit,
            page: Page::Photo,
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
            || self.draft.plugins != fresh.draft.plugins
            || self.draft.before != fresh.draft.before
            || !self.hub.activities.iter().map(|a| &a.raw).eq(fresh
                .hub
                .activities
                .iter()
                .map(|a| &a.raw))
            || !self
                .hub
                .devices
                .iter()
                .map(|d| &d.raw)
                .eq(fresh.hub.devices.iter().map(|d| &d.raw))
        {
            return Err(STALE.into());
        }
        let (read, write) = paths(self.draft.remote.kind)?;
        let body = self.draft.map.to_string();
        if !Source::admin_for(&link.get("/api/status")?, &self.unit) {
            return Err(STALE.into());
        }
        let reply = link
            .call(Call {
                method: Method::Post,
                path: write,
                body: Some(body),
                timeout: TIMEOUT,
            })
            .map_err(|_| LOST)?;
        if reply["ok"].as_bool() != Some(true)
            || link.get(read).map_err(|_| LOST)? != self.draft.map
            || !Source::admin_for(&link.get("/api/status").map_err(|_| LOST)?, &self.unit)
        {
            return Err(LOST.into());
        }
        Ok(())
    }
    // Reconciliation is GET-only, even when the first POST never reached the Hub.
    fn reconcile(&self, link: &Link) -> Result<Self> {
        let mut fresh = Self::load(link, &self.draft.remote)?;
        if self.unit != fresh.unit || self.draft.source != fresh.draft.source {
            return Err(STALE.into());
        }
        if fresh.draft.map != self.draft.map {
            return Err("The Hub has a different map. Return to Remotes and review it before editing again.".into());
        }
        fresh.draft.scope = self.draft.scope.clone();
        fresh.draft.target = self.draft.target.clone();
        fresh.draft.selected = self.draft.selected.clone();
        fresh.draft.saved = true;
        fresh.tab = self.tab.clone();
        fresh.page = self.page;
        Ok(fresh)
    }
    pub fn select(&mut self, key: &str) {
        self.draft.selected = key.into();
        self.page = Page::Assign;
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
        if let Some(label) = self.draft.remote.display_model().companion_home_label(k) {
            return label.into();
        }
        match k {
            "WatchTVActivity" => "Watch TV activity".into(),
            "Dvr" => "DVR".into(),
            "select" => "Enter".into(),
            "selectbutton" => "Select".into(),
            "home" => "PS".into(),
            "back" => "Circle".into(),
            // The plugin writes these as one word.
            "topmenu" => "Top menu".into(),
            "popupmenu" => "Pop-up menu".into(),
            "previoustrack" => "Previous track".into(),
            "nexttrack" => "Next track".into(),
            "fastforward" => "Fast forward".into(),
            "stepback" => "Step back".into(),
            "stepforward" => "Step forward".into(),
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
    pub(super) fn check_input(&mut self, cx: &mut Context<Self>) {
        let Screen::Input(e) = &self.screen else {
            return;
        };
        if !e.blocked {
            return;
        }
        let pending = e.clone();
        self.work(
            "Reading the full map…",
            cx,
            move |link| pending.reconcile(&link),
            |s, reviewed, cx| s.go(Screen::Input(Box::new(reviewed)), cx),
        );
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
    fn radio_slot_routes_are_exact_and_disjoint() {
        for slot in 1..=6 {
            let (read, write) = paths(r::Kind::Rf { slot }).unwrap();
            assert_eq!(read, format!("/api/rf-mapping?slot={slot}"));
            assert_eq!(write, format!("/api/rf-mapping-save?slot={slot}"));
        }
        for slot in [0, 7, 255] {
            assert!(paths(r::Kind::Rf { slot }).is_err());
        }
    }

    #[test]
    fn radio_device_screen_saves_preserve_others_and_restore_commands() {
        let devices = crate::demo_home::home()
            .devices
            .into_iter()
            .map(|d| d.raw)
            .collect();
        let link = Link::preview(devices, vec![]);
        let remote = link
            .remotes()
            .unwrap()
            .list
            .list()
            .into_iter()
            .find(|r| r.kind == r::Kind::Rf { slot: 2 })
            .unwrap()
            .clone();
        let mut editor = Editor::load(&link, &remote).unwrap();
        let tv = editor.hub.device("1").unwrap();
        let hdmi = tv
            .commands
            .iter()
            .find(|c| c.name == "InputHDMI1")
            .unwrap()
            .clone();
        assert!(editor.draft.visible(tv, &hdmi));
        editor.edit(Edit::Toggle(hdmi.clone())).unwrap();
        editor.save(&link).unwrap();
        let mut fresh = Editor::load(&link, &remote).unwrap();
        assert!(!fresh.draft.visible(fresh.hub.device("1").unwrap(), &hdmi));
        fresh.edit(Edit::Toggle(hdmi.clone())).unwrap();
        fresh.save(&link).unwrap();
        let reopened = Editor::load(&link, &remote).unwrap();
        assert!(reopened
            .draft
            .visible(reopened.hub.device("1").unwrap(), &hdmi));
        for path in ["/api/rf-mapping?slot=1", "/api/remote-mapping"] {
            assert_eq!(link.get(path).unwrap(), json!({"activities":{}}));
        }
    }

    #[test]
    fn reconcile_after_interruption_never_posts_or_accepts_partial_readback() {
        let (base, remote) = fixture();
        let mut e = Editor::load(&base, &remote).unwrap();
        e.edit(Edit::Stop).unwrap();
        let mut interrupted = Link::live(move |call| {
            let post = matches!(call.method, Method::Post);
            let value = base.call(call)?;
            if post {
                Err("Lost reply".into())
            } else {
                Ok(value)
            }
        })
        .bound_to(Some("demo"));
        interrupted.demo = true;
        assert!(e.reconcile(&interrupted).is_err());
        assert_eq!(e.save(&interrupted), Err(LOST.into()));
        let mut readonly = Link::live(move |call| {
            assert!(matches!(call.method, Method::Get));
            interrupted.call(call)
        })
        .bound_to(Some("demo"));
        readonly.demo = true;
        let recovered = e.reconcile(&readonly).unwrap();
        assert!(recovered.draft.saved);
        assert!(!recovered.draft.dirty());
        assert_eq!(recovered.draft.map, e.draft.map);
        e.edit(Edit::Start("2".into())).unwrap();
        assert!(e.reconcile(&readonly).is_err());
    }
    #[test]
    fn photo_activity_matter_save_reopen_and_clear() {
        let (link, remote) = fixture();
        let mut e = Editor::load(&link, &remote).unwrap();
        assert_eq!(crate::mapper::keys(&e.draft.remote).count(), 51);
        for key in crate::mapper::keys(&e.draft.remote) {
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
    fn mapping_save_fences_the_last_read_and_never_replays_a_post() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering::SeqCst},
            Arc,
        };
        for scenario in [
            "switch",
            "lost-admin",
            "plugin",
            "interrupted",
            "number",
            "string",
            "partial",
        ] {
            let (base, remote) = fixture();
            let mut e = Editor::load(&base, &remote).unwrap();
            e.edit(Edit::Stop).unwrap();
            let writes = Arc::new(AtomicUsize::new(0));
            let posts = writes.clone();
            let reads = AtomicUsize::new(0);
            let mut link = Link::live(move |call| {
                if call.path == "/api/status" && reads.fetch_add(1, SeqCst) > 0 {
                    match scenario {
                        "switch" => return Ok(json!({"hub_id":"new","role":"admin"})),
                        "lost-admin" => {
                            return Ok(json!({"hub_id":"demo","role":"user","auth_enabled":false}))
                        }
                        _ => {}
                    }
                }
                if scenario == "plugin" && call.path == "/api/plugins" {
                    let mut data = base.call(call)?;
                    data["plugins"][0]["version"] = json!("changed");
                    return Ok(data);
                }
                if matches!(call.method, Method::Post) {
                    assert_eq!(call.path, "/api/remote-mapping-save");
                    posts.fetch_add(1, SeqCst);
                    return match scenario {
                        "number" => Ok(json!({"ok":1})),
                        "string" => Ok(json!({"ok":"true"})),
                        "partial" => Ok(json!({"ok":true})),
                        _ => Err("Disconnected".into()),
                    };
                }
                base.call(call)
            });
            link.demo = true;
            let changed = matches!(scenario, "switch" | "lost-admin" | "plugin");
            assert_eq!(
                e.save(&link),
                Err(if changed { STALE } else { LOST }.into()),
                "{scenario}"
            );
            assert_eq!(writes.load(SeqCst), usize::from(!changed), "{scenario}");
        }
    }
    #[test]
    fn equipment_writes_require_the_selected_administrator() {
        for status in [
            json!({"hub_id":"other","role":"admin"}),
            json!({"hub_id":"desk","role":"user"}),
        ] {
            let link = Link::live(move |call| {
                assert_eq!(call.path, "/api/status");
                Ok(status.clone())
            })
            .bound_to(Some("desk"));
            assert!(link.write("device-save", json!({"name":"TV"})).is_err());
        }
    }
    #[test]
    fn changed_identity_after_write_is_unconfirmed() {
        let (link, remote) = fixture();
        let mut e = Editor::load(&link, &remote).unwrap();
        e.edit(Edit::Stop).unwrap();
        let posted = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let sent = posted.clone();
        let mut changing = Link::live(move |call| {
            use std::sync::atomic::Ordering::SeqCst;
            if call.path == "/api/remote-mapping-save" {
                assert!(!sent.swap(true, SeqCst));
            } else if call.path == "/api/status" && sent.load(SeqCst) {
                return Ok(json!({"hub_id":"different"}));
            }
            link.call(call)
        });
        changing.demo = true;
        assert_eq!(e.save(&changing), Err(LOST.into()));
        assert!(posted.load(std::sync::atomic::Ordering::SeqCst));
    }
    #[test]
    fn dormant_bridge_and_unknown_buttons_block_edits() {
        let bridge = json!({"id":MATTER,"enabled":true,"running":true});
        assert!(
            Source::plugin_state(&json!({"plugins":[bridge]}))
                .unwrap()
                .matter_ready
        );
        assert!(
            !Source::plugin_state(&json!({"plugins":[bridge, bridge]}))
                .unwrap()
                .matter_ready
        );
        let (link, remote) = fixture();
        let mut e = Editor::load(&link, &remote).unwrap();
        e.draft.plugins.matter_ready = false;
        let c = targets(&e.hub)[0].1.clone();
        assert!(e.edit(Edit::Bind(c)).is_err());
        let mut plugins = link.get("/api/plugins").unwrap();
        let def = &mut plugins["plugins"][0]["manifest"]["remote_definition"];
        def["mapper"]["image"] = json!("b".repeat(64));
        assert!(e.draft.source.installed(&plugins).is_ok());
        assert!(e.draft.layout().is_none(), "an unknown photo gets the drawing");
        let def = &mut plugins["plugins"][0]["manifest"]["remote_definition"];
        def["buttons"]["00"] = json!("unknown");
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
