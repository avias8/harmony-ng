//! Getting around under the remote: the tabs. (The Hub's home, which the remote's ⌂ button opens,
//! is `home_screen.rs`.)
//!
//! - **The tabs** are for every day: *Activity* is the running activity's remote (or the list
//!   when everything is off), *Favorites* the favourites of every activity from the Hub's remote
//!   setup, *Devices* any device's own page, in an activity or not.

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, ParentElement, SharedString, Stateful,
    Styled, div, prelude::*, px,
};

use super::{HngApp, Screen, card};
use crate::haptics;
use crate::hub::{Device, KeyAction, activity_devices, sorted_activities};
use crate::keypad::Binding;
use crate::profiles::{self, Kind};
use crate::setup::{self, Setup};
use crate::theme::{self, size};
use crate::ui;

/// The tabs under the remote.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Activity,
    Favorites,
    Devices,
}

impl Tab {
    const ALL: [(Tab, &'static str, &'static str); 3] = [
        (Tab::Activity, "Activity", "tv"),
        (Tab::Favorites, "Favorites", "star"),
        (Tab::Devices, "Devices", "devices"),
    ];
}

/// The outline icon for a device, from its kind.
pub(super) fn device_icon(device: &Device) -> &'static str {
    match profiles::kind(device) {
        Kind::Receiver => "volume",
        Kind::Disc => "movie",
        Kind::Streamer => "start",
        Kind::Tuner => "list",
        Kind::Game => "game",
        Kind::Display => "tv",
        Kind::Other => match profiles::other(device) {
            profiles::Other::Light => "light",
            profiles::Other::Shade => "shade",
            profiles::Other::Audio => "volume",
            profiles::Other::Unknown => "tv",
        },
    }
}

impl HngApp {
    /// Whether a swipe from the left edge has somewhere to go.
    pub(super) fn can_swipe_back(&self) -> bool {
        match self.screen {
            Screen::Remote if self.home_open => {
                self.home.editor.as_ref().is_some_and(|editor| !editor.is_saving())
            }
            Screen::Hubs => self.hubs.manual,
            Screen::Loading => false,
            _ => true,
        }
    }

    pub(super) fn swipe_back(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        window.dismiss_virtual_keyboard();
        match self.screen {
            Screen::Remote if self.home_open => {
                self.home.editor = None;
                cx.notify();
            }
            Screen::Remote if self.tab == Tab::Devices && self.device_page.is_some() => {
                self.open_device_page(None, cx)
            }
            Screen::Remote => self.open_home(cx),
            Screen::Hubs => {
                self.hubs.manual = false;
                self.connect_error = None;
                cx.notify();
            }
            Screen::SignIn => self.choose_another_hub(cx),
            _ => self.hubs_back(cx),
        }
    }

    // ---- The tabs ---------------------------------------------------------------------------

    pub(super) fn select_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if tab == self.tab {
            // Devices again: back to the list.
            if tab == Tab::Devices && self.device_page.is_some() {
                self.open_device_page(None, cx);
            }
            return;
        }
        haptics::tap();
        self.sheet = None;
        // A device page belongs to the tab it was opened in.
        if self.device_page.is_some() {
            self.device_page = None;
            self.refresh_keymap();
        }
        self.tab = tab;
        cx.notify();
    }

    pub(super) fn tab_bar(&self, bottom: gpui::Pixels, cx: &mut Context<Self>) -> Div {
        let mut bar = div()
            .flex()
            .flex_none()
            .border_t_1()
            .border_color(theme::border())
            .bg(theme::canvas())
            // An iPhone's home indicator is thin enough to share the row. Android's bar is not.
            .pb(if cfg!(target_os = "android") { bottom } else { (bottom - px(14.)).max(px(0.)) });
        for (tab, label, icon) in Tab::ALL {
            let on = self.tab == tab;
            let colour = if on { theme::accent() } else { theme::muted() };
            bar = bar.child(
                div()
                    .id(SharedString::from(format!("tab-{label}")))
                    .children(crate::platform_actions::control(label,
                        if on { crate::platform_actions::Control::Selected }
                        else { crate::platform_actions::Control::Button }))
                    .flex_1()
                    .h(px(54.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_0p5()
                    .active(|s| s.opacity(0.7))
                    .child(ui::icon(icon, 24., colour))
                    .child(
                        div()
                            .text_size(px(size::OVERLINE))
                            .text_color(colour)
                            .when(on, |d| d.font_weight(FontWeight::MEDIUM))
                            .child(label),
                    )
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.select_tab(tab, cx)),
                    ),
            );
        }
        bar
    }

    /// What the Remote screen shows for the open tab.
    pub(super) fn tab_view(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        match self.tab {
            Tab::Activity => self.remote_view(width, cx),
            Tab::Favorites => self.favorites_view(width, cx),
            Tab::Devices => match self.page_device() {
                Some(device) => self.device_remote(&device, width, cx),
                None => self.devices_view(cx),
            },
        }
    }

    // ---- Favorites --------------------------------------------------------------------------

    /// Every activity's favourites, the running activity first. A favourite of another activity
    /// starts it, then sends.
    fn favorites_view(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().flex().flex_col().gap_4().child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(ui::screen_title("Favorites"))
                .child(ui::subtitle(
                    "Channels and shortcuts from each activity. One in another activity starts it first.",
                )),
        );
        let running = self.current.running_id().map(str::to_owned);
        let mut activities = sorted_activities(self.activities.clone());
        activities.sort_by_key(|a| Some(&a.id) != running.as_ref());
        let mut any = false;
        for activity in activities {
            let favorites = self
                .remote_map
                .as_ref()
                .map(|m| Setup::for_activity(m, &activity.id).favorites)
                .unwrap_or_default();
            if favorites.is_empty() {
                continue;
            }
            any = true;
            let is_running = running.as_deref() == Some(activity.id.as_str());
            let mut grid = div().flex().flex_wrap().gap_2();
            for (i, b) in favorites.iter().enumerate() {
                grid = grid.child(self.favorite_chip(&activity.id, i, b, width, cx));
            }
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(is_running, |d| d.child(div().pt_2().child(ui::dot(theme::live()))))
                            .child(ui::section_label(activity.name.clone())),
                    )
                    .child(grid),
            );
        }
        if !any {
            body = body.child(ui::empty(
                "star",
                "No favorites yet",
                if self.remote_map.is_none() {
                    "This Hub has no remote setup to read yet."
                } else {
                    "Add channels and shortcuts to an activity on the Hub's web page."
                },
            ));
        }
        body.into_any_element()
    }

    fn favorite_chip(
        &self,
        activity_id: &str,
        i: usize,
        b: &setup::Button,
        width: f32,
        _cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let columns = if width >= 700. { 4. } else { 2. };
        let w = ((width - 32. - 8. * (columns - 1.)) / columns).floor();
        let button = b.clone();
        let activity = activity_id.to_owned();
        div()
            .id(SharedString::from(format!("favtab-{activity_id}-{i}")))
            .children(crate::platform_actions::control(&b.label, crate::platform_actions::Control::Button))
            .w(px(w))
            .h(px(52.))
            .px_3()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(16.))
            .bg(theme::key_face())
            .border_1()
            .border_color(theme::border())
            .text_size(px(size::BODY))
            .font_weight(FontWeight::MEDIUM)
            .active(|s| s.bg(theme::key_raised()))
            .child(div().truncate().child(b.label.clone()))
            .on_click(_cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.press_favorite(&activity, &button, cx)
            }))
    }

    fn press_favorite(
        &mut self,
        activity_id: &str,
        button: &setup::Button,
        cx: &mut Context<Self>,
    ) {
        haptics::tap();
        if self.current.running_id() == Some(activity_id) {
            self.send_button(button);
            cx.notify();
        } else {
            self.after_start = Some((activity_id.to_owned(), button.clone()));
            self.tab = Tab::Activity;
            self.start_activity(activity_id.to_owned(), cx);
        }
    }

    /// Sends a setup button's command as one tap.
    pub(super) fn send_button(&mut self, button: &setup::Button) {
        let device_name = self
            .devices
            .iter()
            .find(|d| d.id == button.device_id)
            .map(|d| d.name.clone())
            .unwrap_or_default();
        let binding = Binding {
            device_id: button.device_id.clone(),
            device_name,
            command: button.command.clone(),
            from_setup: true,
        };
        if let Some(sender) = &self.sender {
            sender.send(&binding.device_id, &binding.command, KeyAction::Tap);
            self.note_sent(&binding);
        }
    }

    // ---- Devices ----------------------------------------------------------------------------

    fn devices_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let running: Vec<String> = self
            .running_activity()
            .map(|a| {
                activity_devices(a, &self.devices)
                    .into_iter()
                    .map(|d| d.id)
                    .collect()
            })
            .unwrap_or_default();
        let mut list = card();
        let devices: Vec<Device> = self
            .devices
            .iter()
            .filter(|d| !d.hide_on_remote && !d.hide_in_devices_tab)
            .cloned()
            .collect();
        for (i, d) in devices.iter().enumerate() {
            let id = d.id.clone();
            let on = running.contains(&d.id);
            let detail = profiles::detail(d);
            list = list.child(
                div()
                    .id(SharedString::from(format!("device-{i}")))
                    .children(crate::platform_actions::control(&d.name, crate::platform_actions::Control::Button))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .when(i > 0, |d| d.border_t_1().border_color(theme::border()))
                    .min_h(px(68.))
                    .active(|s| s.bg(theme::key()))
                    .child(ui::icon_tile(device_icon(d), on))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().truncate().font_weight(FontWeight::MEDIUM).child(d.name.clone()))
                            .when(!detail.is_empty() || on, |row| {
                                row.child(
                                    div()
                                        .text_size(px(size::SUBTITLE))
                                        .text_color(theme::muted())
                                        .truncate()
                                        .child(if on {
                                            if detail.is_empty() {
                                                "On now, in the running activity".to_string()
                                            } else {
                                                format!("{detail} · on now")
                                            }
                                        } else {
                                            detail.clone()
                                        }),
                                )
                            }),
                    )
                    .child(ui::icon("chevron-right", 18., theme::outline()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.open_device_page(Some(id.clone()), cx)
                    })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(ui::screen_title("Devices"))
                    .child(ui::subtitle(
                        "Each device's own remote, whatever activity is on.",
                    )),
            )
            .map(|d| {
                if devices.is_empty() {
                    d.child(ui::empty(
                        "devices",
                        "No devices yet",
                        "Add your first device with a plugin or on the Hub’s web page.",
                    ))
                } else {
                    d.child(list)
                }
            })
            .child(
                card().child(
                    super::row("device-plugins", false)
                        .children(crate::platform_actions::control("Device plugins", crate::platform_actions::Control::Button))
                        .child(ui::icon_tile("download", false))
                        .child(super::row_text("Device plugins", "Apple TV and other network devices"))
                        .child(ui::icon("chevron-right", 18., theme::outline()))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_device_plugins(cx))),
                ),
            )
            .into_any_element()
    }

    /// One device's remote from the Devices tab: its name and a way back, then the remote's
    /// controls pointed at it.
    fn device_remote(&mut self, device: &Device, width: f32, cx: &mut Context<Self>) -> AnyElement {
        // The sidebar already lists the devices.
        let roomy = self.roomy();
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .when(!roomy, |d| {
                d.child(
                    ui::round_button("devices-back", "chevron-left", theme::key(), theme::text())
                        .size(px(40.))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.open_device_page(None, cx)
                        })),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(if roomy { 30. } else { size::REMOTE_TITLE }))
                    .font_weight(if roomy { FontWeight::SEMIBOLD } else { FontWeight::BOLD })
                    .truncate()
                    .child(device.name.clone()),
            );
        self.controls(header, None, width, cx)
    }
}

