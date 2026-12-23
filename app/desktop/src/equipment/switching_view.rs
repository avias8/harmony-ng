//! The "Input switching" screen. Every choice comes from the device's own
//! commands and shows only what the selected method uses.
use super::super::switching::{Choice, Editor, Estimate, Exit, Gate, Picker, Slot};
use super::*;
use crate::{
    inputs::{self, Method},
    model::{self, text},
};

type Edit = std::result::Result<(), String>;
fn heading(s: impl Into<SharedString>) -> Div {
    let s: SharedString = s.into();
    div()
        .children(android_node(&s, AndroidRole::Heading))
        .text_size(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(s)
}
fn alert(s: impl Into<SharedString>, color: gpui::Rgba) -> Div {
    note(s).text_color(color)
}
fn inner() -> Div {
    col()
        .flex_none()
        .rounded(px(11.))
        .px_3()
        .py_2()
        .bg(theme::nav())
}

const ICON: f32 = if cfg!(target_os = "android") { 48. } else { 32. };
struct Tip(&'static str);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        card().p_2().text_color(theme::text()).child(self.0)
    }
}

impl Panel {
    fn switch_button(
        &self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        subject: Option<&str>,
        style: Style,
        cx: &mut Context<Self>,
        edit: impl Fn(&mut Editor, &mut Context<Self>) -> Edit + 'static,
    ) -> AnyElement {
        self.button_for(key, label, subject, style, cx, move |s, cx| {
            s.switching_edit(cx, |e, cx| edit(e, cx))
        })
    }
    /// A small icon button, so a long list of inputs stays easy to scan.
    fn entry_button(
        &self,
        key: String,
        art: &'static str,
        label: &'static str,
        input: &str,
        cx: &mut Context<Self>,
        edit: impl Fn(&mut Editor, &mut Context<Self>) -> Edit + 'static,
    ) -> AnyElement {
        let spoken: SharedString = format!("{label} {input}").into();
        let idle = self.busy.is_none();
        let role = if idle {
            AndroidRole::Button
        } else {
            AndroidRole::Disabled
        };
        line()
            .id(ElementId::Name(key.into()))
            .role(Role::Button)
            .aria_label(spoken.clone())
            .children(android_node(&spoken, role))
            .flex_none()
            .justify_center()
            .size(px(ICON))
            .rounded(px(9.))
            .bg(theme::key())
            .border_1()
            .border_color(theme::key())
            .when(idle, |v| {
                v.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .focus(|s| s.border_color(rgb(LIGHT)))
                    .hover(|s| s.border_color(theme::primary()))
                    .on_click(cx.listener(move |s, _, _, cx| s.switching_edit(cx, &edit)))
            })
            .when(!idle, |v| v.opacity(0.5))
            .tooltip(move |_, cx| cx.new(|_| Tip(label)).into())
            .child(glyph(art, LIGHT, 15.))
            .into_any_element()
    }
    fn toggle_picker(&mut self, picker: Picker, cx: &mut Context<Self>) {
        self.query.update(cx, |f, cx| f.set_text("", cx));
        self.switching_edit(cx, |e, _| {
            e.picker = (e.picker.as_ref() != Some(&picker)).then_some(picker);
            Ok(())
        })
    }
    fn method_row(
        &self,
        method: Option<Method>,
        e: &Editor,
        edit: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (key, label, help) = match method {
            None => ("off", "Off", "The Hub leaves this device’s input alone."),
            Some(m) => (m.key(), m.label(), m.help()),
        };
        let selected = e.form.method == method;
        let spoken: SharedString = if selected {
            format!("{label}, selected").into()
        } else {
            label.into()
        };
        let active = edit && self.busy.is_none();
        let role = match (active, selected) {
            (false, _) => AndroidRole::Disabled,
            (_, true) => AndroidRole::Selected,
            _ => AndroidRole::Button,
        };
        let (bg, border) = if selected {
            (theme::running(), theme::primary())
        } else {
            (theme::nav(), theme::nav())
        };
        line()
            .id(ElementId::Name(format!("method-{key}").into()))
            .role(Role::RadioButton)
            .aria_label(spoken.clone())
            .aria_description(help)
            .aria_selected(selected)
            .children(android_node(&spoken, role))
            .flex_none()
            .items_start()
            .rounded(px(11.))
            .px_3()
            .py_2()
            .bg(bg)
            .border_1()
            .border_color(border)
            .when(active, |v| {
                v.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .focus(|s| s.border_color(rgb(LIGHT)))
                    .hover(|s| s.border_color(theme::primary()))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.switching_edit(cx, |e, cx| {
                            e.use_method(method, cx);
                            e.picker = None;
                            Ok(())
                        })
                    }))
            })
            .child(
                div()
                    .flex_none()
                    .mt(px(3.))
                    .size(px(15.))
                    .rounded_full()
                    .border_2()
                    .border_color(if selected {
                        theme::primary()
                    } else {
                        theme::text_variant()
                    })
                    .when(selected, |v| v.bg(theme::primary())),
            )
            .child(
                col()
                    .flex_1()
                    .gap_1()
                    .child(div().font_weight(FontWeight::MEDIUM).child(label))
                    .child(note(help)),
            )
            .into_any_element()
    }
    /// A searchable list of the commands that the Hub could send.
    fn command_list(
        &self,
        e: &Editor,
        selected: impl Fn(&str) -> bool,
        cx: &mut Context<Self>,
        choose: impl Fn(&mut Editor, &str) -> Edit + Clone + 'static,
    ) -> Div {
        let filter = self.query.read(cx).text().trim().to_lowercase();
        let usable = inputs::usable(&e.form.saved.device);
        let total = inputs::commands(&e.form.saved.device).count();
        let matching: Vec<_> = usable
            .iter()
            .filter(|name| name.to_lowercase().contains(&filter))
            .collect();
        let mut chips = row();
        for name in matching.iter().take(60) {
            let (command, choose) = (name.to_string(), choose.clone());
            let style = if selected(name) {
                Style::Selected
            } else {
                Style::Plain
            };
            chips = chips.child(self.switch_button(
                format!("use-{name}"),
                name.to_string(),
                None,
                style,
                cx,
                move |e, _| choose(e, &command),
            ));
        }
        let mut out = col().child(self.query.clone()).child(chips);
        if matching.is_empty() {
            out = out.child(note("No matching commands."))
        } else if matching.len() > 60 {
            out = out.child(note("Showing the first 60. Type more to narrow the list."))
        }
        if total > usable.len() {
            out = out.child(note(
                "Power commands and commands that share a name aren’t listed.",
            ))
        }
        out
    }
    fn entry_row(
        &self,
        e: &Editor,
        i: usize,
        direct: bool,
        edit: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let entry = &e.form.entries()[i];
        let key = entry.key;
        if e.renaming == Some(key) {
            let save = self.switch_button(
                "rename-save",
                "Rename",
                None,
                Style::Main,
                cx,
                move |e, cx| {
                    let name = e.rename.read(cx).text().to_owned();
                    e.form.rename(key, &name)?;
                    e.renaming = None;
                    Ok(())
                },
            );
            let cancel =
                self.switch_button("rename-cancel", "Cancel", None, Style::Plain, cx, |e, _| {
                    e.renaming = None;
                    Ok(())
                });
            return inner()
                .child(e.rename.clone())
                .child(row().child(save).child(cancel));
        }
        let label = div()
            .children(android_node(&entry.name, AndroidRole::Text))
            .flex_1()
            .min_w_0()
            .truncate()
            .child(match &entry.command {
                Some(c) if *c != entry.name => format!("{}. {}  ·  {c}", i + 1, entry.name),
                _ => format!("{}. {}", i + 1, entry.name),
            });
        let mut actions = row();
        if edit {
            for (by, art, label, show) in [
                (-1, "DirectionUp", "Move up", i > 0),
                (
                    1,
                    "DirectionDown",
                    "Move down",
                    i + 1 < e.form.entries().len(),
                ),
            ] {
                if show {
                    actions = actions.child(self.entry_button(
                        format!("shift{key}-{by}"),
                        art,
                        label,
                        &entry.name,
                        cx,
                        move |e, _| {
                            e.form.shift(key, by);
                            Ok(())
                        },
                    ));
                } else {
                    // Keeps the buttons of every row in the same columns.
                    actions = actions.child(div().flex_none().size(px(ICON)))
                }
            }
            if !direct || e.form.listed() {
                let name = entry.name.clone();
                actions = actions.child(self.entry_button(
                    format!("rename{key}"),
                    "edit",
                    "Rename",
                    &entry.name,
                    cx,
                    move |e, cx| {
                        e.rename.update(cx, |f, cx| f.set_text(&name, cx));
                        e.renaming = Some(key);
                        Ok(())
                    },
                ));
            }
            actions = actions.child(self.entry_button(
                format!("drop{key}"),
                "close",
                "Remove",
                &entry.name,
                cx,
                move |e, _| {
                    e.form.remove(key);
                    Ok(())
                },
            ));
        }
        inner().child(line().child(label).child(actions))
    }
    fn inputs_card(&self, e: &Editor, method: Method, edit: bool, cx: &mut Context<Self>) -> Div {
        let direct = method == Method::Direct;
        let entries = e.form.entries();
        let mut out = card().gap_3().child(heading("Inputs")).child(note(match method {
            Method::Direct => "Choose the command for each input. Names like HDMI1 are only a hint, so try each one on the device before you rely on it.",
            Method::Fixed => "List every item in the menu from top to bottom, starting with the one it opens on. Include inputs you don’t use, or the Hub will miscount.",
            _ => "List every input in the order the device moves through them. Include inputs you don’t use, or the Hub will miscount. Leave out any the device skips.",
        }));
        for i in 0..entries.len() {
            out = out.child(self.entry_row(e, i, direct, edit, cx));
        }
        if !edit {
            return out;
        }
        if !direct {
            let add =
                self.switch_button("add-input", "Add input", None, Style::Main, cx, |e, cx| {
                    let name = e.add.read(cx).text().to_owned();
                    e.form.add(&name)?;
                    e.add.update(cx, |f, cx| f.set_text("", cx));
                    Ok(())
                });
            out = out.child(
                line()
                    .child(div().flex_1().min_w_0().child(e.add.clone()))
                    .child(add),
            );
        }
        let suggested = e.form.suggestions();
        if !suggested.is_empty() {
            let mut chips = row();
            for name in suggested.into_iter().take(12) {
                let value = name.clone();
                chips = chips.child(self.switch_button(
                    format!("suggest-{name}"),
                    format!("Add {name}"),
                    None,
                    Style::Plain,
                    cx,
                    move |e, _| e.form.add(&value),
                ));
            }
            out = out
                .child(note(if direct {
                    "Suggested from this device’s commands"
                } else {
                    "Quick add"
                }))
                .child(chips);
        } else if direct && entries.is_empty() {
            out = out.child(note("No command here looks like a direct input. Choose one yourself, or use the source menu instead."));
        }
        if !direct {
            return out;
        }
        let open = e.picker == Some(Picker::Direct);
        out = out.child(row().child(self.button(
            "direct-all",
            if open {
                "Hide commands"
            } else {
                "Choose from all commands"
            },
            Style::Plain,
            cx,
            |s, cx| s.toggle_picker(Picker::Direct, cx),
        )));
        if open {
            let used: Vec<_> = entries.iter().filter_map(|x| x.command.clone()).collect();
            out = out.child(self.command_list(
                e,
                move |c| used.iter().any(|u| u == c),
                cx,
                |e, name| {
                    let found = e
                        .form
                        .entries()
                        .iter()
                        .find(|x| x.command.as_deref() == Some(name));
                    match found.map(|x| x.key) {
                        Some(key) => {
                            e.form.remove(key);
                            Ok(())
                        }
                        None => e.form.add(name),
                    }
                },
            ));
        }
        out
    }
    fn command_row(&self, e: &Editor, slot: Slot, edit: bool, cx: &mut Context<Self>) -> Div {
        let current = e.form.command(slot);
        let open = e.picker == Some(Picker::Command(slot));
        let mut actions = row();
        if edit {
            let found = inputs::suggest(&e.form.saved.device, slot.key())
                .filter(|_| current.is_none() && slot.optional());
            if let Some(found) = found {
                let value = found.clone();
                actions = actions.child(self.switch_button(
                    format!("take-{}", slot.key()),
                    format!("Use {found}"),
                    None,
                    Style::Selected,
                    cx,
                    move |e, _| {
                        e.form.set_command(slot, Some(value.clone()));
                        Ok(())
                    },
                ));
            }
            actions = actions.child(self.button_for(
                format!("pick-{}", slot.key()),
                if open {
                    "Hide commands"
                } else {
                    "Choose command"
                },
                Some(&format!("for “{}”", slot.label())),
                Style::Plain,
                cx,
                move |s, cx| s.toggle_picker(Picker::Command(slot), cx),
            ));
            if current.is_some() && slot.optional() {
                actions = actions.child(self.switch_button(
                    format!("clear-{}", slot.key()),
                    "Clear",
                    Some(&format!("“{}”", slot.label())),
                    Style::Plain,
                    cx,
                    move |e, _| {
                        e.form.set_command(slot, None);
                        Ok(())
                    },
                ));
            }
        }
        let value = current.unwrap_or(if slot.optional() {
            "Not used"
        } else {
            "Not chosen"
        });
        let words = col()
            .flex_1()
            .gap_1()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("{}  ·  {value}", slot.label())),
            )
            .child(note(slot.help()));
        let section = inner().child(if self.wide {
            line().child(words).child(actions)
        } else {
            col().child(words).child(actions)
        });
        if !edit || !open {
            return section;
        }
        let chosen = current.map(str::to_owned);
        section.child(self.command_list(
            e,
            move |c| chosen.as_deref() == Some(c),
            cx,
            move |e, name| {
                e.form.set_command(slot, Some(name.into()));
                e.picker = None;
                Ok(())
            },
        ))
    }
    fn timing_card(&self, e: &Editor, method: Method, edit: bool) -> Div {
        let field =
            |label: &'static str, help: &'static str, ms: &str, input: &Entity<TextField>| {
                let value = if edit {
                    div().w(px(104.)).flex_none().child(input.clone())
                } else {
                    div().flex_none().child(format!("{ms} ms"))
                };
                inner().child(
                    line()
                        .child(col().flex_1().gap_1().child(label).child(note(help)))
                        .child(value),
                )
            };
        let (label, help) = if method == Method::Direct {
            (
                "After the input command",
                "How long the Hub waits before it continues.",
            )
        } else {
            (
                "Between presses",
                "Increase this if the device skips or misses presses.",
            )
        };
        card()
            .gap_3()
            .child(heading("Delays in milliseconds"))
            .when(method.menu(), |v| {
                v.child(field(
                    "After opening the menu",
                    "Increase this if the first presses are missed.",
                    &e.form.menu_ms,
                    &e.menu_ms,
                ))
            })
            .child(field(label, help, &e.form.step_ms, &e.step_ms))
            .child(note("Use 100 to 5000 ms."))
    }
    fn sync_card(&self, e: &Editor, edit: bool, cx: &mut Context<Self>) -> Div {
        let saved = &e.form.saved;
        let (here, help) = match &saved.estimate {
            Estimate::At(name) => (
                name.clone(),
                "This is the Hub’s best estimate. It can’t see the screen.",
            ),
            Estimate::Unknown => (
                "Unknown".into(),
                "The Hub doesn’t know which input is on screen, so activities won’t switch this device until you set it.",
            ),
            Estimate::Unavailable => (
                "Unavailable".into(),
                "Couldn’t read the Hub’s estimate.",
            ),
        };
        let out = card()
            .gap_3()
            .child(
                row()
                    .child(heading("Current input"))
                    .child(tag(here, matches!(saved.estimate, Estimate::At(_)))),
            )
            .child(note(help));
        if !edit {
            return out;
        }
        if e.form.profile_changed() {
            return out.child(note(
                "Save your changes first. The Hub forgets the current input when these settings change.",
            ));
        }
        let mut chips = row();
        for name in inputs::names(&saved.device, saved.shape) {
            let value = name.to_owned();
            let style = if saved.estimate == Estimate::At(value.clone()) {
                Style::Selected
            } else {
                Style::Plain
            };
            chips = chips.child(self.button_for(
                format!("sync-{name}"),
                name.to_owned(),
                Some("is on screen now"),
                style,
                cx,
                move |s, cx| s.sync_input(Some(value.clone()), cx),
            ));
        }
        if saved.estimate != Estimate::Unknown {
            chips = chips.child(self.button(
                "sync-unknown",
                "I’m not sure",
                Style::Plain,
                cx,
                |s, cx| s.sync_input(None, cx),
            ));
        }
        out.child("Which input is on screen right now?")
            .child(chips)
            .child(note("This only updates the Hub’s record and never sends a command. Set it again after the Hub restarts, when someone changes the source with another remote or on the device, when HDMI-CEC switches it, or when the device missed a press."))
            .child(note("Still on the wrong input? Set this first, then use Help on the running activity or start the activity again."))
    }
    fn activities_card(&self, e: &Editor, edit: bool, cx: &mut Context<Self>) -> Div {
        let form = &e.form;
        let mut out = card()
            .gap_3()
            .child(heading("Activities"))
            .child(note("Choose the input each activity needs. The Hub switches to it after the activity’s start steps."));
        let rows = form.saved.uses();
        if rows.is_empty() {
            return out.child(note(
                "No activity uses this device yet. Add it to an activity, then choose its input.",
            ));
        }
        let profile = form.profile();
        for (i, a) in rows.into_iter().enumerate() {
            let id = model::id(&a["id"]).unwrap_or_default();
            let name = text(a, "name").to_owned();
            let choice = form.choice(&id);
            let wanted = form.wanted(a);
            let open = e.picker == Some(Picker::Activity(id.clone()));
            let shown = wanted.clone().unwrap_or_else(|| "Leave unchanged".into());
            let mut head = line().child(
                col()
                    .flex_1()
                    .gap_1()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(name.clone()),
                    )
                    .child(note(shown).when(wanted.is_some(), |v| v.text_color(theme::live()))),
            );
            if edit {
                let key = id.clone();
                head = head.child(self.button_for(
                    format!("activity{i}"),
                    if open { "Hide inputs" } else { "Choose input" },
                    Some(&format!("for {name}")),
                    Style::Plain,
                    cx,
                    move |s, cx| s.toggle_picker(Picker::Activity(key.clone()), cx),
                ));
            }
            let mut section = inner().child(head);
            if edit && open {
                let options = std::iter::once((Choice::Leave, "Leave unchanged".to_owned())).chain(
                    form.entries()
                        .iter()
                        .map(|x| (Choice::Entry(x.key), x.name.clone())),
                );
                let mut chips = row();
                for (n, (option, label)) in options.enumerate() {
                    let key = id.clone();
                    let style = if choice == option {
                        Style::Selected
                    } else {
                        Style::Plain
                    };
                    chips = chips.child(self.switch_button(
                        format!("activity{i}-input{n}"),
                        label,
                        Some(&format!("for {name}")),
                        style,
                        cx,
                        move |e, _| {
                            e.form.choose(&key, option.clone())?;
                            e.picker = None;
                            Ok(())
                        },
                    ));
                }
                section = section.child(chips);
            }
            if let Choice::Missing(old) = &choice {
                section = section.child(alert(
                    format!("“{old}” isn’t in the list of inputs, so the Hub can’t switch to it. Choose another input."),
                    theme::warning(),
                ));
            }
            let conflicts = inputs::conflicts(a, &form.saved.key(), Some(&profile));
            if let Some(message) = inputs::conflict_text(&conflicts).filter(|_| wanted.is_some()) {
                section = section.child(alert(message, theme::warning()));
            }
            out = out.child(section);
        }
        out
    }
    fn discard_card(&self, name: &str, exit: Exit, cx: &mut Context<Self>) -> Div {
        let keep = self.button("switch-keep", "Keep editing", Style::Main, cx, |s, cx| {
            if let Screen::Switching(e) = &mut s.screen {
                e.leaving = None;
                cx.notify()
            }
        });
        let discard = self.button(
            "switch-discard",
            "Discard",
            Style::Delete,
            cx,
            move |s, cx| s.discard(exit, cx),
        );
        card()
            .gap_4()
            .child(title("Discard your changes?"))
            .child(note(format!(
                "The input settings for {name} haven’t been saved to the Hub."
            )))
            .child(row().child(keep).child(discard))
    }
    pub(super) fn switching_view(&self, e: &Editor, cx: &mut Context<Self>) -> Div {
        let form = &e.form;
        let device = &form.saved.device;
        let name = text(device, "name").to_owned();
        if let Some(exit) = e.leaving {
            return self.discard_card(&name, exit, cx);
        }
        let edit = form.editable() && e.gate == Gate::Open;
        let intro = format!("{name}  ·  Set this up once, then choose an input in each activity.");
        let mut out = col().gap_4().child(
            line()
                .flex_none()
                .child(icon(device_icon(text(device, "type"))))
                .child(
                    col()
                        .gap_1()
                        .child(title("Input switching"))
                        .child(note(intro)),
                ),
        );
        if !form.saved.supported {
            return out.child(
                card()
                    .child(heading("Update your Hub first"))
                    .child(note(inputs::UNSUPPORTED)),
            );
        }
        if !inputs::offered(device) {
            return out.child(card().child(note(
                "Home Assistant controls this device, so choose its source there.",
            )));
        }
        if !form.saved.admin {
            out = out.child(alert(inputs::READ_ONLY, theme::warning()));
        }
        if form.saved.tracks() {
            out = out.child(self.sync_card(e, edit, cx));
        }
        let mut methods = card()
            .gap_2()
            .child(heading("How does this device change inputs?"));
        // Once chosen, the method is only one line until someone changes it.
        let choosing = form.method.is_none() || e.picker == Some(Picker::Method);
        for method in std::iter::once(None).chain(Method::ALL.map(Some)) {
            if choosing || method == form.method {
                methods = methods.child(self.method_row(method, e, edit, cx));
            }
        }
        if edit && form.method.is_some() {
            methods = methods.child(row().child(self.button(
                "change-method",
                if choosing {
                    "Keep this method"
                } else {
                    "Change method or turn off"
                },
                Style::Plain,
                cx,
                |s, cx| s.toggle_picker(Picker::Method, cx),
            )));
        }
        out = out.child(methods);
        let dropped = form.dropped().join(", ");
        let Some(method) = form.method else {
            return out.when(!dropped.is_empty(), |v| {
                v.child(alert(
                    format!("Saving also clears the chosen input in {dropped}. Nothing else in those activities changes."),
                    theme::warning(),
                ))
            });
        };
        out = out.child(self.inputs_card(e, method, edit, cx));
        if method != Method::Direct {
            let mut commands = card().gap_3().child(heading("Commands"));
            for &slot in Slot::for_method(method) {
                commands = commands.child(self.command_row(e, slot, edit, cx));
            }
            out = out.child(commands);
        }
        out.when(form.uses_step(), |v| v.child(self.timing_card(e, method, edit)))
            .child(self.activities_card(e, edit, cx))
            .when(!dropped.is_empty(), |v| {
                v.child(alert(
                    format!("These activities will leave the input unchanged because the one they used is no longer in the list: {dropped}. Choose a new input above if you still want one."),
                    theme::warning(),
                ))
            })
    }
    /// Stays in view below the scrolling settings.
    pub(super) fn switching_bar(&self, e: &Editor, cx: &mut Context<Self>) -> Option<Div> {
        if e.leaving.is_some() || !e.form.editable() || !inputs::offered(&e.form.saved.device) {
            return None;
        }
        let bar = row()
            .flex_none()
            .pt_2()
            .border_t_1()
            .border_color(theme::divider());
        Some(match e.gate {
            Gate::Uncertain => {
                bar.child(
                    self.button("switch-check", "Check Hub", Style::Main, cx, |s, cx| {
                        s.check_switching(cx)
                    }),
                )
            }
            Gate::Stale => bar.child(self.button(
                "switch-reload",
                "Discard draft and reload",
                Style::Main,
                cx,
                |s, cx| s.reload_switching(cx),
            )),
            Gate::Open if !e.form.dirty() => bar.child(note("No changes to save.")),
            Gate::Open => {
                let cancel = self.button("switch-revert", "Cancel", Style::Plain, cx, |s, cx| {
                    s.leave(Exit::Back, cx)
                });
                if e.form.ready() {
                    let save =
                        self.button("switch-save", "Save to Hub", Style::Main, cx, |s, cx| {
                            s.save_switching(cx)
                        });
                    bar.child(save)
                        .child(cancel)
                        .child(note("Saving sends no commands to your equipment."))
                } else {
                    let problems = e.form.issues().into_iter().take(3);
                    bar.child(cancel)
                        .children(problems.map(|p| alert(p, theme::warning()).w_full()))
                }
            }
        })
    }
}
