//! The Hub's home: the first screen once a Hub is open, a whole page rather than a drawer.
//!
//! - **What's on**, large, with the way into the remote and the power button.
//! - **Activities**, one tap to start any of them.
//! - **This Hub**: its page (updates, sign-in), the remotes it knows, plugins, and its web page
//!   for activities and devices.
//! - **This phone**: the account, another Hub, the problems kept.
//!
//! The remote's ⌂ button comes back here; every way back from a Hub's pages lands here too.

use gpui::{
    AnimationExt, AnyElement, ClickEvent, Context, Div, FontWeight, ParentElement, SharedString,
    Stateful, Styled, div, prelude::*, px,
};

use super::HngApp;
use super::navigation::Tab;
use crate::haptics;
use crate::hub::sorted_activities;
use crate::theme::{self, size};
use crate::ui;

impl HngApp {
    pub(super) fn open_home(&mut self, cx: &mut Context<Self>) {
        haptics::tap();
        self.sheet = None;
        self.home_open = true;
        self.peek_update(cx);
        cx.notify();
    }

    /// Into the remote, on its Activity tab.
    pub(super) fn close_home(&mut self, cx: &mut Context<Self>) {
        self.home_open = false;
        self.tab = Tab::Activity;
        cx.notify();
    }

    /// Reads, quietly, whether the Hub has an update an admin can install, for the This Hub tile.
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
            // not an admin, or no answer: the tile just doesn't mention it
            this.update(cx, |this, cx| {
                if let Ok(u) = update {
                    this.hubs.set_update(u);
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    pub(super) fn home_view(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let tile_w = ((width - 32. - 12.) / 2.).floor();
        let running = self.running_activity().cloned();
        let busy = self.pending.is_some();

        // ---- What's on
        let (fg, bg) = (theme::on_accent_container(), theme::accent_container());
        let hero_icon = running.as_ref().map(ui::activity_icon).unwrap_or("tv");
        let caption: SharedString = match (&self.pending, &running) {
            (Some(p), _) if p == "-1" => "Turning off…".into(),
            (Some(p), _) => format!(
                "Starting {}…",
                self.activity_name(p)
                    .unwrap_or_else(|| "an activity".into())
            )
            .into(),
            (None, Some(_)) => "On now".into(),
            (None, None) => "Nothing's on".into(),
        };
        let hero = div()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .rounded(px(28.))
            .bg(if running.is_some() { bg } else { theme::card() })
            .text_color(if running.is_some() { fg } else { theme::text() })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .size(px(56.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(18.))
                            .bg(if running.is_some() {
                                theme::canvas().opacity(0.25)
                            } else {
                                theme::key()
                            })
                            .child(ui::icon(
                                hero_icon,
                                28.,
                                if running.is_some() {
                                    fg
                                } else {
                                    theme::muted()
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(px(size::SUBTITLE))
                                    .opacity(0.85)
                                    .when(running.is_some() && !busy, |d| {
                                        d.child(ui::dot(theme::live()))
                                    })
                                    .when(busy, |d| d.child(ui::dot(theme::warning())))
                                    .child(caption),
                            )
                            .child(
                                div()
                                    .text_size(px(size::REMOTE_TITLE))
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .child(
                                        running
                                            .as_ref()
                                            .map(|a| a.name.clone())
                                            .unwrap_or_else(|| "Everything's off".into()),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        ui::button(
                            "home-remote",
                            if running.is_some() {
                                "Open the remote"
                            } else {
                                "Remote"
                            },
                            if running.is_some() {
                                ui::Tone::Filled
                            } else {
                                ui::Tone::Tonal
                            },
                        )
                        .flex_1()
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_home(cx))),
                    )
                    .when(running.is_some(), |d| {
                        d.child(
                            ui::round_button(
                                "home-power",
                                "power",
                                theme::power(),
                                theme::on_power(),
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    haptics::tap();
                                    this.power_off(cx)
                                },
                            )),
                        )
                    }),
            );

        // ---- Activities
        let activities = sorted_activities(self.activities.clone());
        let running_id = running.as_ref().map(|a| a.id.clone());
        let mut grid = div().flex().flex_wrap().gap_3();
        for (i, a) in activities.iter().enumerate() {
            let on = running_id.as_deref() == Some(a.id.as_str());
            let starting = self.pending.as_deref() == Some(a.id.as_str());
            let id = a.id.clone();
            grid = grid.child(
                tile(
                    SharedString::from(format!("home-activity-{i}")),
                    tile_w,
                    ui::activity_icon(a),
                    a.name.clone().into(),
                    Some(if starting {
                        "Starting…".into()
                    } else if on {
                        "On now".into()
                    } else {
                        "Start".into()
                    }),
                    on,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    haptics::tap();
                    if !on {
                        this.start_activity(id.clone(), cx);
                    }
                    this.close_home(cx)
                })),
            );
        }

        // ---- This Hub
        let update = self.hubs.update_ready();
        let mut manage = div().flex().flex_wrap().gap_3();
        manage = manage
            .child(
                tile(
                    "home-hub".into(),
                    tile_w,
                    "hub",
                    "This Hub".into(),
                    Some(match &update {
                        Some(v) => format!("Update to {v}").into(),
                        None => "Updates, sign-in".into(),
                    }),
                    false,
                )
                .when(update.is_some(), |d| {
                    d.border_1().border_color(theme::accent())
                })
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.home_open = false;
                    this.open_hub_page(cx)
                })),
            )
            .child(
                tile(
                    "home-remotes".into(),
                    tile_w,
                    "remote",
                    "Remotes".into(),
                    Some("Pair, unpair, test".into()),
                    false,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.home_open = false;
                    this.open_remotes(cx)
                })),
            )
            .child(
                tile(
                    "home-plugins".into(),
                    tile_w,
                    "plus",
                    "Plugins".into(),
                    Some("Matter bridge and more".into()),
                    false,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.home_open = false;
                    this.open_plugins(cx)
                })),
            )
            .child(
                tile(
                    "home-setup".into(),
                    tile_w,
                    "sliders",
                    "Activities and devices".into(),
                    Some("On the Hub's web page".into()),
                    false,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(hub) = &this.hub {
                        cx.open_url(&hub.origin);
                    }
                })),
            );

        // ---- This phone
        let who: SharedString = match &self.login {
            Some(l) => format!("Signed in as {} ({})", l.username, l.role).into(),
            None => "This Hub needs no sign-in.".into(),
        };
        let mut phone = div()
            .flex()
            .flex_col()
            .rounded(px(20.))
            .bg(theme::card())
            .overflow_hidden()
            .child(
                row(
                    "home-hubs",
                    "home",
                    "Your Hubs",
                    Some("Switch to another Hub, or add one"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.home_open = false;
                    this.choose_another_hub(cx)
                })),
            );
        if self.login.is_some() {
            phone = phone.child(
                row("home-sign-out", "account", "Sign out", None)
                    .border_t_1()
                    .border_color(theme::border())
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.home_open = false;
                        this.sign_out(cx)
                    })),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(hero)
            .when(running.is_some(), |d| {
                d.child(
                    row(
                        "home-help",
                        "fix",
                        "Something not right?",
                        Some("Send the activity's inputs and power again"),
                    )
                    .rounded(px(20.))
                    .bg(theme::card())
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.close_home(cx);
                        this.start_help(cx)
                    })),
                )
            })
            .when(!activities.is_empty(), |d| {
                d.child(section("Activities", grid))
            })
            .child(section("This Hub", manage))
            .child(section(
                "This phone",
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(phone)
                    .child(div().px_1().child(ui::subtitle(who)))
                    .child(div().px_1().child(self.problems_row(cx))),
            ))
            .with_animation(
                "home-in",
                gpui::Animation::new(std::time::Duration::from_millis(180))
                    .with_easing(gpui::ease_out_quint()),
                |el, t| el.opacity(t).mt(px(12. * (1. - t))),
            )
            .into_any_element()
    }
}

fn section(label: &'static str, body: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().px_1().child(ui::section_label(label)))
        .child(body)
}

/// A square-ish tile: an icon, a name and one line under it. The running one is in the accent.
fn tile(
    id: SharedString,
    w: f32,
    icon: &'static str,
    title: SharedString,
    detail: Option<SharedString>,
    on: bool,
) -> Stateful<Div> {
    let (bg, fg, sub) = if on {
        (
            theme::accent_container(),
            theme::on_accent_container(),
            theme::on_accent_container(),
        )
    } else {
        (theme::card(), theme::text(), theme::muted())
    };
    div()
        .id(id)
        .w(px(w))
        .min_h(px(112.))
        .p_4()
        .flex()
        .flex_col()
        .justify_between()
        .gap_3()
        .rounded(px(22.))
        .bg(bg)
        .text_color(fg)
        .active(|s| s.opacity(0.8))
        .child(ui::icon_tile(icon, on))
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(size::ROW))
                        .font_weight(FontWeight::MEDIUM)
                        .line_clamp(2)
                        .child(title),
                )
                .when_some(detail, |d, text| {
                    d.child(
                        div()
                            .text_size(px(size::CAPTION))
                            .text_color(sub)
                            .truncate()
                            .child(text),
                    )
                }),
        )
}

/// A full-width row: an icon, a title and what it does.
fn row(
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
        .px_4()
        .py_3()
        .active(|s| s.bg(theme::key()))
        .child(ui::icon_tile(icon, false))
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
