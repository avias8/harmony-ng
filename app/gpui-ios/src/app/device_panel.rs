//! A chosen device's remote, laid out for its kind (`profiles`): a receiver leads with its sound
//! modes, sources and a large volume control; a disc player with its transport, chapters and disc
//! menus; a display with its inputs and picture; a streamer with its apps and the D-pad. Every
//! layout ends with "More commands", so nothing the device can do goes missing.

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, ParentElement, SharedString, Stateful,
    Styled, div, prelude::*, px,
};

use super::HngApp;
use crate::haptics;
use crate::hub::Device;
use crate::keypad::{Binding, Key};
use crate::profiles::{self, Choice, Kind, Panel};
use crate::theme::{self, size};
use crate::ui;

const GAP: f32 = 8.;

impl HngApp {
    /// The Buttons mode of a chosen device. `transport` and `keypad` are the remote's own, used by
    /// the layouts that keep them.
    pub(super) fn device_panel(
        &mut self,
        device: &Device,
        transport: Div,
        keypad: Div,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kind = profiles::kind(device);
        let panel = profiles::panel(device, kind);
        let inner = width - 32.;
        let hub_buttons = {
            let buttons = self.keymap.setup().buttons.clone();
            (!buttons.is_empty()).then(|| self.setup_buttons("dbtn", &buttons, width, cx))
        };
        let any_transport = [Key::Rewind, Key::Play, Key::Pause, Key::FastForward]
            .iter()
            .any(|&k| self.keymap.binding(k).is_some());
        let col = div().flex().flex_col().gap_4();

        match kind {
            Kind::Receiver => col
                .children(hub_buttons)
                .child(self.power_row(device, &panel, cx))
                .when(!panel.modes.is_empty(), |d| {
                    d.child(section(
                        "Sound mode",
                        self.tiles(device, "mode", &panel.modes, 3, true, None, inner, cx),
                    ))
                })
                .when(!panel.inputs.is_empty(), |d| {
                    let current = self.reported_input(device);
                    d.child(section(
                        "Source",
                        self.tiles(
                            device,
                            "src",
                            &panel.inputs,
                            3,
                            false,
                            current.as_deref(),
                            inner,
                            cx,
                        ),
                    ))
                })
                .when(!panel.steppers.is_empty(), |d| {
                    d.child(section("Adjust", self.steppers(device, &panel, cx)))
                })
                .when(!panel.options.is_empty(), |d| {
                    d.child(section(
                        "Options",
                        self.chips(device, "opt", &panel.options, cx),
                    ))
                })
                .when(!panel.zones.is_empty(), |d| {
                    d.child(section(
                        "Zones",
                        self.chips(device, "zone", &panel.zones, cx),
                    ))
                })
                .when(
                    self.keymap.binding(Key::Up).is_some()
                        || self.keymap.binding(Key::Menu).is_some(),
                    |d| d.child(section("Setup menu", self.menu_pad(cx))),
                )
                .when(!panel.rest.is_empty(), |d| {
                    d.child(section(
                        "More commands",
                        self.chips(device, "rest", &panel.rest, cx),
                    ))
                })
                .into_any_element(),

            Kind::Disc => {
                let mut top = panel.disc.clone();
                top.extend(panel.apps.iter().cloned());
                col.children(hub_buttons)
                    .when(!top.is_empty(), |d| {
                        d.child(strip(self.chips(device, "disc", &top, cx)))
                    })
                    .when(!panel.rest.is_empty(), |d| {
                        d.child(strip(self.chips(device, "rest", &panel.rest, cx)))
                    })
                    .child(div().flex_1())
                    .child(self.disc_transport(device, &panel, cx))
                    .child(keypad)
                    .into_any_element()
            }

            Kind::Display => {
                let mut picture = panel.modes.clone();
                picture.extend(panel.options.iter().cloned());
                let mut extra = panel.apps.clone();
                extra.extend(panel.rest.iter().cloned());
                let current = self.reported_input(device);
                col.children(hub_buttons)
                    .child(self.power_row(device, &panel, cx))
                    .when(!panel.inputs.is_empty(), |d| {
                        d.child(section(
                            "Input",
                            self.tiles(
                                device,
                                "in",
                                &panel.inputs,
                                4,
                                false,
                                current.as_deref(),
                                inner,
                                cx,
                            ),
                        ))
                    })
                    .when(!picture.is_empty(), |d| {
                        d.child(section("Picture", self.chips(device, "pic", &picture, cx)))
                    })
                    .when(!extra.is_empty(), |d| {
                        d.child(strip(self.chips(device, "rest", &extra, cx)))
                    })
                    .child(div().flex_1())
                    .when(any_transport, |d| d.child(transport))
                    .child(keypad)
                    .into_any_element()
            }

            Kind::Streamer | Kind::Tuner => {
                let mut top = panel.quick.clone();
                top.extend(panel.apps.iter().cloned());
                top.extend(panel.rest.iter().cloned());
                top.extend(panel.disc.iter().cloned());
                let numbers = kind == Kind::Tuner && self.keymap.binding(Key::Number(1)).is_some();
                col.children(hub_buttons)
                    .when(!top.is_empty() || numbers, |d| {
                        let chips = self.chips(device, "top", &top, cx).when(numbers, |row| {
                            row.child(
                                div()
                                    .id("numbers")
                                    .flex_none()
                                    .h(px(40.))
                                    .px_4()
                                    .flex()
                                    .items_center()
                                    .rounded(px(14.))
                                    .bg(theme::accent_container())
                                    .text_color(theme::on_accent_container())
                                    .text_size(px(size::SUBTITLE))
                                    .active(|s| s.opacity(0.8))
                                    .child("123")
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.open_sheet(super::Sheet::More, cx)
                                    })),
                            )
                        });
                        d.child(strip(chips))
                    })
                    .child(div().flex_1())
                    .when(any_transport, |d| d.child(transport))
                    .child(keypad)
                    .into_any_element()
            }

            Kind::Game | Kind::Other => col
                .child(self.device_commands(device, width, cx))
                .child(div().flex_1())
                .when(any_transport, |d| d.child(transport))
                .child(keypad)
                .into_any_element(),
        }
    }

    /// A receiver's volume, docked above the tabs while its layout is open.
    pub(super) fn receiver_dock(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        if self.screen != super::Screen::Remote || self.shown_mode() != super::Mode::Buttons {
            return None;
        }
        let device = self.page_device()?;
        if profiles::kind(&device) != Kind::Receiver {
            return None;
        }
        Some(
            div()
                .flex_none()
                .px_4()
                .pt_2()
                .pb_2()
                .bg(theme::canvas())
                .border_t_1()
                .border_color(theme::border())
                .child(self.volume_card(&device, cx)),
        )
    }

    fn reported_input(&self, device: &Device) -> Option<String> {
        self.device_states.get(&device.id)?.input.clone()
    }

    fn binding_for(device: &Device, command: &str) -> Binding {
        Binding {
            device_id: device.id.clone(),
            device_name: device.name.clone(),
            command: command.to_string(),
            from_setup: true,
        }
    }

    /// A button that sends one command.
    fn command_button(
        &self,
        device: &Device,
        id: SharedString,
        label: String,
        command: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let binding = Self::binding_for(device, &command);
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .active(|s| s.bg(theme::key_raised()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                haptics::tap();
                this.send_tap(&label, &binding);
                cx.notify();
            }))
    }

    /// The device's state on the left (what a source reports), its power on the right.
    fn power_row(&self, device: &Device, panel: &Panel, cx: &mut Context<Self>) -> Div {
        let facts = self
            .device_states
            .get(&device.id)
            .map(|s| s.facts().join(" · "))
            .unwrap_or_default();
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(size::SUBTITLE))
                    .text_color(theme::muted())
                    .truncate()
                    .child(facts),
            )
            .child(self.power_buttons(device, panel, cx))
    }

    /// On and Off (or one power key), and Eject when the device has it.
    fn power_buttons(&self, device: &Device, panel: &Panel, cx: &mut Context<Self>) -> Div {
        let pill = |this: &Self,
                    id: &'static str,
                    label: &'static str,
                    command: &str,
                    cx: &mut Context<Self>| {
            this.command_button(device, id.into(), label.into(), command.to_string(), cx)
                .h(px(40.))
                .px_4()
                .rounded_full()
                .bg(theme::key())
                .text_size(px(size::SUBTITLE))
                .child(label)
        };
        let mut power = div().flex().gap_2();
        if let Some(on) = &panel.power_on {
            power = power.child(pill(self, "pw-on", "On", on, cx));
        }
        if let Some(off) = &panel.power_off {
            power = power.child(pill(self, "pw-off", "Off", off, cx));
        }
        if panel.power_on.is_none()
            && panel.power_off.is_none()
            && let Some(toggle) = &panel.power_toggle
        {
            power = power.child(
                self.command_button(
                    device,
                    "pw-toggle".into(),
                    "Power".into(),
                    toggle.clone(),
                    cx,
                )
                .size(px(40.))
                .rounded_full()
                .bg(theme::key())
                .child(ui::icon("power", 20., theme::text())),
            );
        }
        if let Some(eject) = &panel.eject {
            power = power.child(
                self.command_button(device, "eject".into(), "Eject".into(), eject.clone(), cx)
                    .size(px(40.))
                    .rounded_full()
                    .bg(theme::key())
                    .child(ui::icon("eject", 20., theme::text())),
            );
        }
        power
    }

    /// Choices as a grid of tiles, `cols` to a row; the current one (a reported source) lit.
    #[allow(clippy::too_many_arguments)]
    fn tiles(
        &self,
        device: &Device,
        prefix: &'static str,
        choices: &[Choice],
        cols: usize,
        icons: bool,
        current: Option<&str>,
        inner: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let w = ((inner - GAP * (cols as f32 - 1.)) / cols as f32).floor();
        let mut grid = div().flex().flex_wrap().gap_2();
        for (i, c) in choices.iter().enumerate() {
            let lit = profiles::is_current(c, current);
            let icon = if icons { profiles::mode_icon(c) } else { None };
            let fg = if lit {
                theme::on_accent_container()
            } else {
                theme::text()
            };
            grid = grid.child(
                self.command_button(
                    device,
                    format!("{prefix}-{i}").into(),
                    c.label.clone(),
                    c.command.clone(),
                    cx,
                )
                .w(px(w))
                .h(px(if icon.is_some() { 64. } else { 48. }))
                .px_2()
                .flex_col()
                .gap_1()
                .rounded(px(14.))
                .bg(if lit {
                    theme::accent_container()
                } else {
                    theme::key()
                })
                .when_some(icon, |d, icon| d.child(ui::icon(icon, 20., fg)))
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .text_size(px(size::SUBTITLE))
                        .text_color(fg)
                        .when(lit, |d| d.font_weight(FontWeight::MEDIUM))
                        .child(c.label.clone()),
                ),
            );
        }
        grid
    }

    /// Choices as chips that wrap.
    fn chips(
        &self,
        device: &Device,
        prefix: &'static str,
        choices: &[Choice],
        cx: &mut Context<Self>,
    ) -> Div {
        let mut row = div().flex().flex_wrap().gap_2();
        for (i, c) in choices.iter().enumerate() {
            row = row.child(
                self.command_button(
                    device,
                    format!("{prefix}-{i}").into(),
                    c.label.clone(),
                    c.command.clone(),
                    cx,
                )
                .flex_none()
                .h(px(40.))
                .px_4()
                .rounded(px(14.))
                .bg(theme::card())
                .text_size(px(size::SUBTITLE))
                .whitespace_nowrap()
                .child(c.label.clone()),
            );
        }
        row
    }

    /// The receiver's volume: a wide − and +, the level a source reports between them, and mute.
    fn volume_card(&self, device: &Device, cx: &mut Context<Self>) -> Div {
        let state = self.device_states.get(&device.id);
        let muted = state.and_then(|s| s.muted) == Some(true);
        let level = state
            .and_then(|s| s.volume)
            .map(|v| format!("{}", (v * 100.).round() as i64));
        let side = |this: &Self, key: Key, icon: &'static str, cx: &mut Context<Self>| {
            let el = div()
                .size(px(60.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme::key_raised())
                .child(ui::icon(icon, 26., theme::text()));
            this.wire(el, key, |d| d.bg(theme::outline()), cx)
        };
        let mute = {
            let el = div()
                .h(px(36.))
                .px_4()
                .flex()
                .items_center()
                .gap_2()
                .rounded_full()
                .bg(if muted {
                    theme::power()
                } else {
                    theme::key_raised()
                })
                .child(ui::icon(
                    "mute",
                    18.,
                    if muted {
                        theme::on_power()
                    } else {
                        theme::text()
                    },
                ))
                .child(
                    div()
                        .text_size(px(size::CAPTION))
                        .text_color(if muted {
                            theme::on_power()
                        } else {
                            theme::text()
                        })
                        .child(if muted { "Muted" } else { "Mute" }),
                );
            self.wire(el, Key::Mute, |d| d.bg(theme::outline()), cx)
        };
        div()
            .p_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(28.))
            .bg(theme::key())
            .child(side(self, Key::VolumeDown, "minus", cx))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(30.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(level.clone().unwrap_or_else(|| "Volume".into())),
                            )
                            .when(level.is_some(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(size::CAPTION))
                                        .text_color(theme::muted())
                                        .child("volume"),
                                )
                            }),
                    )
                    .child(mute),
            )
            .child(side(self, Key::VolumeUp, "plus", cx))
    }

    /// Levels, one to a row: the name, then − and +.
    fn steppers(&self, device: &Device, panel: &Panel, cx: &mut Context<Self>) -> Div {
        let mut list = div()
            .flex()
            .flex_col()
            .rounded(px(20.))
            .bg(theme::card())
            .overflow_hidden();
        for (i, s) in panel.steppers.iter().enumerate() {
            let button = |this: &Self,
                          id: String,
                          cmd: &str,
                          icon: &'static str,
                          label: String,
                          cx: &mut Context<Self>| {
                this.command_button(device, id.into(), label, cmd.to_string(), cx)
                    .size(px(40.))
                    .rounded_full()
                    .bg(theme::key())
                    .child(ui::icon(icon, 18., theme::text()))
            };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .py_2()
                    .when(i > 0, |d| d.border_t_1().border_color(theme::border()))
                    .child(div().flex_1().child(s.label.clone()))
                    .child(button(
                        self,
                        format!("step-{i}-down"),
                        &s.down,
                        "minus",
                        format!("{} −", s.label),
                        cx,
                    ))
                    .child(button(
                        self,
                        format!("step-{i}-up"),
                        &s.up,
                        "plus",
                        format!("{} +", s.label),
                        cx,
                    )),
            );
        }
        list
    }

    /// A disc player's transport: chapters either side, Play raised in the middle; Stop under it.
    fn disc_transport(&self, device: &Device, panel: &Panel, cx: &mut Context<Self>) -> Div {
        let flat = |this: &Self, key: Key, icon: &'static str, cx: &mut Context<Self>| {
            let el = div()
                .flex_1()
                .h(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .child(ui::icon(icon, 24., theme::text()));
            this.wire(el, key, |d| d.bg(theme::key_raised()), cx)
        };
        let chapter = |this: &Self,
                       id: &'static str,
                       cmd: Option<&String>,
                       icon: &'static str,
                       label: &'static str,
                       cx: &mut Context<Self>| match cmd {
            Some(cmd) => this
                .command_button(device, id.into(), String::from(label), cmd.clone(), cx)
                .flex_1()
                .h(px(48.))
                .rounded_full()
                .child(ui::icon(icon, 24., theme::text()))
                .into_any_element(),
            None => div().into_any_element(),
        };
        let play = {
            let el = div()
                .size(px(56.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme::key_raised())
                .child(ui::icon("play", 28., theme::text()));
            self.wire(el, Key::Play, |d| d.bg(theme::outline()), cx)
        };
        let (previous, next) = match &panel.chapters {
            Some((p, n)) => (Some(p), Some(n)),
            None => (None, None),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .h(px(64.))
                    .p_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded_full()
                    .bg(theme::key())
                    .child(chapter(
                        self,
                        "ch-prev",
                        previous,
                        "skip-back",
                        "Previous",
                        cx,
                    ))
                    .child(flat(self, Key::Rewind, "rewind", cx))
                    .child(play)
                    .child(flat(self, Key::FastForward, "forward", cx))
                    .child(chapter(self, "ch-next", next, "skip-forward", "Next", cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.power_buttons(device, panel, cx))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(self.round_key(Key::Pause, "pause", 44., cx))
                            .child(self.round_key(Key::Stop, "stop", 44., cx)),
                    ),
            )
    }

    /// A receiver's setup menu: a small D-pad, with Back and Menu.
    fn menu_pad(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_4()
            .child(self.round_key(Key::Back, "back", 52., cx))
            .child(self.dpad(176., cx))
            .child(self.round_key(Key::Menu, "menu", 52., cx))
    }
}

fn section(title: &'static str, body: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(ui::section_label(title))
        .child(body)
}

/// A strip of chips that scrolls past two rows, so the keypad keeps its place.
fn strip(body: Div) -> Stateful<Div> {
    div()
        .id("chip-strip")
        .max_h(px(40. * 2.5 + GAP * 2.))
        .overflow_y_scroll()
        .child(body)
}
