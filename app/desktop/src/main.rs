//! Harmony-NG Setup: the installer for Windows and macOS (milestone M4 of
//! `docs/APP_TOOLS_DESIGN.md`), drawn with GPUI.
//!
//! The Hub work is `hng-core`, the same code as the `hng` command-line tool, called in-process.
//! The look follows `docs/UI_DESIGN.md`: its tokens (`theme.rs`), type sizes and the wizard of
//! section 10.2 (a top bar with "Step n of m", a segmented progress bar, one question per step).
//!
//! First version: step 1 finds the Hub on USB and shows what it runs; the later steps are
//! placeholders that say what comes.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod detect;
mod theme;

use std::time::Duration;

use gpui::{
    div, ease_in_out, prelude::*, px, size, Animation, AnimationExt as _, App, Bounds, Context,
    FontWeight, Role, SharedString, Task, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use gpui_platform::application;
use hng_core::hub::status::{HubStatus, System};

use detect::Detection;

/// The steps, in order: the segments of the progress bar.
const STEPS: [&str; 4] = ["Connect", "Wi-Fi", "Install", "Done"];

/// How often the first screen looks for the Hub.
const LOOK_EVERY: Duration = Duration::from_secs(1);

struct Setup {
    /// The step shown, from 0.
    step: usize,
    /// The last look for a Hub.
    detection: Detection,
    /// Counts the Hubs found, so the "found" card animates in each time one appears.
    found_count: u64,
    _watch: Task<()>,
}

impl Setup {
    fn new(cx: &mut Context<Self>) -> Self {
        let watch = cx.spawn(async move |this, cx| loop {
            let detection = cx
                .background_executor()
                .spawn(async { detect::look() })
                .await;
            let still_open = this.update(cx, |this, cx| {
                let was_found = matches!(this.detection, Detection::Found(_));
                if matches!(detection, Detection::Found(_)) && !was_found {
                    this.found_count += 1;
                }
                this.detection = detection;
                cx.notify();
            });
            if still_open.is_err() {
                return;
            }
            cx.background_executor().timer(LOOK_EVERY).await;
        });
        Self {
            step: 0,
            detection: Detection::Looking,
            found_count: 0,
            _watch: watch,
        }
    }

    fn found(&self) -> Option<&HubStatus> {
        match &self.detection {
            Detection::Found(status) => Some(status),
            _ => None,
        }
    }
}

impl Render for Setup {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.step {
            0 => self.connect_step(cx).into_any_element(),
            _ => self.next_step_placeholder(cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::canvas())
            .text_color(theme::text())
            .text_size(px(15.0))
            .child(top_bar(self.step))
            .child(body)
    }
}

/// "Set up your Harmony Hub", "Step n of m", and one segment per step.
fn top_bar(step: usize) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .px(px(32.0))
        .pt(px(24.0))
        .pb(px(16.0))
        .bg(theme::nav())
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(logo_mark())
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child("Set up your Harmony Hub"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme::text_variant())
                        .child(format!("Step {} of {}", step + 1, STEPS.len())),
                ),
        )
        .child(
            div()
                .flex()
                .gap_2()
                .children(STEPS.iter().enumerate().map(|(i, name)| {
                    let done = i <= step;
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().h(px(4.0)).rounded_full().bg(if done {
                            theme::primary()
                        } else {
                            theme::key_raised()
                        }))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(if i == step {
                                    theme::primary()
                                } else {
                                    theme::text_variant()
                                })
                                .child(*name),
                        )
                })),
        )
}

/// A small round mark in the accent colour: the app's identity until there is a real logo.
fn logo_mark() -> impl IntoElement {
    div()
        .size(px(28.0))
        .rounded_full()
        .bg(theme::primary_container())
        .flex()
        .items_center()
        .justify_center()
        .child(div().size(px(10.0)).rounded_full().bg(theme::primary()))
}

impl Setup {
    fn connect_step(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let found = self.found().is_some();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .px(px(32.0))
            .py(px(24.0))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(48.0))
                    .child(hub_illustration(found))
                    .child(
                        div()
                            .flex_1()
                            // a flex item is never narrower than its content unless told so:
                            // without this the text does not wrap and the card overflows
                            .min_w(px(0.0))
                            .max_w(px(520.0))
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                div()
                                    .text_size(px(26.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(if found {
                                        "Your Hub is connected"
                                    } else {
                                        "Plug in your Harmony Hub"
                                    }),
                            )
                            .child(
                                div()
                                    .text_color(theme::text_variant())
                                    .line_height(px(22.0))
                                    .child(
                                        "Use a micro-USB cable that carries data (some are for \
                                         charging only). The Hub takes its power from this \
                                         computer, so it does not need its own adapter.",
                                    ),
                            )
                            .child(self.detection_view()),
                    ),
            )
            .child(div().flex().justify_end().child(primary_button(
                "continue",
                "Continue",
                found,
                cx,
                |this, cx| {
                    this.step = 1;
                    cx.notify();
                },
            )))
    }

    fn detection_view(&self) -> gpui::AnyElement {
        match &self.detection {
            Detection::Looking => {
                status_chip(theme::primary(), "Looking for your Hub…", true).into_any_element()
            }
            Detection::Problem { title, detail } => div()
                .flex()
                .flex_col()
                .gap_2()
                .p(px(16.0))
                .rounded(px(theme::RADIUS_SMALL_CARD))
                .bg(theme::power_container())
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::error())
                        .child(*title),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .child(detail.clone()),
                )
                .into_any_element(),
            Detection::Found(status) => {
                let card = found_card(status);
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(status_chip(
                        theme::live(),
                        &format!("Found: {}", status.model.name()),
                        false,
                    ))
                    .child(card)
                    .with_animation(
                        SharedString::from(format!("found-{}", self.found_count)),
                        Animation::new(Duration::from_millis(400)).with_easing(ease_in_out),
                        |this, delta| this.opacity(delta).mt(px(6.0 * (1.0 - delta))),
                    )
                    .into_any_element()
            }
        }
    }

    fn next_step_placeholder(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, line) = match self.found().map(|s| &s.system) {
            Some(System::HarmonyNg) => (
                "This Hub already runs Harmony-NG",
                "Updating it from here is coming. For now its web UI does updates.",
            ),
            _ => (
                "Next: put your Hub on Harmony-NG",
                "Wi-Fi, then the install, each with its own screen. They are being built now; \
                 until then the command-line tools do these steps.",
            ),
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .px(px(32.0))
            .py(px(24.0))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap_4()
                    .max_w(px(560.0))
                    .child(
                        div()
                            .text_size(px(26.0))
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_color(theme::text_variant())
                            .line_height(px(22.0))
                            .child(line),
                    ),
            )
            .child(div().flex().justify_start().child(secondary_button(
                "back",
                "Back",
                cx,
                |this, cx| {
                    this.step = 0;
                    cx.notify();
                },
            )))
    }
}

/// The Hub, drawn: a dark puck with its light, and a ring that pulses while the app looks.
fn hub_illustration(found: bool) -> impl IntoElement {
    const BOX: f32 = 240.0;
    const PUCK: f32 = 150.0;
    let light = if found {
        theme::live()
    } else {
        theme::primary()
    };

    let mut stage = div()
        .relative()
        .flex_none()
        .size(px(BOX))
        .flex()
        .items_center()
        .justify_center();
    if !found {
        stage = stage.child(
            div()
                .absolute()
                .rounded_full()
                .border_2()
                .border_color(theme::primary())
                .with_animation(
                    "pulse",
                    Animation::new(Duration::from_millis(1800))
                        .repeat()
                        .with_easing(ease_in_out),
                    |ring, delta| {
                        let d = PUCK + (BOX - PUCK) * delta;
                        ring.size(px(d))
                            .left(px((BOX - d) / 2.0))
                            .top(px((BOX - d) / 2.0))
                            .opacity(0.7 * (1.0 - delta))
                    },
                ),
        );
    }
    stage.child(
        div()
            .size(px(PUCK))
            .rounded_full()
            .bg(theme::key())
            .border_1()
            .border_color(theme::divider())
            .flex()
            .items_end()
            .justify_center()
            .pb(px(28.0))
            .child(div().w(px(18.0)).h(px(6.0)).rounded_full().bg(light)),
    )
}

/// `HNG_SCREENSHOT=1`: screenshots for others show a made-up Wi-Fi name. Only what is drawn
/// changes; nothing sent to the Hub does.
fn screenshot_mode() -> bool {
    std::env::var_os("HNG_SCREENSHOT").is_some_and(|v| v == "1")
}

/// The details of a Hub found: what it runs and its network.
fn found_card(status: &HubStatus) -> impl IntoElement {
    let system = match &status.system {
        System::HarmonyNg => "Harmony-NG".to_owned(),
        System::Stock { version, .. } => match version {
            Some(v) => format!("Logitech firmware {v}"),
            None => "Logitech firmware".to_owned(),
        },
        System::Unknown => "Not recognised".to_owned(),
    };
    let mut rows = vec![("System", system)];
    match &status.wifi {
        Some(wifi) => {
            let network = match &wifi.network {
                Some(_) if screenshot_mode() => "MyHomeWiFi".to_owned(),
                Some(name) => name.clone(),
                None => "not set up".to_owned(),
            };
            rows.push(("Wi-Fi", network));
            rows.push((
                "Address",
                wifi.address
                    .clone()
                    .filter(|_| wifi.is_connected())
                    .unwrap_or_else(|| "none yet".to_owned()),
            ));
        }
        None => rows.push(("Wi-Fi", "not reported".to_owned())),
    }
    if let Some(key) = status.ssh_key {
        rows.push(("SSH key", if key { "installed" } else { "none" }.to_owned()));
    }
    let count = rows.len();
    div()
        .flex()
        .flex_col()
        .rounded(px(theme::RADIUS_CARD))
        .bg(theme::card())
        .children(
            rows.into_iter()
                .enumerate()
                .map(move |(i, (label, value))| {
                    let row = div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .px(px(20.0))
                        .py(px(14.0))
                        .child(div().text_color(theme::text_variant()).child(label))
                        .child(div().font_weight(FontWeight::MEDIUM).child(value));
                    if i + 1 < count {
                        row.border_b_1().border_color(theme::divider())
                    } else {
                        row
                    }
                }),
        )
}

/// A pill with a dot: state as text and colour, never colour alone.
fn status_chip(colour: gpui::Rgba, label: &str, pulsing: bool) -> impl IntoElement {
    let dot = div().size(px(8.0)).rounded_full().bg(colour);
    let dot = if pulsing {
        dot.with_animation(
            "chip-dot",
            Animation::new(Duration::from_millis(1200))
                .repeat()
                .with_easing(ease_in_out),
            |dot, delta| dot.opacity(0.35 + 0.65 * (1.0 - (2.0 * delta - 1.0).abs())),
        )
        .into_any_element()
    } else {
        dot.into_any_element()
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .self_start()
        .px(px(14.0))
        .py(px(8.0))
        .rounded_full()
        .bg(theme::running())
        .text_size(px(13.0))
        .child(dot)
        .child(label.to_owned())
}

fn primary_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    let button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .px(px(28.0))
        .py(px(12.0))
        .rounded_full()
        .font_weight(FontWeight::MEDIUM)
        .child(label);
    if enabled {
        button
            .focusable()
            .tab_stop(true)
            .bg(theme::primary())
            .text_color(theme::on_primary())
            .cursor_pointer()
            .hover(|style| style.opacity(0.9))
            .on_click(cx.listener(move |this, _, _, cx| on_press(this, cx)))
    } else {
        button
            .bg(theme::key_raised())
            .text_color(theme::text_variant())
    }
}

fn secondary_button(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .px(px(24.0))
        .py(px(12.0))
        .rounded_full()
        .bg(theme::key_raised())
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| style.bg(theme::primary_container()))
        .on_click(cx.listener(move |this, _, _, cx| on_press(this, cx)))
        .child(label)
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(920.0), px(620.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Harmony-NG Setup".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(Setup::new),
        )
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
