//! An editor is isolated from live controls. No actions from an edited
//! sequence are executed on the Hub when browsing, previewing or saving.
use super::*;
use crate::{
    edit::{self, Draft, Kind, DELAYS, OPTIONS, START, STOP},
    icons::device_icon,
    model::{number, text},
    ui::{
        button, caption, card, command_words, control, icon_button, icon_label_button, icon_tile,
        input_words, line, notice, page_bar, segment, segments, small, stack, step_row, switch,
        warning, Style,
    },
};
use hng_desktop::inputs;
use serde_json::json;

pub struct Editor {
    pub(super) draft: Draft,
    unconfirmed: bool,
    unit: Option<String>,
    name: Entity<TextField>,
    order: Entity<TextField>,
    delays: [Entity<TextField>; 4],
    seq: &'static str,
    device: Option<String>,
    /// The included device whose inputs are listed.
    input: Option<String>,
    timing: Option<usize>,
    delay: Entity<TextField>,
    hold: Entity<TextField>,
    search: Entity<TextField>,
}

type Check<T> = Result<T, &'static str>;

fn input(label: &'static str, value: &str, cx: &mut Context<Companion>) -> Entity<TextField> {
    let editor = field(label, label, cx);
    set(&editor, value, cx);
    editor
}
fn integer(field: &Entity<TextField>, cx: &App) -> Check<i64> {
    field
        .read(cx)
        .text()
        .trim()
        .parse()
        .map_err(|_| "Use a whole number for each time or order.")
}

impl Editor {
    fn new(draft: Draft, unit: Option<String>, cx: &mut Context<Companion>) -> Self {
        let value = &draft.value;
        let name = input("Name", text(value, "name"), cx);
        let order = input(
            "Order",
            &number(&value["order"]).unwrap_or(1).to_string(),
            cx,
        );
        let delays = DELAYS.map(|(field, label, default, _)| {
            input(
                label,
                &number(&value[field]).unwrap_or(default).to_string(),
                cx,
            )
        });
        let search = field("Sequence command search", "Find a command", cx);
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        Self {
            draft,
            unconfirmed: false,
            unit,
            name,
            order,
            delays,
            seq: START,
            device: None,
            input: None,
            timing: None,
            delay: input("Delay in milliseconds", "1000", cx),
            hold: input("Hold in milliseconds", "0", cx),
            search,
        }
    }
    fn prepared(&self, cx: &App) -> Check<Draft> {
        if self.timing.is_some() {
            return Err("Apply the step timing or cancel that change first.");
        }
        let mut draft = self.draft.clone();
        draft.value["name"] = json!(self.name.read(cx).text().trim());
        match draft.kind {
            Kind::Activity => {
                let order = integer(&self.order, cx)?;
                if order != number(&draft.value["order"]).unwrap_or(1) || draft.original.is_none() {
                    draft.value["order"] = json!(order);
                }
            }
            Kind::Device => {
                for (field, (k, _, default, _)) in self.delays.iter().zip(DELAYS) {
                    let n = integer(field, cx)?;
                    if n != number(&draft.value[k]).unwrap_or(default) {
                        draft.value[k] = json!(n);
                    }
                }
            }
        }
        Ok(draft)
    }
    /// Whether leaving would lose something.
    pub(super) fn changed(&self, cx: &App) -> bool {
        if self.unconfirmed {
            return false;
        }
        if self.draft.original.is_some() {
            return !self.unchanged(cx);
        }
        !self.name.read(cx).text().trim().is_empty()
            || ["deviceIds", START, STOP].iter().any(|k| {
                self.draft.value[k]
                    .as_array()
                    .is_some_and(|v| !v.is_empty())
            })
    }
    fn unchanged(&self, cx: &App) -> bool {
        self.prepared(cx)
            .is_ok_and(|d| d.original.as_ref() == Some(&d.value))
    }
    fn clear_step(&mut self, cx: &mut Context<Companion>) {
        self.device = None;
        self.timing = None;
        set(&self.search, "", cx);
        set(&self.delay, "1000", cx);
        set(&self.hold, "0", cx);
    }
}

impl Companion {
    pub fn open_editor(&mut self, new: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.may_operate() {
            return;
        }
        let Some(hub) = self.hub.as_ref().filter(|h| h.admin) else {
            return;
        };
        let draft = if new {
            let order = hub
                .activities
                .iter()
                .filter_map(|a| number(&a.raw["order"]))
                .max()
                .unwrap_or(0);
            Ok(Draft::new(order.saturating_add(1)))
        } else {
            match &self.page {
                Page::Activity(k) => hub
                    .activity(k)
                    .ok_or("Refresh the activity list.")
                    .and_then(Draft::activity),
                Page::Device(k) => hub
                    .device(k)
                    .map(Draft::device)
                    .ok_or("Refresh the device list."),
                _ => return,
            }
        };
        match draft {
            Ok(draft) => {
                let editor = Editor::new(draft, hub.unit.clone(), cx);
                window.focus(&editor.name.read(cx).focus_handle(cx), cx);
                self.editor = Some(editor);
                self.leaving = false;
                self.sidebar = false;
                self.problem = None;
                self.feedback = None;
            }
            Err(msg) => self.problem = Some(msg.into()),
        }
        cx.notify();
    }
    fn change(
        &mut self,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut Editor, &mut Context<Self>) -> Check<()>,
    ) {
        if self.pending.is_some() {
            return;
        }
        if let Some(editor) = self.editor.as_mut() {
            self.problem = action(editor, cx).err().map(String::from);
            cx.notify();
        }
    }
    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        if self.pending.is_some()
            || !self.online
            || !self.hub.as_ref().is_some_and(|h| h.admin && !h.state.busy)
        {
            return;
        }
        let Some(editor) = self.editor.as_ref().filter(|e| !e.unconfirmed) else {
            return;
        };
        let draft = match editor.prepared(cx) {
            Ok(draft) => draft,
            Err(msg) => {
                self.problem = Some(msg.into());
                cx.notify();
                return;
            }
        };
        let existing = draft.original.is_some();
        self.problem = None;
        let Some(client) = self.client.clone() else {
            if let Some(hub) = self.hub.as_mut() {
                match demo::save(hub, &draft) {
                    Ok(()) => {
                        self.editor = None;
                        if !existing {
                            if let Some(key) = hub
                                .activities
                                .iter()
                                .find(|a| number(&a.raw["id"]) == Some(hub.activities.len() as i64))
                            {
                                self.page = Page::Activity(key.id.clone());
                                self.follow = false;
                            }
                        }
                        self.feedback = Some(("Saved in this demo".into(), Instant::now()));
                    }
                    Err(msg) => self.problem = Some(msg.into()),
                }
            }
            cx.notify();
            return;
        };
        let unit = self.editor.as_ref().and_then(|editor| editor.unit.clone());
        self.pending = Some("Saving…");
        let session = self.session;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.save(&draft, unit.as_deref()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if session != this.session {
                    return;
                }
                this.pending = None;
                match result {
                    Ok(()) => {
                        this.editor = None;
                        if !existing {
                            this.follow = false;
                            this.page = Page::Home;
                        }
                        this.feedback = Some(("Saved on the Hub".into(), Instant::now()));
                        this.refresh(cx);
                    }
                    Err(Error::SaveUnconfirmed) => {
                        if let Some(editor) = &mut this.editor {
                            editor.unconfirmed = true;
                        }
                        this.need_sync = true;
                    }
                    Err(e) => this.failed(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn edit_view(&self, hub: &Hub, editor: &Editor, cx: &mut Context<Self>) -> AnyElement {
        let activity = editor.draft.kind == Kind::Activity;
        let narrow = self.width < 895.;
        let heading = if editor.draft.original.is_none() {
            "New activity"
        } else if activity {
            "Edit activity"
        } else {
            "Edit device"
        };
        let back = icon_button(
            "discard",
            "close",
            if editor.unconfirmed {
                "Close"
            } else {
                "Cancel"
            },
            self.pending.is_none(),
            cx,
            |this, w, cx| this.leave(w, cx),
        );
        let header =
            page_bar(back, heading, text(&editor.draft.value, "name").to_owned()).child(button(
                "save",
                self.pending.unwrap_or("Save"),
                Style::Accent,
                self.pending.is_none()
                    && self.online
                    && !hub.state.busy
                    && editor.timing.is_none()
                    && !editor.unconfirmed,
                cx,
                |this, _, cx| this.save(cx),
            ));
        let mut left = stack()
            .gap_4()
            .when(!narrow, |v| v.w(px(348.)).flex_none())
            .when(narrow, |v| v.w_full());
        left = left.child(
            card()
                .child(caption("Name"))
                .child(editor.name.clone())
                .when(activity, |v| {
                    v.child(caption("Place in the list, 1 to 99"))
                        .child(editor.order.clone())
                }),
        );
        if activity {
            let mut members = card()
                .gap(px(6.))
                .child(caption("Devices"))
                .child(small("Choose what this activity uses.").pb(px(4.)));
            for (i, d) in hub.devices.iter().enumerate() {
                let key = d.id.clone();
                members = members.child(toggle_row(
                    format!("member-select{i}"),
                    Some(device_icon(text(&d.raw, "type"))),
                    &d.name,
                    editor.draft.includes(&key),
                    cx,
                    move |this, _, cx| {
                        this.change(cx, |e, cx| {
                            e.draft.toggle(&key)?;
                            if e.device.as_ref() == Some(&key) {
                                e.clear_step(cx);
                            }
                            e.input = None;
                            Ok(())
                        });
                    },
                ));
                if editor.draft.includes(&d.id) {
                    members = members.children(self.input_row(hub, d, i, editor, cx));
                }
            }
            if hub.devices.is_empty() {
                members = members.child(small("Add devices in Harmony-NG Setup first."));
            }
            left = left.child(members);
        } else {
            let mut options = card().gap(px(6.)).child(caption("Behavior").pb(px(4.)));
            for (k, label) in OPTIONS {
                let selected = editor.draft.value[k] == true;
                options = options.child(toggle_row(
                    k,
                    None,
                    label,
                    selected,
                    cx,
                    move |this, _, cx| {
                        this.change(cx, |e, _| {
                            e.draft.value[k] = json!(!selected);
                            Ok(())
                        });
                    },
                ));
            }
            left = left.child(options);
        }
        let right = if activity {
            self.sequence_view(hub, editor, cx)
        } else {
            self.device_view(editor, cx)
        };
        let layout = div()
            .flex()
            .w_full()
            .max_w(px(1120.))
            .items_start()
            .gap(px(18.))
            .p(px(if narrow { 16. } else { 24. }))
            .when(narrow, |v| v.flex_col())
            .child(left)
            .child(
                stack()
                    .min_w_0()
                    .when(narrow, |v| v.w_full())
                    .when(!narrow, |v| v.flex_1())
                    .child(right),
            );
        stack()
            .size_full()
            .child(header)
            .children(self.leaving_card(cx))
            .when_some(self.problem.as_ref(), |v, p| v.child(notice(p)))
            .when(editor.unconfirmed, |v| {
                v.child(notice(&Error::SaveUnconfirmed.message()))
            })
            .when(
                self.need_sync && !editor.unconfirmed && self.problem.is_none(),
                |v| {
                    v.child(notice(
                        "The Hub changed. Saving will check for conflicting edits.",
                    ))
                },
            )
            .child(scroll::area(
                "edit-scroll",
                div().flex_1().min_h_0(),
                line().justify_center().child(layout),
            ))
            .into_any_element()
    }
    /// Which input this activity needs on one included device.
    fn input_row(
        &self,
        hub: &Hub,
        d: &model::Device,
        i: usize,
        editor: &Editor,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let names = inputs::names(&d.raw, input_shape(hub));
        let chosen = editor.draft.input(&d.id);
        if !hub.input_switching || (names.is_empty() && chosen.is_none()) {
            return None;
        }
        let open = editor.input.as_ref() == Some(&d.id);
        let key = d.id.clone();
        let label = format!(
            "Input · {}",
            chosen.map_or("Leave unchanged".into(), input_words)
        );
        let head = line()
            .px_2()
            .py_2()
            .gap_2()
            .rounded(px(9.))
            .bg(theme::nav())
            .hover(|s| s.bg(theme::key_raised()))
            .child(div().flex_1().truncate().child(
                small(label.clone()).when(chosen.is_some(), |v| v.text_color(theme::live())),
            ))
            .child(icons::glyph(
                if open { "DirectionUp" } else { "DirectionDown" },
                icons::MUTED,
                14.,
            ));
        let mut out = stack().gap_2().pl_4().child(
            control(
                head,
                format!("input-pick{i}"),
                format!("{label}, {}", d.name),
                true,
                cx,
                move |this, _, cx| {
                    this.change(cx, |e, _| {
                        e.input = (!open).then(|| key.clone());
                        Ok(())
                    })
                },
            )
            .aria_expanded(open),
        );
        if open {
            let mut options = line().flex_wrap().gap_2();
            let list = std::iter::once(None).chain(names.iter().copied().map(Some));
            for (n, option) in list.enumerate() {
                let key = d.id.clone();
                let value = option.map(str::to_owned);
                options = options.child(button(
                    format!("input-{i}-{n}"),
                    option.map_or("Leave unchanged".into(), input_words),
                    if option == chosen {
                        Style::Selected
                    } else {
                        Style::Normal
                    },
                    true,
                    cx,
                    move |this, _, cx| {
                        this.change(cx, |e, _| {
                            e.draft.set_input(&key, value.as_deref())?;
                            e.input = None;
                            Ok(())
                        })
                    },
                ));
            }
            out = out.child(options);
        }
        out = out
            .children(input_warning(&editor.draft.value, d, input_shape(hub)).map(|m| warning(&m)));
        Some(out)
    }
    /// Leave the device editor for its input settings. They save on their own,
    /// so an unsaved draft here would go stale.
    pub(super) fn edit_inputs(&mut self, device: String, cx: &mut Context<Self>) {
        if self.editor.as_ref().is_some_and(|e| !e.unchanged(cx)) {
            return;
        }
        self.editor = None;
        self.problem = None;
        self.open_inputs(device, cx)
    }
    fn device_view(&self, editor: &Editor, cx: &mut Context<Self>) -> Div {
        let mut delays = card().child(caption("Delays in milliseconds"));
        for (field, (_, label, _, max)) in editor.delays.iter().zip(DELAYS) {
            delays = delays.child(
                line()
                    .w_full()
                    .justify_between()
                    .gap_2()
                    .child(
                        stack()
                            .flex_1()
                            .child(label)
                            .child(small(format!("0–{max} ms"))),
                    )
                    .child(div().w(px(112.)).child(field.clone())),
            );
        }
        let mut section = stack().gap_4().child(delays);
        if let Some(mask) = editor.draft.value["controlPort"]
            .as_i64()
            .filter(|v| (0..=0x7f).contains(v))
        {
            let outputs = self.hub.as_ref().map(|h| h.ir_outputs).unwrap_or(3);
            let all_mask: i64 = (1i64 << outputs) - 1;
            let mut header = line()
                .justify_between()
                .items_center()
                .child(caption("Infrared emitters"));
            if outputs >= 7 {
                header = header.child(
                    line()
                        .gap_1()
                        .child(button(
                            "ir-all",
                            "All",
                            Style::Normal,
                            (mask & all_mask) != all_mask,
                            cx,
                            move |this, _, cx| {
                                this.change(cx, |e, _| {
                                    e.draft.value["controlPort"] = json!(all_mask);
                                    Ok(())
                                });
                            },
                        ))
                        .child(button(
                            "ir-none",
                            "None",
                            Style::Normal,
                            mask != 0,
                            cx,
                            move |this, _, cx| {
                                this.change(cx, |e, _| {
                                    e.draft.value["controlPort"] = json!(0);
                                    Ok(())
                                });
                            },
                        )),
                );
            }
            let mut emitters = card().child(header);
            let can_pulse = self.online && self.pending.is_none();
            for idx in 0..outputs {
                let bit = 1i64 << idx;
                let label = if idx == 0 {
                    "Hub".to_owned()
                } else {
                    format!("Blaster {idx}")
                };
                let pulse_label = label.clone();
                emitters = emitters.child(
                    line()
                        .gap_2()
                        .items_center()
                        .child(div().flex_1().child(toggle_row(
                            format!("ir{bit}"),
                            None,
                            &label,
                            mask & bit != 0,
                            cx,
                            move |this, _, cx| {
                                this.change(cx, |e, _| {
                                    e.draft.value["controlPort"] = json!(mask ^ bit);
                                    Ok(())
                                });
                            },
                        )))
                        .child(button(
                            format!("pulse-ir-{bit}"),
                            "Pulse",
                            Style::Normal,
                            can_pulse,
                            cx,
                            move |this, _, cx| {
                                this.pulse_ir(bit, pulse_label.clone(), cx);
                            },
                        )),
                );
            }
            section = section.child(emitters);
        }
        if let Some(original) = editor.draft.original.as_ref().filter(|d| inputs::listed(d)) {
            let key = text(original, "id").to_owned();
            let shape = self.hub.as_ref().map(input_shape);
            let names = inputs::names(original, shape.unwrap_or_default());
            let clean = editor.unchanged(cx);
            let free = self.online
                && self.pending.is_none()
                && !self.need_sync
                && !editor.unconfirmed
                && self.hub.as_ref().is_some_and(|h| !h.state.busy);
            let about = if !clean {
                "Save or cancel your changes here first.".to_owned()
            } else if names.is_empty() {
                "Let activities switch this device to the right input.".to_owned()
            } else {
                names.join("  ·  ")
            };
            section = section.child(
                card()
                    .child(caption("Input switching"))
                    .child(small(about))
                    .child(line().child(button(
                        "input-switching",
                        if names.is_empty() {
                            "Set up inputs"
                        } else {
                            "Change inputs"
                        },
                        Style::Normal,
                        clean && free,
                        cx,
                        move |this, _, cx| this.edit_inputs(key.clone(), cx),
                    ))),
            );
        }
        section
    }

    fn sequence_view(&self, hub: &Hub, editor: &Editor, cx: &mut Context<Self>) -> Div {
        let mut tabs = segments();
        for (s, label) in [(START, "When it starts"), (STOP, "When it stops")] {
            tabs = tabs.child(segment(
                s,
                label,
                editor.seq == s,
                editor.timing.is_none(),
                cx,
                move |this, _, cx| {
                    this.change(cx, |e, cx| {
                        e.clear_step(cx);
                        e.seq = s;
                        Ok(())
                    });
                },
            ));
        }
        let seq = editor.seq;
        let steps = editor.draft.steps(seq);
        let mut section = card()
            .gap(px(6.))
            .child(
                line()
                    .flex_wrap()
                    .gap_2()
                    .justify_between()
                    .child(caption("Steps"))
                    .child(tabs),
            )
            .child(small("They run in this order. Editing here sends nothing.").pb(px(4.)));
        if steps.is_empty() {
            section = section.child(small("No steps yet. Add one below."));
        }
        for (i, row) in steps.iter().enumerate() {
            let mut buttons = line().gap_1();
            let unlocked = editor.timing.is_none();
            if matches!(text(row, "type"), "Command" | "BTCommand" | "Delay" | "") {
                buttons = buttons.child(icon_button(
                    format!("time{i}"),
                    "clock",
                    "Edit timing",
                    unlocked,
                    cx,
                    move |this, _, cx| {
                        this.change(cx, |e, cx| {
                            e.clear_step(cx);
                            e.timing = Some(i);
                            let row = &e.draft.steps(seq)[i];
                            set(
                                &e.delay,
                                &number(&row["delay"]).unwrap_or(0).to_string(),
                                cx,
                            );
                            set(&e.hold, &number(&row["hold"]).unwrap_or(0).to_string(), cx);
                            Ok(())
                        })
                    },
                ));
            }
            for (change, key, label, enable) in [
                (-1, "DirectionUp", "Move up", i > 0),
                (1, "DirectionDown", "Move down", i + 1 < steps.len()),
                (0, "close", "Remove step", true),
            ] {
                buttons = buttons.child(icon_button(
                    format!("step{i}-{change}"),
                    key,
                    label,
                    enable && unlocked,
                    cx,
                    move |this, _, cx| {
                        this.change(cx, |e, _| {
                            e.draft.move_or_delete(seq, i, change);
                            Ok(())
                        })
                    },
                ));
            }
            let compact = self.width < 640.;
            section = section.child(
                div()
                    .flex()
                    .flex_none()
                    .when(compact, |v| v.flex_col())
                    .when(!compact, |v| v.items_center())
                    .gap_2()
                    .pl(px(12.))
                    .pr(px(6.))
                    .py(px(6.))
                    .rounded(px(12.))
                    .bg(theme::key())
                    .child(step_row(steps, i, hub).when(!compact, |v| v.flex_1()))
                    .child(buttons),
            );
            if editor.timing == Some(i) {
                section = section.child(
                    stack()
                        .gap_2()
                        .child(small("Delay after step (ms)"))
                        .child(editor.delay.clone())
                        .when(edit::can_hold(row), |v| {
                            v.child(small("Hold (ms)")).child(editor.hold.clone())
                        })
                        .child(
                            line()
                                .gap_2()
                                .child(button(
                                    "cancel-time",
                                    "Cancel",
                                    Style::Normal,
                                    true,
                                    cx,
                                    |this, _, cx| {
                                        this.change(cx, |e, cx| {
                                            e.clear_step(cx);
                                            Ok(())
                                        })
                                    },
                                ))
                                .child(button(
                                    "apply-time",
                                    "Apply",
                                    Style::Accent,
                                    true,
                                    cx,
                                    move |this, _, cx| {
                                        this.change(cx, |e, cx| {
                                            e.draft.timing(
                                                seq,
                                                i,
                                                integer(&e.delay, cx)?,
                                                integer(&e.hold, cx)?,
                                            )?;
                                            e.clear_step(cx);
                                            Ok(())
                                        })
                                    },
                                )),
                        ),
                );
            }
        }
        let mut body = stack().gap_4().child(section);
        if editor.timing.is_none() {
            let mut add = card().child(caption("Add a step"));
            let wait = line()
                .gap_2()
                .pt_3()
                .border_t_1()
                .border_color(theme::divider())
                .child(small("Or a wait, in milliseconds").flex_1())
                .child(div().w(px(104.)).child(editor.delay.clone()))
                .child(icon_label_button(
                    "add-wait",
                    Some("clock"),
                    "Add wait",
                    Style::Normal,
                    true,
                    cx,
                    |this, _, cx| {
                        this.change(cx, |e, cx| {
                            let ms = integer(&e.delay, cx)?;
                            e.draft.add(e.seq, json!({"type":"Delay","delay":ms}))
                        })
                    },
                ));
            let mut devices = line().flex_wrap().gap_2();
            for (i, d) in hub
                .devices
                .iter()
                .enumerate()
                .filter(|(_, d)| editor.draft.includes(&d.id))
            {
                let key = d.id.clone();
                let selected = editor.device.as_ref() == Some(&key);
                devices = devices.child(button(
                    format!("choose-command{i}"),
                    d.name.clone(),
                    if selected {
                        Style::Selected
                    } else {
                        Style::Normal
                    },
                    true,
                    cx,
                    move |this, _, cx| {
                        this.change(cx, |e, cx| {
                            e.device = (!selected).then(|| key.clone());
                            set(&e.search, "", cx);
                            Ok(())
                        })
                    },
                ));
            }
            add = add
                .child(small(
                    if editor.draft.value["deviceIds"]
                        .as_array()
                        .is_some_and(|d| !d.is_empty())
                    {
                        "A command of one of its devices"
                    } else {
                        "Choose the devices first. Their commands can be steps."
                    },
                ))
                .child(devices);
            if let Some(d) = editor.device.as_ref().and_then(|k| hub.device(k)) {
                let query = editor.search.read(cx).text().trim().to_lowercase();
                let mut commands = stack().gap(px(1.));
                for (i, c) in d.commands.iter().enumerate() {
                    let sub = c.subtitle();
                    let words = command_words(&c.name);
                    let label = if sub.is_empty() {
                        words
                    } else {
                        format!("{words} · {sub}")
                    };
                    if !format!("{} {label}", c.name)
                        .to_lowercase()
                        .contains(&query)
                    {
                        continue;
                    }
                    let mut step = c.body();
                    step["type"] = json!("Command");
                    let row = line()
                        .rounded(px(9.))
                        .flex_none()
                        .px(px(10.))
                        .h(px(36.))
                        .gap_2()
                        .hover(|s| s.bg(theme::key()))
                        .child(div().flex_1().truncate().child(label.clone()))
                        .child(icons::glyph("plus", icons::BLUE, 15.));
                    commands = commands.child(control(
                        row,
                        format!("append{i}"),
                        label,
                        d.distinct(c),
                        cx,
                        move |this, _, cx| {
                            this.change(cx, |e, cx| {
                                e.draft.add(e.seq, step.clone())?;
                                e.clear_step(cx);
                                Ok(())
                            })
                        },
                    ));
                }
                add = add.child(editor.search.clone()).child(scroll::area(
                    "add-scroll",
                    div().max_h(px(240.)),
                    commands,
                ));
            }
            body = body.child(add.child(wait));
        }
        body
    }
}

/// Where this Hub keeps the names of a device's inputs.
pub fn input_shape(hub: &Hub) -> inputs::Shape {
    let devices = hub.devices.iter().map(|d| &d.raw);
    inputs::Shape::pick(hub.input_list, &hub.version, devices)
}
/// A chosen input that can't work as saved, or start steps that repeat it.
pub fn input_warning(
    activity: &serde_json::Value,
    d: &model::Device,
    shape: inputs::Shape,
) -> Option<String> {
    let target = inputs::target(activity, &d.id)?;
    if !inputs::names(&d.raw, shape).contains(&target) {
        return Some(format!("“{target}” isn’t one of the inputs set up for {}. Choose another input, or add it in Input switching.", d.name));
    }
    let profile = inputs::profile(&d.raw, shape);
    inputs::conflict_text(&inputs::conflicts(activity, &d.id, profile.as_ref()))
}

fn toggle_row(
    id: impl Into<SharedString>,
    icon: Option<&'static str>,
    label: &str,
    selected: bool,
    cx: &mut Context<Companion>,
    action: impl Fn(&mut Companion, &mut Window, &mut Context<Companion>) + 'static,
) -> AnyElement {
    let layout = line()
        .px(px(10.))
        .mx(px(-10.))
        .min_h(px(42.))
        .py(px(6.))
        .gap_3()
        .flex_none()
        .rounded(px(11.))
        .hover(|s| s.bg(theme::key()))
        .children(icon.map(|name| icon_tile(name, 30.)))
        .child(div().flex_1().min_w_0().child(label.to_owned()))
        .child(switch(selected));
    control(
        layout,
        id,
        format!("{} {label}", if selected { "Deselect" } else { "Select" }),
        true,
        cx,
        action,
    )
    .into_any_element()
}
