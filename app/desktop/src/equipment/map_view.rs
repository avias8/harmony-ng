use super::super::input::{matter_device, targets, Editor, Page, Tab};
use super::*;
use crate::mapper::Target;
use crate::{
    input_art as art,
    mapper::{Action as Edit, Scope},
};
use gpui::{img, rgba};
impl Panel {
    pub(super) fn input_view(&self, e: &Editor, cx: &mut Context<Self>) -> Div {
        let d = &e.draft;
        let compact = cfg!(target_os = "android") && !self.wide;
        let mut header = if compact {
            line().flex_none().gap_2().px_4().pt_3()
        } else {
            self.bar()
        };
        header = header
            .child(
                self.icon_button("input-back", "DirectionLeft", "Back to remotes", cx, |s, cx| {
                    if let Screen::Input(e) = &mut s.screen {
                        if e.draft.dirty() && !e.blocked {
                            e.discard = true;
                            cx.notify();
                            return;
                        }
                    }
                    s.go(Screen::Overview, cx);
                    if s.hands.is_none() {
                        s.reload(cx)
                    }
                }),
            )
            .when(!compact, |v| v.child(title(d.remote.name.clone())))
            .when(compact, |v| {
                v.child(
                    col()
                        .flex_1()
                        .gap_0()
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(d.remote.name.clone()),
                        )
                        .child(note(self.hub.clone()).truncate()),
                )
            })
            .when(!compact, |v| v.child(div().flex_1()))
            .when(!compact, |v| {
                v.child(tag(
                    if self.link.demo {
                        "Preview · Simulated Hub".into()
                    } else {
                        self.hub.clone()
                    },
                    false,
                ))
            });
        if e.blocked && self.busy.is_none() {
            header = header.child(self.button("check", "Check Hub", Style::Main, cx, |s, cx| {
                s.check_input(cx)
            }));
        }
        if d.dirty() && !e.blocked && !e.discard {
            header = header.child(self.button(
                "input-save",
                if self.link.demo {
                    "Save in demo"
                } else {
                    "Save to Hub"
                },
                Style::Main,
                cx,
                |s, cx| s.save_input(cx),
            ))
        } else if !e.blocked && !e.discard {
            header = header.child(tag(if d.saved { "Saved" } else { "No changes" }, true))
        }
        col()
            .size_full()
            .min_h_0()
            .gap_0()
            .bg(theme::canvas())
            .text_color(theme::text())
            .child(header)
            .child(self.input_body(e, cx))
    }
    fn input_body(&self, e: &Editor, cx: &mut Context<Self>) -> Div {
        let d = &e.draft;
        let compact = cfg!(target_os = "android") && !self.wide;
        let device = matches!(d.scope, Scope::Device(_));
        let mut root = col()
            .flex_1()
            .min_h_0()
            .px_4()
            .pt_4()
            .gap_3();
        if let Some(msg) = self.busy {
            root = root.child(note(msg))
        }
        if let Some(msg) = &self.problem {
            root = root.child(note(msg.clone()).text_color(theme::error()))
        }

        if e.discard {
            return root.child(
                card().child(title("Discard unsaved assignments?")).child(
                    row()
                        .child(
                            self.button("keep", "Keep editing", Style::Main, cx, |s, cx| {
                                s.input_change(cx, |e| e.discard = false)
                            }),
                        )
                        .child(
                            self.button("discard", "Discard", Style::Delete, cx, |s, cx| {
                                s.go(Screen::Overview, cx);
                                if s.hands.is_none() {
                                    s.reload(cx)
                                }
                            }),
                        ),
                ),
            );
        }
        if compact {
            const PAGES: [(Page, &str); 3] = [
                (Page::Photo, "Photo"),
                (Page::Keys, "Buttons"),
                (Page::Assign, "Assign"),
            ];
            root = root.child(self.segments(&PAGES, e.page, cx, |s, page, cx| {
                s.input_change(cx, |e| e.page = page)
            }));
        }
        // Each key's centre and size on a photo, or on the drawing if the plugin has no layout.
        type Spot = (&'static str, f32, f32, f32, f32);
        #[cfg(remote_photos)]
        let spread = |keys: &[(&'static str, u16, u16)]| -> Vec<Spot> {
            keys.iter()
                .map(|&(key, x, y)| {
                    // Never cover a neighbour's centre, even on the tight transport rows.
                    let delta = keys
                        .iter()
                        .filter(|(name, _, _)| *name != key)
                        .map(|(_, a, b)| f32::from(a.abs_diff(x).max(b.abs_diff(y))))
                        .fold(32., f32::min);
                    (key, x.into(), y.into(), delta, delta)
                })
                .collect()
        };
        let design = d.remote.model.design();
        let (image, width, height, keys) = if d.remote.kind == r::Kind::Ps3 {
            match d.layout() {
                Some((at, keys)) => {
                    let keys = keys
                        .into_iter()
                        .map(|(key, x, y)| {
                            let (w, h) = if y >= 330 { (40., 28.) } else { (27., 20.) };
                            (key, x.into(), y.into(), w, h)
                        })
                        .collect();
                    (Some(art::image()), at.width.into(), at.height.into(), keys)
                }
                None => {
                    let keys: Vec<Spot> = design
                        .keys
                        .iter()
                        .map(|k| {
                            let r = k.rect;
                            (k.names[0], r.x + r.w / 2., r.y + r.h / 2., r.w, r.h)
                        })
                        .collect();
                    (None, design.width, design.height, keys)
                }
            }
        } else {
            #[cfg(remote_photos)]
            {
                let Some(art) = remote_art::Photo::for_model(d.remote.model) else {
                    return root.child(note("No matching photo for this remote."));
                };
                (
                    Some(art.image.clone()),
                    f32::from(art.width),
                    f32::from(art.height),
                    spread(art.keys),
                )
            }
            #[cfg(not(remote_photos))]
            return root.child(note("No matching photo for this remote."));
        };
        if compact && e.page == Page::Keys {
            let mut keys_view = row();
            for (i, &(key, ..)) in keys.iter().enumerate().filter(|(_, (k, ..))| d.allows(k)) {
                keys_view = keys_view.child(self.button(
                    format!("physical-{i}"),
                    e.label(key),
                    if d.selected == key {
                        Style::Selected
                    } else {
                        Style::Plain
                    },
                    cx,
                    move |s, cx| s.input_change(cx, |e| e.select(key)),
                ));
            }
            return root.child(
                div()
                    .id("key-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(keys_view),
            );
        }
        // The drawing's units are larger than a photo's. Show it as tall as the PS3 photo.
        let unit = if image.is_some() { 1. } else { 690. / height };
        let scale = unit
            * if compact {
                (252. / (width * unit)).clamp(1.0, 1.60)
            } else {
                ((self.height - 114.) / (height * unit)).clamp(0.96, 1.45)
            };
        let mut photo = div()
            .relative()
            .flex_none()
            .w(px(width * scale))
            .h(px(height * scale))
            .child(match image {
                Some(image) => img(image).size_full().into_any_element(),
                None => remote_art::remote_drawing(design, height * scale, |_| false, 0., false)
                    .into_any_element(),
            });
        for (i, &(key, x, y, w, h)) in keys.iter().enumerate() {
            if !d.allows(key) {
                continue;
            }
            let selected = d.selected == key;
            let name = format!("{} · {}", e.label(key), e.describe(key));
            let mut spot = div()
                .id(("input-key", i))
                .absolute()
                .role(Role::Button)
                .aria_label(name.clone())
                .children(android_node(&name, if self.busy.is_none() && !e.blocked { AndroidRole::Button } else { AndroidRole::Disabled }))
                .left(px((x - w / 2.) * scale))
                .top(px((y - h / 2.) * scale))
                .w(px(w * scale))
                .h(px(h * scale))
                .rounded(px(6.))
                .border_2()
                .border_color(if selected { theme::primary() } else { rgba(0) })
                .when(selected, |s| s.bg(theme::alpha(theme::primary(), 0.3)))
                .when(self.busy.is_none() && !e.blocked, |s| {
                    s.cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .focus(|s| s.border_color(theme::primary()))
                        .hover(|s| s.bg(theme::alpha(theme::primary(), 0.34)).border_color(theme::primary()))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if s.busy.is_none() {
                                s.input_change(cx, |e| e.select(key))
                            }
                        }))
                        .tooltip(move |_, cx| cx.new(|_| Tip(name.clone().into())).into())
                });
            if d.binding(key).is_object() {
                spot = spot.child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .size(px(7.))
                        .rounded_full()
                        .bg(theme::live()),
                )
            }
            photo = photo.child(spot);
        }
        let left = col().flex_none().items_center().px_5().child(photo);
        if compact && e.page == Page::Photo {
            return root.child(
                div()
                    .id("remote-photo")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        col()
                            .w_full()
                            .items_center()
                            .child(note("Choose a button on the photo or use Buttons."))
                            .child(left),
                    ),
            );
        }
        let mut info=col().w_full().gap_3().pb_5().child(card().bg(lead())
        .child(row().child(title(e.label(&d.selected))).child(div().flex_1())
            .when(d.binding(&d.selected).is_object(),|v|v.child(self.button("reset","Reset button",Style::Plain,cx,|s,cx|s.input_edit(Edit::Clear,cx)))))
        .child(div().text_color(theme::primary()).child(e.describe(&d.selected)))
        .child(note(if compact { "Editing sends no commands." } else { "Select a button on the photo. Green dots mark assignments. Editing sends no commands." })));
        let mut scope = row().child(self.button(
            "scope",
            "Default",
            if d.scope == Scope::Default {
                Style::Selected
            } else {
                Style::Plain
            },
            cx,
            |s, cx| s.input_change(cx, |e| e.draft.scope = Scope::Default),
        ));
        for (i, a) in e.hub.activities.iter().enumerate() {
            let target = Scope::Activity(a.id.clone());
            scope = scope.child(self.button(
                format!("when-{i}"),
                a.name.clone(),
                if d.scope == target {
                    Style::Selected
                } else {
                    Style::Plain
                },
                cx,
                move |s, cx| s.input_change(cx, |e| e.draft.scope = target.clone()),
            ));
        }
        info = info.child(
            card()
                .child(title("When this button works"))
                .child(scope)
                .child(note(
                    "Default applies unless the active activity has its own assignment.",
                )),
        );
        if d.remote.touchscreen.is_some() {
            let mut screens = row();
            for (i, dev) in e
                .hub
                .devices
                .iter()
                .enumerate()
                .filter(|(_, v)| !matter_device(&v.raw))
            {
                let id = dev.id.clone();
                screens = screens.child(self.button(
                    format!("screen-{i}"),
                    dev.name.clone(),
                    if d.scope == Scope::Device(id.clone()) {
                        Style::Selected
                    } else {
                        Style::Plain
                    },
                    cx,
                    move |s, cx| {
                        s.query.update(cx, |f, cx| f.set_text("", cx));
                        s.input_change(cx, |e| {
                            e.draft.scope = Scope::Device(id.clone());
                            e.draft.target = Target::Device(id.clone());
                            e.tab = Tab::Devices;
                        })
                    },
                ));
            }
            info = info.child(
                card()
                    .child(title("Device mode"))
                    .child(screens)
                    .child(note(
                        "Select a device to change its physical keys and touchscreen commands.",
                    )),
            );
        }
        let mut tabs = row();
        for (tab, key) in [
            (Tab::Activities, "Activities"),
            (Tab::Matter, "Matter buttons"),
            (Tab::Devices, "Devices"),
        ] {
            if device && tab != Tab::Devices {
                continue;
            }
            tabs = tabs.child(self.button(
                key,
                key,
                if tab == e.tab {
                    Style::Selected
                } else {
                    Style::Plain
                },
                cx,
                move |s, cx| s.input_change(cx, |e| e.tab = tab.clone()),
            ));
        }
        let mut choices = card()
            .gap_3()
            .child(title(if device {
                "Touchscreen and buttons"
            } else {
                "Choose an action"
            }))
            .when(!device, |v| v.child(tabs));
        match e.tab {
            Tab::Activities => {
                let mut options = row();
                for (i, a) in e.hub.activities.iter().enumerate() {
                    let id = a.id.clone();
                    options = options.child(self.button(
                        format!("start-{i}"),
                        format!("Start {}", a.name),
                        if d.binding(&d.selected)["activityId"] == id {
                            Style::Selected
                        } else {
                            Style::Plain
                        },
                        cx,
                        move |s, cx| s.input_edit(Edit::Start(id.clone()), cx),
                    ));
                }
                choices = choices.child(options.child(self.button(
                    "power-off",
                    "Stop current activity",
                    Style::Plain,
                    cx,
                    |s, cx| s.input_edit(Edit::Stop, cx),
                )))
            }
            Tab::Matter => {
                let buttons = targets(&e.hub);
                if !e.draft.plugins.matter_ready {
                    choices=choices.child(note("Open Matter in Setup and check that the bridge is running, then reopen this remote."))
                } else if buttons.is_empty() {
                    choices=choices.child(note("This bridge has no available buttons. Check its remote key settings and reopen after the bridge starts with the remote paired."))
                } else {
                    choices = choices.child(note(
                        "Choose a button here, then set its automation in your home app.",
                    ));
                    let mut options = row();
                    for (i, (label, c)) in buttons.into_iter().enumerate() {
                        options = options.child(self.button(
                            format!("matter-{i}"),
                            label,
                            if d.binding(&d.selected)["deviceId"] == c.device
                                && d.binding(&d.selected)["command"] == c.name
                            {
                                Style::Selected
                            } else {
                                Style::Plain
                            },
                            cx,
                            move |s, cx| s.input_edit(Edit::Bind(c.clone()), cx),
                        ))
                    }
                    choices = choices.child(options);
                }
            }
            Tab::Devices => {
                let mut devices = row();
                for (i, dev) in e
                    .hub
                    .devices
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| !matter_device(&v.raw))
                {
                    let id = dev.id.clone();
                    devices = devices.child(self.button(
                        format!("dev-{i}"),
                        dev.name.clone(),
                        if d.target.device_id() == Some(&id) {
                            Style::Selected
                        } else {
                            Style::Plain
                        },
                        cx,
                        move |s, cx| {
                            s.query.update(cx, |f, cx| f.set_text("", cx));
                            s.input_change(cx, |e| e.draft.target = Target::Device(id.clone()))
                        },
                    ));
                }
                if !device {
                    choices = choices.child(devices);
                }
                if let Some(dev) = d.target.device_id().and_then(|id| e.hub.device(id)) {
                    let q = self.query.read(cx).text().to_lowercase();
                    if device {
                        let labels = d.screen_labels(dev);
                        choices = choices.child(note(format!("{} on screen · Bind assigns the selected physical button. Reset it to restore a previous screen command.", labels.len())));
                    }
                    let mut commands = if device { col().w_full() } else { row() };
                    let mut count = 0;
                    for (i, c) in
                        dev.commands.iter().enumerate().filter(|(_, c)| {
                            d.can_map(dev, c) && c.name.to_lowercase().contains(&q)
                        })
                    {
                        let cmd = c.clone();
                        count += 1;
                        let label = if dev
                            .commands
                            .iter()
                            .filter(|other| other.name == c.name)
                            .count()
                            > 1
                        {
                            format!("{} · {}", c.name, c.subtitle())
                        } else {
                            c.name.clone()
                        };
                        let bind = self.button(
                            format!("cmd-{i}"),
                            if device {
                                "Bind".to_owned()
                            } else {
                                label.clone()
                            },
                            Style::Plain,
                            cx,
                            move |s, cx| s.input_edit(Edit::Bind(cmd.clone()), cx),
                        );
                        if device {
                            let mut controls = row().child(bind);
                            if let Some(key) = d.hard_key(dev, c) {
                                controls =
                                    controls.child(tag(format!("On {}", e.label(key)), true));
                            } else {
                                let cmd = c.clone();
                                let visible = d.visible(dev, c);
                                controls = controls.child(self.button(
                                    format!("toggle-{i}"),
                                    if visible {
                                        "Hide from screen"
                                    } else {
                                        "Restore to screen"
                                    },
                                    if visible {
                                        Style::Plain
                                    } else {
                                        Style::Selected
                                    },
                                    cx,
                                    move |s, cx| s.input_edit(Edit::Toggle(cmd.clone()), cx),
                                ));
                            }
                            commands = commands.child(
                                col()
                                    .flex_none()
                                    .py_2()
                                    .border_t_1()
                                    .border_color(theme::divider())
                                    .child(label)
                                    .child(controls),
                            );
                        } else {
                            commands = commands.child(bind);
                        }
                    }
                    choices = choices
                        .child(self.query.clone())
                        .child(commands)
                        .when(count == 0, |v| {
                            v.child(note("No matching commands can be mapped."))
                        })
                } else {
                    choices = choices.child(note("Add a device in Devices first."))
                }
            }
        }
        info = info.child(choices);
        if self.wide {
            root.child(
                div()
                    .flex()
                    .min_h_0()
                    .flex_1()
                    .gap_5()
                    .child(
                        div()
                            .id("plugin-photo")
                            .overflow_y_scroll()
                            .flex_none()
                            .min_h_0()
                            .child(left),
                    )
                    .child(
                        div()
                            .id("plugin-actions")
                            .min_w_0()
                            .min_h_0()
                            .flex_1()
                            .overflow_y_scroll()
                            .child(info),
                    ),
            )
        } else {
            root.child(
                div()
                    .id("plugin-small")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .when(!compact, |v| v.child(left))
                    .child(info),
            )
        }
    }
}
