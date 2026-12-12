//! Getting around: the system menu (the ☰ drawer, open when the app starts) and the tabs under
//! the remote.
//!
//! - **The menu** keeps the Hub and the app apart: *This Hub* is its setup (activities and
//!   devices on its web page, plugins, Help), *App* is this phone (the account, another Hub, the
//!   problems kept). Its first row goes to the remote.
//! - **The tabs** are for every day: *Activity* is the running activity's remote (or the list
//!   when everything is off), *Favorites* the favourites of every activity from the Hub's remote
//!   setup, *Devices* any device's own page, in an activity or not.

use gpui::{
    AnimationExt, AnyElement, ClickEvent, Context, Div, FontWeight, ParentElement, SharedString,
    Stateful, Styled, div, prelude::*, px,
};

use super::HngApp;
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
        (Tab::Favorites, "Favorites", "start"),
        (Tab::Devices, "Devices", "list"),
    ];
}

/// The outline icon for a device, from its kind.
fn device_icon(device: &Device) -> &'static str {
    match profiles::kind(device) {
        Kind::Receiver => "volume",
        Kind::Disc => "movie",
        Kind::Streamer => "start",
        Kind::Tuner => "list",
        Kind::Game => "game",
        Kind::Display | Kind::Other => "tv",
    }
}

impl HngApp {
    // ---- The menu ---------------------------------------------------------------------------

    pub(super) fn open_menu(&mut self, cx: &mut Context<Self>) {
        self.sheet = None;
        self.menu_open = true;
        cx.notify();
    }

    pub(super) fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu_open = false;
        cx.notify();
    }

    /// The ☰ drawer, over the remote.
    pub(super) fn menu_view(
        &mut self,
        top: gpui::Pixels,
        bottom: gpui::Pixels,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let panel_w = (width * 0.86).min(340.);
        let running = self.running_activity().map(|a| a.name.clone());
        let live = self.link == super::Link::Live;
        let who: SharedString = match &self.login {
            Some(l) => format!("Signed in as {} ({})", l.username, l.role).into(),
            None => "This Hub needs no sign-in.".into(),
        };

        let remote_row = div()
            .id("menu-remote")
            .flex()
            .items_center()
            .gap_3()
            .p_4()
            .rounded(px(20.))
            .bg(theme::accent_container())
            .text_color(theme::on_accent_container())
            .active(|s| s.opacity(0.8))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.tab = Tab::Activity;
                this.close_menu(cx)
            }))
            .child(ui::icon(
                if running.is_some() { "play" } else { "tv" },
                22.,
                theme::on_accent_container(),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(running.clone().unwrap_or_else(|| "Everything's off".into())),
                    )
                    .child(
                        div()
                            .text_size(px(size::CAPTION))
                            .child(if running.is_some() {
                                "Open the remote"
                            } else {
                                "Choose an activity"
                            }),
                    ),
            )
            .child(ui::icon("chevron-right", 20., theme::on_accent_container()));

        let mut hub_items = div().flex().flex_col();
        hub_items = hub_items
            .child(
                menu_row(
                    "menu-hub",
                    "hub",
                    "This Hub",
                    Some("Software update, sign-in, forget it"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.menu_open = false;
                    this.open_hub_page(cx)
                })),
            )
            .child(
                menu_row(
                    "menu-remotes",
                    "remote",
                    "Remotes",
                    Some("The remotes it knows, live"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.menu_open = false;
                    this.open_remotes(cx)
                })),
            )
            .child(
                menu_row(
                    "menu-setup",
                    "list",
                    "Activities and devices",
                    Some("Add and change them on the Hub's web page"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(hub) = &this.hub {
                        cx.open_url(&hub.origin);
                    }
                })),
            )
            .child(
                menu_row(
                    "menu-plugins",
                    "plus",
                    "Plugins",
                    Some("Matter bridge and more"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.menu_open = false;
                    this.open_plugins(cx)
                })),
            );
        if running.is_some() {
            hub_items = hub_items.child(
                menu_row(
                    "menu-help",
                    "fix",
                    "Help",
                    Some("Something not right? Send the activity again"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.menu_open = false;
                    this.tab = Tab::Activity;
                    this.start_help(cx)
                })),
            );
        }

        let app_items = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(ui::subtitle(who))
            .child(self.problems_row(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        menu_row(
                            "menu-other-hub",
                            "home",
                            "Your Hubs",
                            Some("Switch to another Hub, or add one"),
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.menu_open = false;
                                this.choose_another_hub(cx)
                            },
                        )),
                    )
                    .when(self.login.is_some(), |d| {
                        d.child(
                            menu_row("menu-sign-out", "account", "Sign out", None).on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.menu_open = false;
                                    this.sign_out(cx)
                                }),
                            ),
                        )
                    }),
            );

        let panel = div()
            .id("menu")
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(panel_w))
            .bg(theme::nav())
            .border_r_1()
            .border_color(theme::border())
            .overflow_y_scroll()
            .child(
                div()
                    .pt(top + px(12.))
                    .pb(bottom + px(16.))
                    .px_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(ui::screen_title("Harmony-NG"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(ui::dot(if live {
                                        theme::live()
                                    } else {
                                        theme::warning()
                                    }))
                                    .child(ui::subtitle(format!(
                                        "{} · {}",
                                        self.hub_name,
                                        if live { "live" } else { "connecting" }
                                    ))),
                            ),
                    )
                    .child(remote_row)
                    .child(ui::section_label("This Hub"))
                    .child(hub_items)
                    .child(ui::section_label("App"))
                    .child(app_items),
            )
            .with_animation(
                "menu-in",
                gpui::Animation::new(std::time::Duration::from_millis(220))
                    .with_easing(gpui::ease_out_quint()),
                move |el, t| el.ml(px(-panel_w * (1. - t))),
            );
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("menu-scrim")
                    .absolute()
                    .inset_0()
                    .bg(theme::scrim())
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_menu(cx))),
            )
            .child(panel)
            .into_any_element()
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
            .bg(theme::nav())
            .pb((bottom - px(14.)).max(px(0.)));
        for (tab, label, icon) in Tab::ALL {
            let on = self.tab == tab;
            let colour = if on { theme::accent() } else { theme::muted() };
            bar = bar.child(
                div()
                    .id(SharedString::from(format!("tab-{label}")))
                    .flex_1()
                    .h(px(50.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_0p5()
                    .active(|s| s.opacity(0.7))
                    .child(ui::icon(icon, 22., colour))
                    .child(
                        div()
                            .text_size(px(size::CAPTION))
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
                            .when(is_running, |d| d.child(ui::dot(theme::live())))
                            .child(ui::section_label(activity.name.clone())),
                    )
                    .child(grid),
            );
        }
        if !any {
            body = body.child(empty(
                "start",
                if self.remote_map.is_none() {
                    "This Hub has no remote setup for this phone to read yet."
                } else {
                    "No favourites yet. Add them to an activity on the Hub's web page."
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
        let w = ((width - 32. - 8.) / 2.).floor();
        let button = b.clone();
        let activity = activity_id.to_owned();
        div()
            .id(SharedString::from(format!("favtab-{activity_id}-{i}")))
            .w(px(w))
            .h(px(52.))
            .px_3()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(16.))
            .bg(theme::key())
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
            self.note_sent(&button.label, &binding);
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
        let mut list = div()
            .flex()
            .flex_col()
            .rounded(px(20.))
            .bg(theme::card())
            .overflow_hidden();
        let devices: Vec<Device> = self
            .devices
            .iter()
            .filter(|d| !d.hide_on_remote)
            .cloned()
            .collect();
        for (i, d) in devices.iter().enumerate() {
            let id = d.id.clone();
            let on = running.contains(&d.id);
            let detail = [d.kind.as_str(), d.model.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            list = list.child(
                div()
                    .id(SharedString::from(format!("device-{i}")))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .when(i > 0, |d| d.border_t_1().border_color(theme::border()))
                    .active(|s| s.bg(theme::key()))
                    .child(ui::icon_tile(device_icon(d), on))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().truncate().child(d.name.clone()))
                            .when(!detail.is_empty() || on, |row| {
                                row.child(
                                    div()
                                        .text_size(px(size::CAPTION))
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
                    .child(ui::icon("chevron-right", 20., theme::muted()))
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
                    d.child(empty(
                        "tv",
                        "This Hub has no devices yet. Add them on the Hub's web page.",
                    ))
                } else {
                    d.child(list)
                }
            })
            .into_any_element()
    }

    /// One device's remote from the Devices tab: its name and a way back, then the remote's
    /// controls pointed at it.
    fn device_remote(&mut self, device: &Device, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                ui::round_button("devices-back", "chevron-left", theme::key(), theme::text())
                    .size(px(40.))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.open_device_page(None, cx)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(size::REMOTE_TITLE))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(device.name.clone()),
            );
        self.controls(header, None, width, cx)
    }
}

/// A row of the menu: an icon, a title and what it does.
fn menu_row(
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    detail: Option<&'static str>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .py_3()
        .rounded(px(12.))
        .active(|s| s.opacity(0.7))
        .child(ui::icon(icon, 22., theme::text()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().text_size(px(size::ROW)).child(title))
                .when_some(detail, |d, text| {
                    d.child(
                        div()
                            .text_size(px(size::CAPTION))
                            .text_color(theme::muted())
                            .child(text),
                    )
                }),
        )
        .child(ui::icon("chevron-right", 18., theme::muted()))
}

fn empty(icon: &'static str, text: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .py_10()
        .child(ui::icon(icon, 40., theme::muted()))
        .child(ui::subtitle(text))
}
