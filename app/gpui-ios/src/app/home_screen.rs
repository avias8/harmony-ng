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
}

pub(super) use crate::theme::activity_colours;

/// The overview's panel, a little brighter than the activity's tile.
fn hero_tint(icon: &str) -> u32 {
    match icon {
        "game" => 0x2b5a4c,
        "movie" => 0x4b3d74,
        "music" => 0x6a3f47,
        _ => 0x175672,
    }
}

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
enum Change {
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
        self.peek_update(cx);
        cx.notify();
    }

    /// Two tiles a row on a phone, three where each still keeps a phone's tile width.
    fn tile_columns(&self) -> u16 {
        #[cfg(target_os = "android")]
        {
            let pane = if self.dual_pane() {
                super::tablet::hub_width(self.viewport)
            } else if self.wide_panel() {
                return 2;
            } else {
                self.viewport.0
            };
            if pane >= 580. { 3 } else { 2 }
        }
        #[cfg(not(target_os = "android"))]
        { 2 }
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
        list.child(
            link(2, "sliders", title, "Create activities and edit their steps", !devices).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(hub) = &this.hub {
                        crate::platform_actions::open(cx, &hub.origin);
                    }
                }),
            ),
        )
    }

    pub(super) fn home_view(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(editor) = &self.home.editor {
            return self.editor_view(editor, cx).into_any_element();
        }
        let devices = self.home.devices;
        let editable = self.login.as_ref().is_none_or(|l| l.role == "admin");
        // Six large cards fit in three rows. Larger collections share one Edit
        // action, keeping each smaller tile a single, unambiguous tap target.
        let compact = !devices && self.activities.len() > if self.roomy() { 9 } else { 6 };
        let editing = editable && self.home.editing_activities;
        let mut body = div()
            .flex()
            .flex_col()
            .gap_4()
            .when(compact, |d| d.gap_2p5());
        let mut sections = ui::segments();
        for (i, title) in ["Activities", "Devices", "Remotes"].into_iter().enumerate() {
            let selected = i == usize::from(devices);
            sections = sections.child(
                ui::segment(("section", i), title, selected)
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

        if editable && if devices { !self.devices.is_empty() } else { !self.activities.is_empty() } {
            sections = div()
                .flex()
                .items_center()
                .gap_2()
                .child(sections.flex_1())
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
        let running = self.running_activity();
        let target = self.target.as_ref().or(self.pending.as_ref());
        let (caption, title) = match target {
            Some(id) if id == "-1" => ("Power", "Turning off…".to_owned()),
            Some(id) => (
                "Starting",
                self.activity_name(id).unwrap_or_else(|| "Activity…".into()),
            ),
            None => match running {
                Some(a) => ("On now", a.name.clone()),
                None => ("Standby", "Everything’s off".into()),
            },
        };
        let caption = match self.playing_line().filter(|_| running.is_some() && target.is_none()) {
            Some(playing) => format!("{caption} · {playing}").into(),
            None => gpui::SharedString::from(caption),
        };
        let spoken = format!("{caption}. {title}");
        // Nothing for a remote to work.
        let idle = running.is_none()
            && target.is_none()
            && (crate::wall::is_ipad() || (self.activities.is_empty() && self.devices.is_empty()));
        let dual = self.dual_pane();
        let mut controls = div().flex().items_center().gap_2().when(idle, |d| d.hidden()).when(!dual, |d| d.child(
            div()
                .id("remote")
                .children(android_node("Remote", AndroidRole::Button))
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_center()
                .gap_2()
                .h(px(44.))
                .rounded_full()
                .bg(theme::on_accent_container())
                .text_color(theme::on_accent())
                .text_size(px(size::BODY))
                .font_weight(FontWeight::MEDIUM)
                // With large text there is room for the word alone.
                .when(!self.narrow(), |d| {
                    d.child(ui::icon("remote", 20., theme::on_accent()))
                })
                .child(if running.is_some() {
                    "Remote"
                } else {
                    "Open remote"
                })
                .active(|d| d.opacity(0.75))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_home(cx))),
        ));
        if running.is_some() && target.is_none() {
            controls = controls
                .child(
                    ui::round_button("fix", "fix", theme::key(), theme::text())
                        .size(px(44.))
                        .when(dual, |d| {
                            d.w_auto()
                                .gap_2()
                                .px_4()
                                .text_size(px(size::BODY))
                                .child("Fix a problem")
                        })
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.close_home(cx);
                            this.start_help(cx);
                        })),
                )
                // Beside the remote, its own power key is already on screen.
                .when(!dual, |d| d.child(
                    ui::round_button("off", "power", theme::power(), theme::on_power())
                        .size(px(44.))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.power_off(cx))),
                ));
        }
        // Beside the sidebar the overview has one column, with more tiles to a row.
        let roomy = self.roomy();
        let wide = self.wide_panel() && !roomy;
        // The panel takes the colour of what is on.
        let tint = target
            .and_then(|id| self.activities.iter().find(|a| &a.id == id))
            .or(running.filter(|_| target.is_none()))
            .map_or(0x1b2a40, |a| hero_tint(ui::activity_icon(a)));
        let header = if wide {
            ui::hub_panel(tint)
                .flex_col()
                .px_3()
                .py_4()
                .gap_2()
                .child(ui::hub_art(if self.short_panel() { 80. } else { 112. }))
                .child(ui::subtitle(caption))
                .child(div().max_w_full().truncate().text_size(px(size::SHEET_TITLE))
                    .font_weight(FontWeight::SEMIBOLD).child(title))
                .child(controls.w_full().mt_1())
        } else {
                ui::hub_panel(tint)
                    .px_4()
                    .flex_row_reverse()
                    .when(compact, |d| d.py_3())
                    .child(ui::hub_art_in_card(if compact { 76. } else if self.narrow() { 64. } else { 88. }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .when(!compact || target.is_some(), |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_color(theme::on_accent_container())
                                        .text_size(px(size::SUBTITLE))
                                        .when(running.is_some() && target.is_none(), |d| {
                                            d.child(ui::dot(theme::live()))
                                        })
                                        .when(target.is_some(), |d| {
                                            d.child(ui::dot(theme::warning()))
                                        })
                                        .child(div().min_w_0().truncate().child(caption)),
                                )
                            })
                            .child(
                                div()
                                    .children(android_node(&spoken, AndroidRole::Text))
                                    // A long name gets two smaller lines instead of an end cut off.
                                    .map(|d| {
                                        if title.chars().count() > 18 && !compact && !roomy {
                                            d.text_size(px(18.))
                                                .line_height(px(22.))
                                                .line_clamp(2)
                                                .text_ellipsis()
                                                .overflow_hidden()
                                        } else {
                                            d.text_size(px(22.)).truncate()
                                        }
                                    })
                                    .font_weight(FontWeight::BOLD)
                                    .child(title),
                            )
                            .child(controls.mt_2().when(roomy, |d| d.max_w(px(360.)))),
                    )
        };
        let mut side = None;
        if wide {
            side = Some(body.w(gpui::relative(0.44)).max_w(px(360.)).flex_none().child(header));
            body = div().flex().flex_col().gap_3().flex_1().min_w_0();
        } else {
            body = body.child(header);
        }
        body = body.child(sections);
        // Preserve the complete inventory for existing activity bindings.
        let visible: Vec<_> = self
            .devices
            .iter()
            .filter(|d| !d.hide_in_devices_tab)
            .collect();
        let count = if devices {
            visible.len()
        } else {
            self.activities.len()
        };
        let mut list = if devices && roomy {
            div().grid().grid_cols(2).gap_3()
        } else if devices {
            card()
        } else {
            // Extra activities flow into new rows in the page's vertical scroller.
            div()
                .grid()
                .grid_cols(if roomy { 3 } else { self.tile_columns() })
                .gap_3()
                .when(compact, |d| d.gap_2p5())
        };
        for i in 0..count {
            let (title, detail, icon, on, change) = if devices {
                let d = visible[i];
                let detail = if d.hide_on_remote {
                    "Hidden on remote".into()
                } else {
                    crate::profiles::detail(d)
                };
                (
                    d.name.clone(),
                    detail,
                    device_icon(d),
                    false,
                    Change::Device {
                        id: d.id.clone(),
                        hidden: d.hide_on_remote,
                    },
                )
            } else {
                let a = &self.activities[i];
                let on = running.is_some_and(|r| r.id == a.id);
                let n = a.device_ids.len();
                let detail = if on {
                    "On now".into()
                } else if target == Some(&a.id) {
                    "Starting…".into()
                } else if cfg!(target_os = "android") && n == 0 {
                    // Older configurations can have command sequences with
                    // devices but no deviceIds list.
                    "Start activity".into()
                } else if n == 1 {
                    "1 device".into()
                } else {
                    format!("{n} devices")
                };
                (
                    a.name.clone(),
                    detail,
                    ui::activity_icon(a),
                    on,
                    Change::Activity {
                        id: a.id.clone(),
                        order: a.order.map(|o| o as u8),
                    },
                )
            };
            let name = title.clone();
            let item = if devices {
                row(("item", i), i > 0 && !roomy)
                    .when(roomy, |d| {
                        d.min_w_0()
                            .rounded(px(20.))
                            .bg(theme::card())
                            .border_1()
                            .border_color(theme::border())
                    })
                    .children(android_node(&title, AndroidRole::Button))
                    .child(ui::icon_tile(icon, on))
                    .child(row_text(title, detail))
                    .child(if editing {
                        ui::icon("sliders", 20., theme::accent())
                    } else {
                        ui::icon("chevron-right", 18., theme::outline())
                    })
            } else {
                let (tint, accent) = activity_colours(icon);
                let accent = gpui::Hsla::from(gpui::rgb(accent));
                div()
                    .id(("item", i))
                    .children(android_node(&title, if on { AndroidRole::Selected } else { AndroidRole::Button }))
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap_3()
                    .p_3()
                    .rounded(px(21.))
                    .border_1()
                    .border_color(if on {
                        accent
                    } else {
                        gpui::rgba(0xffffff0c).into()
                    })
                    .bg(gpui::linear_gradient(
                        150.,
                        gpui::linear_color_stop(gpui::rgb(tint), 0.),
                        gpui::linear_color_stop(theme::card(), 1.),
                    ))
                    .active(|s| s.opacity(0.7))
                    // The last of an odd number has the row to itself.
                    .when(!roomy && count % 2 == 1 && i + 1 == count, |d| d.col_span(2))
                    .map(|tile| {
                        if compact {
                            tile.relative()
                                .p_1()
                                .h(px(90.))
                                .gap_1p5()
                                .rounded(px(17.))
                                .items_center()
                                .justify_center()
                                .overflow_hidden()
                                .child(ui::icon(icon, 26., accent))
                                .child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .flex_col()
                                        .h(px(34.))
                                        .justify_center()
                                        .child(
                                            div()
                                                .text_center()
                                                .line_height(px(17.))
                                                .text_size(px(size::BODY))
                                                .line_clamp(2)
                                                .overflow_hidden()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(title),
                                        ),
                                )
                                .when(editing, |d| {
                                    d.child(div().absolute().right_2().top_2().child(ui::icon(
                                        "sliders",
                                        16.,
                                        theme::text(),
                                    )))
                                })
                                .when(on && !editing, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .right_3()
                                            .top_3()
                                            .child(ui::dot(theme::live())),
                                    )
                                })
                        } else if !roomy && count % 2 == 1 && i + 1 == count {
                            tile.flex_row()
                                .items_center()
                                .px_4()
                                .py_4()
                                .child(ui::icon(icon, 32., accent))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .truncate()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(size::SUBTITLE))
                                                .text_color(if on { accent } else { theme::muted() })
                                                .child(detail),
                                        ),
                                )
                                .when(editing, |d| {
                                    d.child(ui::icon("sliders", 20., theme::text()))
                                })
                                .when(on && !editing, |d| d.child(ui::dot(theme::live())))
                        } else {
                            tile.child(
                                div()
                                    .h(px(40.))
                                    .flex()
                                    .items_center()
                                    .px_1()
                                    .justify_between()
                                    .child(ui::icon(icon, 32., accent))
                                    .when(editing, |d| {
                                        d.child(ui::icon("sliders", 20., theme::text()))
                                    })
                                    .when(on && !editing, |d| d.child(ui::dot(theme::live()))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .px_1()
                                    .pb_1()
                                    .child(
                                        div()
                                            .line_height(px(20.))
                                            .line_clamp(2)
                                            .text_ellipsis()
                                            .overflow_hidden()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(size::SUBTITLE))
                                            .text_color(if on { accent } else { theme::muted() })
                                            .child(detail),
                                    ),
                            )
                        }
                    })
            };
            list = list.child(
                item.on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| match &change {
                        Change::Device { .. } if editing => {
                            this.home.editing_activities = false;
                            this.begin_edit(&name, change.clone(), cx);
                        }
                        Change::Device { id, .. } => {
                            this.home_open = false;
                            this.tab = Tab::Devices;
                            this.open_device_page(Some(id.clone()), cx);
                        }
                        Change::Activity { .. } if editing => {
                            this.home.editing_activities = false;
                            this.begin_edit(&name, change.clone(), cx);
                        }
                        Change::Activity { id, .. } => {
                            if !on && this.pending.is_none() {
                                this.start_activity(id.clone(), cx);
                            }
                            this.close_home(cx);
                        }
                    }),
                ),
            );
        }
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
        match side {
            Some(left) => div().flex().gap_4().items_start().child(left).child(body).into_any_element(),
            None => body.into_any_element(),
        }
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
