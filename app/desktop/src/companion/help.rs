//! Help for the running activity. The Hub sends its commands again, then asks
//! about devices that only have a power toggle. Nothing is sent before a click.
use super::*;
use crate::{
    model::{id, text, Activity},
    ui::{button, caption, card, line, small, stack, warning, Style},
};
use hng_desktop::inputs::{self, Method};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub device: String,
    pub name: String,
    pub answered: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Review,
    Ask(Vec<Question>),
    Done(Vec<String>),
    /// The reply to an answer was lost. Reconnecting must not hide this.
    Unsure,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Help {
    pub activity: String,
    pub stage: Stage,
}
pub fn questions(reply: &Value) -> Vec<Question> {
    reply["toggleDevices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let device = id(&row["id"])?;
            Some(Question {
                name: id(&row["name"]).unwrap_or_else(|| device.clone()),
                device,
                answered: false,
            })
        })
        .collect()
}
fn after(list: Vec<Question>) -> Stage {
    if list.iter().all(|q| q.answered) {
        Stage::Done(vec![])
    } else {
        Stage::Ask(list)
    }
}

impl Companion {
    /// Help belongs to the activity on screen, and only while it runs.
    fn helping(&self, activity: &str) -> Option<&Help> {
        self.help
            .as_ref()
            .filter(|h| h.activity == activity && self.page == Page::Activity(activity.into()))
    }
    pub(super) fn run_help(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self
            .help
            .as_ref()
            .filter(|h| h.stage == Stage::Review)
            .map(|h| h.activity.clone())
        else {
            return;
        };
        let ready = |h: &Hub| h.admin && h.state.running(&key);
        if !self.may_operate() || !self.hub.as_ref().is_some_and(ready) {
            return;
        }
        self.problem = None;
        let Some(client) = self.client.clone() else {
            let notes = self.simulate(&key);
            if let Some(help) = &mut self.help {
                help.stage = Stage::Done(notes)
            }
            cx.notify();
            return;
        };
        self.pending = Some("Sending the commands again…");
        let session = self.session;
        let asked = key.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.help(&asked) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.session != session {
                    return;
                }
                this.pending = None;
                match result {
                    Ok(list) => {
                        if let Some(help) = this.help.as_mut().filter(|h| h.activity == key) {
                            help.stage = after(list)
                        }
                    }
                    Err(Error::Http(409)) => this.problem = Some(
                        "The Hub is busy, or this activity stopped. Wait a moment and try again."
                            .into(),
                    ),
                    Err(e) => this.failed(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn answer_help(&mut self, device: String, on: bool, cx: &mut Context<Self>) {
        if !self.may_operate() {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        self.pending = Some("Sending…");
        self.problem = None;
        let session = self.session;
        cx.spawn(async move |this, cx| {
            let target = device.clone();
            let result = cx
                .background_executor()
                .spawn(async move { client.help_answer(&target, on) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.session != session {
                    return;
                }
                this.pending = None;
                let expired = matches!(result, Err(Error::Http(404 | 409)));
                match result {
                    Ok(()) => {
                        if let Some(Help { stage, .. }) = &mut this.help {
                            if let Stage::Ask(list) = stage {
                                for q in list.iter_mut().filter(|q| q.device == device) {
                                    q.answered = true
                                }
                                *stage = after(std::mem::take(list));
                            }
                        }
                    }
                    Err(_) if expired => {
                        this.help = None;
                        this.problem = Some(
                            "That question has expired. Open Help again if you need it.".into(),
                        )
                    }
                    // A toggle must never be sent twice by accident.
                    Err(Error::Network | Error::Invalid) => {
                        if let Some(help) = &mut this.help {
                            help.stage = Stage::Unsure
                        }
                        this.online = false
                    }
                    Err(e) => this.failed(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn help_card(&self, hub: &Hub, a: &Activity, cx: &mut Context<Self>) -> Option<Div> {
        // The Hub only accepts Help from administrators.
        let open = self.helping(&a.id);
        if !hub.admin || (open.is_none() && !hub.state.running(&a.id)) {
            return None;
        }
        let free = self.may_operate();
        let mut out = card().child(caption("Something not right?"));
        let Some(help) = open else {
            let key = a.id.clone();
            return Some(
                out.child(small(
                    "Get help when a device is off or shows the wrong input.",
                ))
                .child(line().child(button(
                    "help",
                    "Help",
                    Style::Normal,
                    free,
                    cx,
                    move |this, _, cx| {
                        this.help = Some(Help {
                            activity: key.clone(),
                            stage: Stage::Review,
                        });
                        cx.notify()
                    },
                ))),
            );
        };
        let close = |label: &'static str, cx: &mut Context<Self>| {
            button(
                "help-close",
                label,
                Style::Normal,
                self.pending.is_none(),
                cx,
                |this, _, cx| {
                    this.help = None;
                    cx.notify()
                },
            )
        };
        match &help.stage {
            Stage::Review => {
                let tracked = a.members.iter().filter_map(|k| hub.device(k)).filter(|d| {
                    inputs::target(&a.raw, &d.id).is_some()
                        && inputs::profile(&d.raw, editor::input_shape(hub))
                            .as_ref()
                            .and_then(Method::read)
                            .is_some_and(Method::tracks)
                });
                let mut fix = stack().gap_2();
                let mut any = false;
                for d in tracked.filter(|_| hub.input_switching) {
                    any = true;
                    let key = d.id.clone();
                    fix = fix.child(line().child(button(
                        format!("help-input-{}", d.id),
                        format!("Set current input · {}", d.name),
                        Style::Normal,
                        free,
                        cx,
                        move |this, _, cx| this.open_inputs(key.clone(), cx),
                    )));
                }
                if any {
                    out = out
                        .child(small("Wrong input? First tell the Hub which one is on screen. That doesn’t send a command."))
                        .child(fix);
                }
                out = out
                    .child(small("The Hub can send this activity’s commands again, except power toggles. It also switches to the chosen inputs again."))
                    .child(
                        line()
                            .flex_wrap()
                            .gap_2()
                            .child(button(
                                "help-run",
                                "Send again",
                                Style::Accent,
                                free,
                                cx,
                                |this, _, cx| this.run_help(cx),
                            ))
                            .child(close("Cancel", cx)),
                    );
            }
            Stage::Ask(list) => {
                out = out.child(small(if free {
                    "The commands were sent again. Check these devices:"
                } else {
                    "Sending the commands. You can answer when the Hub has finished."
                }));
                for q in list.iter().filter(|q| !q.answered) {
                    let mut answers = line().flex_wrap().gap_2();
                    for (on, label) in [(true, "It’s on"), (false, "It’s off, switch it on")] {
                        let key = q.device.clone();
                        answers = answers.child(button(
                            format!("help-{}-{on}", q.device),
                            label,
                            Style::Normal,
                            free,
                            cx,
                            move |this, _, cx| this.answer_help(key.clone(), on, cx),
                        ));
                    }
                    out = out.child(stack().gap_2().child(q.name.clone()).child(answers));
                }
                out = out.child(line().child(close("Close", cx)));
            }
            Stage::Unsure => {
                out = out
                    .child(warning(
                        "Couldn’t confirm that answer. The power command may have been sent. Check the device before using Help again.",
                    ))
                    .child(line().child(close("Close", cx)));
            }
            Stage::Done(notes) => {
                for note in notes {
                    out = out.child(warning(note));
                }
                out = out
                    .child(small(if self.demo() {
                        "The demo repeated this activity. No equipment was involved."
                    } else {
                        "Done. If the input is still wrong, set the current input and try again."
                    }))
                    .child(line().child(close("Close", cx)));
            }
        }
        Some(out)
    }
    /// Run an activity in the demo and explain any input that didn't switch.
    pub(super) fn simulate(&mut self, activity: &str) -> Vec<String> {
        let Some(link) = self.simulated_hub() else {
            return vec![];
        };
        let name = self
            .hub
            .as_ref()
            .and_then(|h| h.activity(activity))
            .map(|a| text(&a.raw, "name").to_owned())
            .unwrap_or_default();
        link.demo_start(activity)
            .into_iter()
            .filter_map(|s| {
                let why = s.problem?;
                Some(format!(
                    "{name} couldn’t switch {} to {}: {why}.",
                    s.device, s.input
                ))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    fn app(cx: &mut TestAppContext) -> gpui::WindowHandle<Companion> {
        let win = cx.add_window(|w, cx| Companion::new(w, cx, true, None));
        win.update(cx, |_, w, _| w.refresh()).unwrap();
        win
    }
    fn raw(app: &Companion, key: &str) -> Value {
        let hub = app.hub.as_ref().unwrap();
        hub.activity(key).unwrap().raw.clone()
    }
    fn on_screen(app: &mut Companion, device: &str) -> Value {
        let link = app.simulated_hub().unwrap();
        link.write("input-position", serde_json::json!({"deviceId":device}))
            .unwrap()["input"]
            .clone()
    }
    #[test]
    fn input_setup_opens_from_the_device_editor_without_losing_a_draft() {
        let mut cx = TestAppContext::single();
        let win = app(&mut cx);
        win.update(&mut cx, |app, w, cx| {
            app.page = Page::Device("1".into());
            app.open_editor(false, w, cx);
            app.editor.as_mut().unwrap().draft.value["hideOnRemote"] = serde_json::json!(true);
            app.edit_inputs("1".into(), cx);
            assert!(app.editor.is_some() && app.library.is_none());
            app.editor = None;
            app.open_editor(false, w, cx);
            app.edit_inputs("1".into(), cx);
            assert!(app.editor.is_none() && app.library.is_some());
        })
        .unwrap();
    }
    #[test]
    fn the_demo_carries_inputs_between_both_editors_and_activities() {
        let mut cx = TestAppContext::single();
        let win = app(&mut cx);
        let play = win
            .update(&mut cx, |app, w, cx| {
                let hub = app.hub.as_ref().unwrap();
                assert!(hub.input_switching);
                let play = hub.activities.iter().find(|a| a.name == "Play games");
                let play = play.unwrap().id.clone();
                let before = raw(app, &play);
                let tv = hub.device("1").unwrap();
                let message = editor::input_warning(&before, tv, editor::input_shape(hub)).unwrap();
                assert!(message.contains("InputHDMI2"), "{message}");
                assert_eq!(on_screen(app, "1"), "HDMI 1");
                app.switch(Some(play.clone()), w, cx);
                assert_eq!(on_screen(app, "1"), "HDMI 2");
                assert!(app.problem.is_none());
                assert_eq!(raw(app, &play), before, "manual steps are never removed");
                play
            })
            .unwrap();
        cx.refresh().unwrap();
        // Rename an input in the device editor.
        let link = win
            .update(&mut cx, |app, _, cx| {
                app.open_inputs("1".into(), cx);
                assert!(app.library.is_some() && !app.may_operate());
                app.demo_link.clone().unwrap()
            })
            .unwrap();
        cx.run_until_parked();
        cx.refresh().unwrap();
        win.update(&mut cx, |app, _, cx| {
            let tv = app.hub.as_ref().unwrap().device("1").unwrap().raw.clone();
            let mut profile = tv["inputSwitching"].clone();
            profile["inputs"][2] = serde_json::json!("Console");
            let body = serde_json::json!({"deviceId":"1","inputSwitching":profile});
            link.write("device-save", body).unwrap();
            app.library
                .clone()
                .unwrap()
                .update(cx, |_, cx| cx.emit(equipment::Event::Close));
        })
        .unwrap();
        cx.run_until_parked();
        win.update(&mut cx, |app, w, cx| {
            let hub = app.hub.as_ref().unwrap();
            let tv = hub.device("1").unwrap();
            assert!(inputs::names(&tv.raw, editor::input_shape(hub)).contains(&"Console"));
            let message =
                editor::input_warning(&raw(app, &play), tv, editor::input_shape(hub)).unwrap();
            assert!(message.contains("HDMI 2"));
            assert_eq!(on_screen(app, "1"), "", "new settings need a sync");
            // Help can't fix it until the Hub knows the current input.
            app.help = Some(Help {
                activity: play.clone(),
                stage: Stage::Review,
            });
            app.run_help(cx);
            let Some(Stage::Done(notes)) = app.help.as_ref().map(|h| &h.stage) else {
                panic!()
            };
            assert_eq!(notes.len(), 1);
            app.choose(Page::Activity(play.clone()), w, cx);
            assert!(app.help.is_none());
        })
        .unwrap();
        cx.refresh().unwrap();
    }
    #[test]
    fn an_activity_editor_shows_inputs_at_both_sizes() {
        let mut cx = TestAppContext::single();
        let win = app(&mut cx);
        win.update(&mut cx, |app, w, cx| {
            app.choose(Page::Activity("2".into()), w, cx);
            app.open_editor(false, w, cx);
            assert!(app.editor.is_some());
        })
        .unwrap();
        cx.run_until_parked();
        cx.refresh().unwrap();
    }
    #[test]
    fn help_survives_the_starting_phase_and_is_for_administrators() {
        let mut cx = TestAppContext::single();
        let win = app(&mut cx);
        win.update(&mut cx, |app, _, cx| {
            let key = app.hub.as_ref().unwrap().state.activity.clone();
            app.page = Page::Activity(key.clone());
            let list = questions(&serde_json::json!({"toggleDevices":[{"id":"1"}]}));
            app.help = Some(Help {
                activity: key.clone(),
                stage: Stage::Ask(list),
            });
            for phase in [1, 2, 3] {
                let mut state = app.hub.as_ref().unwrap().state.clone();
                state.phase = phase;
                app.apply_state(state);
                assert_eq!(app.help.is_some(), phase != 3);
                let hub = app.hub.as_ref().unwrap().clone();
                let activity = hub.activity(&key).unwrap();
                assert_eq!(app.help_card(&hub, activity, cx).is_some(), phase != 3);
            }
            let mut hub = app.hub.as_ref().unwrap().clone();
            hub.state.phase = 2;
            // A reconnect clears the general message, but not this warning.
            app.help = Some(Help {
                activity: key.clone(),
                stage: Stage::Unsure,
            });
            app.replace(hub.clone(), false);
            assert_eq!(app.help.as_ref().unwrap().stage, Stage::Unsure);
            hub.admin = false;
            let activity = hub.activity(&key).unwrap().clone();
            assert!(app.help_card(&hub, &activity, cx).is_none());
        })
        .unwrap();
    }
    #[test]
    fn help_waits_for_every_answer() {
        let reply = serde_json::json!({"toggleDevices":[{"id":"1","name":"TV"},{"id":"2"}]});
        let mut list = questions(&reply);
        assert_eq!(list[1].name, "2");
        assert!(matches!(after(list.clone()), Stage::Ask(_)));
        list.iter_mut().for_each(|q| q.answered = true);
        assert_eq!(after(list), Stage::Done(vec![]));
        assert_eq!(after(questions(&Value::Null)), Stage::Done(vec![]));
    }
}
