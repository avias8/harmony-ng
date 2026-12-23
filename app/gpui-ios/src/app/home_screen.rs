//! Hub overview and in-place setup. The remote keeps its own navigation state.
use crate::platform_actions::{control as android_node, Control as AndroidRole};
use super::{HngApp, Tab, card, navigation::device_icon, row, row_text};
use crate::{
    haptics,
    hub::{Hub, HubError},
    text_input::TextInput,
    theme::{self, size},
    ui::{self, Tone},
};
#[cfg(target_os = "android")]
use crate::android::TextContentType;
#[cfg(not(target_os = "android"))]
use gpui::TextContentType;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FontWeight, div, prelude::*, px,
};
use serde_json::{Value, json};

#[derive(Default)]
pub(super) struct Home {
    devices: bool,
    editing_activities: bool,
    pub(super) editor: Option<Editor>,
    pub remotes_from_home: bool,
    pub(super) carousel: super::carousel::Carousel,
}

#[cfg(not(target_os = "android"))]
pub(super) use crate::theme::activity_colours;

impl Home {
    /// Closes the name editor; false while it saves.
    #[cfg(not(target_os = "android"))]
    pub(super) fn close_editor(&mut self) -> bool {
        if self.editor.as_ref().is_some_and(|editor| editor.saving) {
            return false;
        }
        self.editor = None;
        true
    }

    pub(super) fn devices_shown(&self) -> bool {
        self.devices
    }

    pub(super) fn scroll_id(&self) -> &'static str {
        if self.editor.is_some() {
            "editor"
        } else if self.devices {
            "home-devices"
        } else {
            "home-activities"
        }
    }
}

pub(super) struct Editor {
    name: Entity<TextInput>,
    original_name: String,
    original: Change,
    change: Change,
    saving: bool,
    error: Option<String>,
}

impl Editor {
    pub(super) fn is_saving(&self) -> bool {
        self.saving
    }
}

#[derive(Clone, PartialEq)]
pub(super) enum Change {
    Activity { id: String, order: Option<u8> },
    Device { id: String, hidden: bool },
}

// Activity saves replace both sequences. Merge into a fresh copy from the Hub
// so that edits made in Setup since opening this screen are retained.
fn activity_body(
    list: Value,
    id: &str,
    name: Option<&str>,
    order: Option<u8>,
) -> Result<Value, HubError> {
    let mut body = list["activities"]
        .as_array()
        .and_then(|items| {
            items.iter().find(|a| {
                !id.is_empty()
                    && (a["id"] == id || a["id"].as_i64().is_some_and(|n| n.to_string() == id))
            })
        })
        .cloned()
        .ok_or_else(|| HubError::Bad("Activity no longer available. Refresh the list.".into()))?;
    if !body["startSequence"].is_array() || !body["stopSequence"].is_array() {
        return Err(HubError::Bad(
            "The Hub didn't return complete activity sequences.".into(),
        ));
    }
    if let Some(name) = name {
        body["name"] = json!(name);
    }
    if let Some(order) = order {
        body["order"] = json!(order);
    }
    Ok(body)
}

// Device saves are patches. Leave fields untouched when the phone user did
// not edit them, even if someone changed them in the desktop app meanwhile.
fn device_body(id: &str, name: Option<&str>, hidden: Option<bool>) -> Value {
    let mut body = json!({"deviceId": id});
    if let Some(name) = name {
        body["name"] = json!(name);
    }
    if let Some(hidden) = hidden {
        body["hideOnRemote"] = json!(hidden);
    }
    body
}

impl Change {
    fn save(self, original: Self, hub: Hub, name: Option<&str>) -> Result<(), HubError> {
        let response = match (self, original) {
            (
                Self::Activity { id, order },
                Self::Activity {
                    order: previous, ..
                },
            ) => {
                let order = order.filter(|_| order != previous);
                let body = activity_body(hub.get("/api/activities")?, &id, name, order)?;
                hub.post("/api/activity-save", body)?
            }
            (
                Self::Device { id, hidden },
                Self::Device {
                    hidden: previous, ..
                },
            ) => {
                if id.is_empty() || !hub.devices()?.iter().any(|device| device.id == id) {
                    return Err(HubError::Bad("Device no longer available.".into()));
                }
                let body = device_body(&id, name, (hidden != previous).then_some(hidden));
                hub.post("/api/device-save", body)?
            }
            _ => return Err(HubError::Bad("The selection changed.".into())),
        };
        if response["success"] == false || response["ok"] == false {
            return Err(HubError::Bad(
                response["error"].as_str().unwrap_or("Save failed").into(),
            ));
        }
        Ok(())
    }
}

impl HngApp {
    #[cfg(target_os = "android")]
    pub(super) fn dismiss_mobile_editor(&mut self, cx: &mut Context<Self>) {
        if self.home.editor.as_ref().is_some_and(|editor| !editor.saving) {
            self.home.editor = None;
            cx.notify();
        }
    }
    pub(super) fn open_home(&mut self, cx: &mut Context<Self>) {
        haptics::tap();
        self.sheet = None;
        self.home_open = true;
        // On an Android tablet the devices stay beside the remote. This is for the activities.
        if self.dual_pane() {
            self.home.devices = false;
        }
        self.peek_update(cx);
        cx.notify();
    }

    /// The card picked in the carousel: starts it, unless it is on already, and shows its remote.
    pub(super) fn activity_chosen(&mut self, id: &str, cx: &mut Context<Self>) {
        let on = self.running_activity().is_some_and(|r| r.id == id);
        if !on && self.pending.is_none() {
            self.start_activity(id.to_owned(), cx);
        }
        self.close_home(cx);
    }

    pub(super) fn edit_from_card(&mut self, name: &str, change: Change, cx: &mut Context<Self>) {
        self.home.editing_activities = false;
        self.begin_edit(name, change, cx);
    }

    fn close_home(&mut self, cx: &mut Context<Self>) {
        self.home_open = false;
        self.home.editing_activities = false;
        self.tab = Tab::Activity;
        self.open_device_page(None, cx);
    }
    /// Reads, quietly, whether the Hub has an update an admin can install, for the settings button.
    pub(super) fn peek_update(&mut self, cx: &mut Context<Self>) {
        let admin = self.login.as_ref().is_some_and(|l| l.role == "admin");
        let Some(hub) = self.hub.clone().filter(|_| admin) else {
            return;
        };
        if self.hubs.update_known() {
            return;
        }
        self.tasks.push(cx.spawn(async move |this, cx| {
            let update = cx
                .background_spawn(async move { hub.update_status() })
                .await;
            // not an admin, or no answer: leave the settings button unmarked
            this.update(cx, |this, cx| {
                if let Ok(u) = update {
                    this.hubs.set_update(u);
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    fn begin_edit(&mut self, title: &str, change: Change, cx: &mut Context<Self>) {
        let name = cx.new(|cx| {
            let mut input = TextInput::new("Name", TextContentType::Unspecified, cx);
            input.set_text(title, cx);
            input
        });
        self.home.editor = Some(Editor {
            name,
            original_name: title.to_owned(),
            original: change.clone(),
            change,
            saving: false,
            error: None,
        });
        cx.notify();
    }

    fn save_edit(&mut self, cx: &mut Context<Self>) {
        let (Some(editor), Some(hub)) = (&mut self.home.editor, self.hub.clone()) else {
            return;
        };
        if editor.saving {
            return;
        }
        let name = editor.name.read(cx).text().trim().to_owned();
        if name.is_empty() {
            editor.error = Some("Enter a name.".into());
            cx.notify();
            return;
        }
        let name = (name != editor.original_name).then_some(name);
        if name.is_none() && editor.original == editor.change {
            self.home.editor = None;
            cx.notify();
            return;
        }
        let original = editor.original.clone();
        editor.saving = true;
        editor.error = None;
        let change = editor.change.clone();
        cx.notify();
        self.tasks.push(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { change.save(original, hub, name.as_deref()) })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.home.editor = None;
                        this.reload(true, cx);
                        this.show_snack("Saved to Hub", false, cx);
                    }
                    Err(HubError::Unauthorized) => this.session_rejected(cx),
                    Err(e) => {
                        super::announce_status(&e);
                        if let Some(editor) = &mut this.home.editor {
                            editor.error = Some(e.to_string());
                            editor.saving = false;
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn editor_view(&self, editor: &Editor, cx: &mut Context<Self>) -> Div {
        let mut form = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(ui::screen_title(match editor.change {
                Change::Activity { .. } => "Edit activity",
                Change::Device { .. } => "Edit device",
            }))
            .child(ui::section_label("Name"))
            .child(editor.name.clone());
        match editor.change {
            Change::Activity { order, .. } => {
                let mut line = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .pl_4()
                    .pr_2()
                    .py_2()
                    .rounded(px(16.))
                    .bg(theme::card())
                    .border_1()
                    .border_color(theme::border())
                    .child(div().flex_1().child("Display order"));
                for (icon, delta) in [("minus", -1), ("plus", 1)] {
                    if delta == 1 {
                        line = line.child(order.map(|o| o.to_string()).unwrap_or("–".into()));
                    }
                    line = line.child(
                        ui::round_button(icon, icon, theme::key(), theme::text()).size(px(44.)).on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if let Some(Editor {
                                    change: Change::Activity { order, .. },
                                    saving: false,
                                    ..
                                }) = &mut this.home.editor
                                {
                                    *order = Some(
                                        order
                                            .unwrap_or(1)
                                            .saturating_add_signed(delta)
                                            .clamp(1, 99),
                                    );
                                    cx.notify();
                                }
                            }),
                        ),
                    );
                }
                form = form.child(line).child(ui::subtitle(
                    "Lower numbers appear first on the Hub and remotes.",
                ));
            }
            Change::Device { hidden, .. } => {
                form = form
                    .child(
                        row("visibility", false)
                            .rounded(px(16.))
                            .bg(theme::card())
                            .border_1()
                            .border_color(theme::border())
                            .child(row_text(
                                "Show on remote",
                                if hidden { "Hidden" } else { "Visible" },
                            ))
                            .children(crate::platform_actions::control("Show on remote",
                                if hidden { crate::platform_actions::Control::SwitchOff } else { crate::platform_actions::Control::SwitchOn }))
                            .child(ui::switch(!hidden))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                if let Some(Editor {
                                    change: Change::Device { hidden, .. },
                                    saving: false,
                                    ..
                                }) = &mut this.home.editor
                                {
                                    *hidden = !*hidden;
                                    cx.notify();
                                }
                            })),
                    )
                    .child(ui::subtitle(
                        "Physical remotes update the next time you sync their configuration.",
                    ));
            }
        }
        form.when_some(editor.error.clone(), |d, e| d.child(ui::error_text(e)))
            .child(
                ui::button(
                    "save",
                    if editor.saving {
                        "Saving…"
                    } else {
                        "Save to Hub"
                    },
                    Tone::Filled,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.save_edit(cx))),
            )
            .when(!editor.saving, |d| {
                d.child(
                    ui::button("cancel", "Cancel", Tone::Tonal).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            this.home.editor = None;
                            cx.notify();
                        },
                    )),
                )
            })
    }

    /// What can be added or changed, under the list it is about.
    fn home_links(&self, devices: bool, cx: &mut Context<Self>) -> Div {
        let link = |i: usize, icon: &'static str, title: &'static str, detail: &'static str, first: bool| {
            row(("home-link", i), !first)
                .children(android_node(title, AndroidRole::Button))
                .child(ui::icon_tile(icon, false))
                .child(row_text(title, detail))
                .child(ui::icon("chevron-right", 18., theme::outline()))
        };
        let mut list = card();
        if devices {
            #[cfg(any(target_vendor = "apple", target_os = "android"))]
            {
                list = list.child(
                    link(0, "plus", "Add or manage devices", "Infrared codes, updates and activities", true)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_library(cx))),
                );
            }
            list = list.child(
                link(1, "download", "Device plugins", "Apple TV and other network devices",
                    cfg!(not(any(target_vendor = "apple", target_os = "android"))))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_device_plugins(cx))),
            );
        }
        let title = if cfg!(target_os = "android") { "Open Hub in browser" } else { "Open full setup" };
        if !devices {
            // Quiet, under the cards.
            return div().flex().justify_center().child(
                div()
                    .id("full-setup")
                    .children(android_node(title, AndroidRole::Button))
                    .h(px(48.))
                    .px_4()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(size::BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(gpui::white().opacity(0.66))
                    .active(|s| s.opacity(0.6))
                    .child(ui::icon("sliders", 18., gpui::white().opacity(0.66)))
                    .child(title)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Some(hub) = &this.hub {
                            crate::platform_actions::open(cx, &hub.origin);
                        }
                    })),
            );
        }
        list.child(
            link(2, "sliders", title, "Create activities and edit their steps", false).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(hub) = &this.hub {
                        crate::platform_actions::open(cx, &hub.origin);
                    }
                }),
            ),
        )
    }

    pub(super) fn can_edit(&self) -> bool {
        self.login.as_ref().is_none_or(|l| l.role == "admin")
    }

    /// Activities, Devices or Remotes.
    pub(super) fn home_segments(&self, cx: &mut Context<Self>) -> Div {
        let glass = gpui::white();
        let mut sections = ui::segments()
            .rounded_full()
            .bg(glass.opacity(0.08))
            .border_color(glass.opacity(0.14));
        for (i, title) in ["Activities", "Devices", "Remotes"].into_iter().enumerate() {
            let selected = i == usize::from(self.home.devices);
            sections = sections.child(
                ui::segment(("section", i), title, selected)
                    .rounded_full()
                    .text_color(glass.opacity(if selected { 1. } else { 0.66 }))
                    .when(selected, |d| d.bg(glass.opacity(0.2)))
                    .child(title)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        haptics::tap();
                        this.home.editing_activities = false;
                        if i == 2 {
                            this.home.remotes_from_home = true;
                            this.open_remotes(cx);
                        } else {
                            this.home.devices = i == 1;
                            cx.notify();
                        }
                    })),
            );
        }
        sections
    }

    pub(super) fn home_view(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(editor) = &self.home.editor {
            return self.editor_view(editor, cx).into_any_element();
        }
        let devices = self.home.devices;
        let editable = self.can_edit();
        let editing = editable && self.home.editing_activities;
        let mut body = div().flex().flex_col().gap_3();
        let large = crate::wall::is_ipad();
        let mut sections = self.home_segments(cx);

        if editable && if devices { !self.devices.is_empty() } else { !self.activities.is_empty() } {
            sections = div()
                .flex()
                .items_center()
                .gap_2()
                .child(sections.flex_1().when(large, |d| d.max_w(px(460.))))
                .when(large, |d| d.child(div().flex_1()))
                .child(
                    div()
                        .id("edit-activities")
                        .children(android_node(if editing { "Done" } else if devices { "Edit devices" } else { "Edit activities" }, AndroidRole::Button))
                        .h(px(48.))
                        .px_2()
                        .flex()
                        .items_center()
                        .rounded(px(16.))
                        .active(|s| s.opacity(0.6))
                        .text_color(theme::accent())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(size::BODY))
                        .when(editing, |d| {
                            d.h(px(40.))
                                .px_4()
                                .rounded_full()
                                .bg(theme::action_face())
                                .text_color(theme::on_accent())
                        })
                        .child(if editing { "Done" } else { "Edit" })
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            haptics::tap();
                            this.home.editing_activities = !this.home.editing_activities;
                            cx.notify();
                        })),
                );
        }

        if let Some(e) = &self.remote_error {
            body =
                body.child(self.error_row(e.clone(), cx))
                    .child(ui::button("retry", "Try again", Tone::Tonal).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.reload(true, cx)),
                    ));
        }
        if !self.loaded {
            return body
                .when(self.remote_error.is_none(), |d| {
                    d.child(ui::subtitle("Loading Hub…"))
                })
                .into_any_element();
        }
        let roomy = self.roomy();
        body = body.child(sections);
        // Preserve the complete inventory for existing activity bindings.
        let visible: Vec<_> = self
            .devices
            .iter()
            .filter(|d| !d.hide_in_devices_tab)
            .collect();
        let count = if devices { visible.len() } else { self.activities.len() };
        #[cfg(target_os = "android")]
        let tiles = (!devices).then(|| self.activity_tiles(editing, cx));
        #[cfg(not(target_os = "android"))]
        let tiles = None::<Div>;
        let list = if let Some(tiles) = tiles {
            tiles
        } else {
            let mut list = if roomy { div().grid().grid_cols(2).gap_3() } else { card() };
            for (i, d) in visible.into_iter().enumerate() {
                let name = d.name.clone();
                let id = d.id.clone();
                let hidden = d.hide_on_remote;
                let detail =
                    if hidden { "Hidden on remote".into() } else { crate::profiles::detail(d) };
                list = list.child(
                    row(("item", i), i > 0 && !roomy)
                        .when(roomy, |d| {
                            d.min_w_0()
                                .rounded(px(20.))
                                .bg(theme::card())
                                .border_1()
                                .border_color(theme::border())
                        })
                        .children(android_node(&name, AndroidRole::Button))
                        .child(ui::icon_tile(device_icon(d), false))
                        .child(row_text(name.clone(), detail))
                        .child(if editing {
                            ui::icon("sliders", 20., theme::accent())
                        } else {
                            ui::icon("chevron-right", 18., theme::outline())
                        })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if editing {
                                let change = Change::Device { id: id.clone(), hidden };
                                this.edit_from_card(&name, change, cx);
                            } else {
                                this.home_open = false;
                                this.tab = Tab::Devices;
                                this.open_device_page(Some(id.clone()), cx);
                            }
                        })),
                );
            }
            list
        };
        if count == 0 {
            body = body.child(if devices {
                ui::empty("devices", "No devices yet", "Add your first device and its remote appears here.")
            } else {
                ui::empty("tv", "No activities yet", if cfg!(target_os = "android") {
                    "Make your first one on the Hub’s web page."
                } else {
                    "Make your first one in the full setup."
                })
            });
        } else {
            body = body.child(list);
        }
        let body = body.when(editable, |d| {
            #[cfg(all(target_os = "android", not(feature = "companion-only")))]
            let d = d.child(ui::button("android-setup", "Open Harmony-NG Setup", Tone::Tonal)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.leave_remote();
                    cx.emit(hng_android_platform::Switch);
                })));
            d.child(self.home_links(devices, cx))
        });
        body.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_edit_preserves_setup_and_targets_id_even_with_duplicate_names() {
        let original = json!({
            "id":42,"type":"WatchTV","icon":"tv.png","name":"TV","order":2,
            "startSequence":[{"deviceId":"1","command":"PowerOn","hold":300}],
            "stopSequence":[{"deviceId":"1","command":"PowerOff"}],
            "deviceIds":["1","2"],"extra":{"next":true}
        });
        let list = json!({"activities":[{"id":"41","name":"TV"},original]});
        let mut expected = original;
        expected["name"] = json!("Living room");
        expected["order"] = json!(5);
        assert_eq!(
            activity_body(list, "42", Some("Living room"), Some(5)).unwrap(),
            expected
        );
    }

    #[test]
    fn activity_edit_refuses_missing_or_incomplete_records() {
        let list = json!({"activities":[{"id":"5","startSequence":[]}]});
        for id in ["5", "6", ""] {
            assert!(activity_body(list.clone(), id, Some("Name"), None).is_err());
        }
    }

    #[test]
    fn editing_just_the_name_keeps_the_hubs_order() {
        let list =
            json!({"activities":[{"id":"7","startSequence":[],"stopSequence":[],"order":8}]});
        let body = activity_body(list, "7", Some("Watch TV"), None).unwrap();
        assert_eq!(body["order"], 8);
        assert_eq!(body["id"], "7");
    }

    #[test]
    fn device_edits_send_only_changed_fields() {
        assert_eq!(
            device_body("5", Some("TV"), None),
            json!({"deviceId":"5","name":"TV"})
        );
        assert_eq!(
            device_body("5", None, Some(false)),
            json!({"deviceId":"5","hideOnRemote":false})
        );
    }

    #[test]
    fn changing_order_keeps_the_latest_name() {
        let list = json!({"activities":[{"id":"7","name":"Renamed from desktop","startSequence":[],"stopSequence":[]}]});
        let body = activity_body(list, "7", None, Some(3)).unwrap();
        assert_eq!(body["name"], "Renamed from desktop");
        assert_eq!(body["order"], 3);
    }
}
