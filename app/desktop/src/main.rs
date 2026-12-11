//! Harmony-NG Setup: the installer for Windows and macOS (milestone M4 of
//! `docs/APP_TOOLS_DESIGN.md`), drawn with GPUI.
//!
//! The Hub work is `hng-core`, the same code as the `hng` command-line tool, called in-process.
//! The look follows `docs/UI_DESIGN.md`: its tokens (`theme.rs`), type sizes and the wizard of
//! section 10.2 (a top bar with "Step n of m", a segmented progress bar, one question per step).
//!
//! Step 1 finds the Hub on USB and shows what it runs; step 2 gives it its Wi-Fi over USB. The
//! install and the last step are placeholders that say what comes.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod detect;
mod text_field;
mod theme;

use std::time::{Duration, Instant};

use gpui::{
    actions, div, ease_in_out, prelude::*, px, size, Animation, AnimationExt as _, AnyElement, App,
    Bounds, Context, Entity, FocusHandle, Focusable, FontWeight, KeyBinding, Rgba, Role,
    SharedString, Task, TitlebarOptions, Toggled, Window, WindowBounds, WindowOptions,
};
use gpui_platform::application;
use hng_core::hub::status::{HubStatus, System, Wifi};
use hng_core::hub::wifi::{Credentials, Encryption, Outcome, WifiChange, WifiError};

use detect::{Backend, Detection};
use text_field::TextField;

actions!(setup, [Submit, FocusNext, FocusPrevious]);

/// The steps, in order: the segments of the progress bar.
const STEPS: [&str; 4] = ["Connect", "Wi-Fi", "Install", "Done"];
const CONNECT: usize = 0;
const WIFI: usize = 1;

/// How often the first screen looks for the Hub.
const LOOK_EVERY: Duration = Duration::from_secs(1);

struct Setup {
    backend: Backend,
    /// The step shown, from 0.
    step: usize,
    /// The last look for a Hub.
    detection: Detection,
    /// Counts the Hubs found, so the "found" card animates in each time one appears.
    found_count: u64,
    focus: FocusHandle,
    wifi: WifiStep,
    _watch: Task<()>,
    /// The Wi-Fi attempt running, and the clock that redraws its seconds.
    _work: Vec<Task<()>>,
}

struct WifiStep {
    ssid: Entity<TextField>,
    password: Entity<TextField>,
    open_network: bool,
    show_password: bool,
    /// The form is shown although the Hub is on a network: "Use another network" was pressed.
    changing: bool,
    /// What is wrong with the form, found before anything was sent.
    form_error: Option<String>,
    attempt: Attempt,
}

enum Attempt {
    None,
    Running {
        ssid: String,
        started: Instant,
    },
    Joined {
        ssid: String,
        address: Option<String>,
    },
    Failed {
        title: String,
        detail: String,
    },
}

impl Setup {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let backend = Backend::from_env();
        let watch = cx.spawn(async move |this, cx| loop {
            // the first screen only: a look opens the Hub, which would get in the way of the
            // Wi-Fi write, and the later steps know the Hub already
            let Ok(looking) = this.update(cx, |this, _| this.step == CONNECT) else {
                return;
            };
            if looking {
                let detection = cx
                    .background_executor()
                    .spawn(async move { backend.look() })
                    .await;
                let still_open = this.update(cx, |this, cx| {
                    if this.step != CONNECT {
                        return;
                    }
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
            }
            cx.background_executor().timer(LOOK_EVERY).await;
        });
        let mut setup = Self {
            backend,
            step: CONNECT,
            detection: Detection::Looking,
            found_count: 0,
            focus: cx.focus_handle(),
            wifi: WifiStep {
                ssid: cx.new(|cx| TextField::new("Network name", "Your Wi-Fi's name", cx)),
                password: cx.new(|cx| TextField::new("Password", "Its password", cx).password()),
                open_network: false,
                show_password: false,
                changing: false,
                form_error: None,
                attempt: Attempt::None,
            },
            _watch: watch,
            _work: Vec::new(),
        };
        if backend == Backend::Simulated {
            if let Some(state) = std::env::var_os("HNG_DEMO") {
                setup.open_on(&state.to_string_lossy(), window, cx);
            }
        }
        setup
    }

    /// `HNG_DEMO=<state>`, with the simulated Hub only: opens on one state of the screens, for
    /// screenshots. The results go through the same code as real ones.
    fn open_on(&mut self, state: &str, window: &mut Window, cx: &mut Context<Self>) {
        let network = if state == "wifi-keep" {
            Some("MyHomeWiFi".to_owned())
        } else {
            None
        };
        self.detection = Detection::Found(detect::simulated_hub(network));
        self.found_count = 1;
        let fill = |this: &mut Self, ssid: &str, password: &str, cx: &mut Context<Self>| {
            this.wifi
                .ssid
                .update(cx, |field, cx| field.set_text(ssid, cx));
            this.wifi
                .password
                .update(cx, |field, cx| field.set_text(password, cx));
        };
        match state {
            "wifi" | "wifi-keep" => self.go_to(WIFI, window, cx),
            "wifi-filled" => {
                fill(self, "MyHomeWiFi", "correct horse", cx);
                self.go_to(WIFI, window, cx);
            }
            "wifi-connecting" => {
                self.go_to(WIFI, window, cx);
                self.wifi.attempt = Attempt::Running {
                    ssid: "MyHomeWiFi".to_owned(),
                    started: Instant::now()
                        .checked_sub(Duration::from_secs(12))
                        .unwrap_or_else(Instant::now),
                };
            }
            "wifi-joined" => {
                self.go_to(WIFI, window, cx);
                self.wifi_done(Ok(detect::simulated_change("MyHomeWiFi")), cx);
            }
            "wifi-failed" => {
                fill(self, "MyHomeWiFi-5G", "correct horse", cx);
                self.go_to(WIFI, window, cx);
                self.wifi_done(Ok(detect::simulated_change("MyHomeWiFi-5G")), cx);
            }
            "install" => self.go_to(WIFI + 1, window, cx),
            _ => {}
        }
    }

    fn found(&self) -> Option<&HubStatus> {
        match &self.detection {
            Detection::Found(status) => Some(status),
            _ => None,
        }
    }

    /// The network the Hub is on, with an address.
    fn hub_network(&self) -> Option<&Wifi> {
        self.found()?
            .wifi
            .as_ref()
            .filter(|wifi| wifi.is_connected())
    }

    fn go_to(&mut self, step: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        if step == WIFI {
            if self.hub_network().is_none() {
                self.wifi.changing = true;
            }
            if self.wifi_form_shown() {
                self.focus_wifi_form(window, cx);
            }
        }
        cx.notify();
    }

    fn wifi_form_shown(&self) -> bool {
        match self.wifi.attempt {
            Attempt::Running { .. } | Attempt::Joined { .. } => false,
            Attempt::Failed { .. } => true,
            Attempt::None => self.wifi.changing || self.hub_network().is_none(),
        }
    }

    fn focus_wifi_form(&self, window: &mut Window, cx: &mut Context<Self>) {
        let empty = self.wifi.ssid.read(cx).text().is_empty();
        let field = if empty {
            &self.wifi.ssid
        } else {
            &self.wifi.password
        };
        window.focus(&field.read(cx).focus_handle(cx), cx);
    }

    fn on_submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.step == WIFI && self.wifi_form_shown() {
            self.connect(window, cx);
        }
    }

    /// Checks the form, then sends the settings off the UI thread.
    fn connect(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.wifi.attempt, Attempt::Running { .. }) {
            return;
        }
        let ssid = self.wifi.ssid.read(cx).text().to_owned();
        let (password, encryption) = if self.wifi.open_network {
            (String::new(), Encryption::Open)
        } else {
            (
                self.wifi.password.read(cx).text().to_owned(),
                Encryption::Wpa2Psk,
            )
        };
        let credentials = match Credentials::new(&ssid, &password, encryption) {
            Ok(credentials) => credentials,
            Err(problem) => {
                self.wifi.form_error = Some(sentence(&problem.to_string()));
                cx.notify();
                return;
            }
        };
        drop(password);
        self.wifi.form_error = None;
        self.wifi.attempt = Attempt::Running {
            ssid,
            started: Instant::now(),
        };
        let backend = self.backend;
        let attempt = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { backend.set_wifi(&credentials) })
                .await;
            this.update(cx, |this, cx| this.wifi_done(result, cx)).ok();
        });
        let clock = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let running = this.update(cx, |this, cx| {
                cx.notify();
                matches!(this.wifi.attempt, Attempt::Running { .. })
            });
            if !matches!(running, Ok(true)) {
                return;
            }
        });
        self._work = vec![attempt, clock];
        cx.notify();
    }

    fn wifi_done(&mut self, result: Result<WifiChange, WifiError>, cx: &mut Context<Self>) {
        self.wifi.attempt =
            match result {
                Ok(change) => {
                    let shown = shown_network(&change.requested);
                    match change.outcome {
                    Outcome::Connected => {
                        let address = change.wifi.as_ref().and_then(|w| w.address.clone());
                        if let Detection::Found(status) = &mut self.detection {
                            status.wifi = change.wifi;
                        }
                        // the password has done its work: it leaves the screen and memory
                        self.wifi.password.update(cx, |field, cx| field.set_text("", cx));
                        self.wifi.changing = false;
                        Attempt::Joined {
                            ssid: change.requested,
                            address,
                        }
                    }
                    Outcome::Failed => Attempt::Failed {
                        title: format!("Your Hub could not join {shown}"),
                        detail: change
                            .wifi
                            .and_then(|w| w.last_error)
                            .map(|e| format!("The Hub says: {e}. "))
                            .unwrap_or_default()
                            + "Check the password, and that this is a 2.4 GHz network. The Hub \
                               kept its previous settings.",
                    },
                    Outcome::NoAddress => Attempt::Failed {
                        title: format!("Your Hub did not get an address on {shown}"),
                        detail: "It may still join. Check the network name and the password, \
                                 and try again."
                            .to_owned(),
                    },
                }
                }
                Err(error) => Attempt::Failed {
                    title: "The settings did not reach the Hub".to_owned(),
                    detail: detect::wifi_error_text(&error),
                },
            };
        cx.notify();
    }
}

impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.step {
            CONNECT => self.connect_step(cx).into_any_element(),
            WIFI => self.wifi_step(window, cx).into_any_element(),
            _ => self.install_placeholder(cx).into_any_element(),
        };
        div()
            .key_context("Setup")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_submit))
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, cx| window.focus_prev(cx)))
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

/// A screen of the wizard: the illustration, the question with its help line and content,
/// and the buttons at the bottom.
fn step_layout(
    illustration: impl IntoElement,
    question: impl Into<SharedString>,
    help: impl Into<SharedString>,
    content: impl IntoElement,
    footer: impl IntoElement,
) -> impl IntoElement {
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
                .child(illustration)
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
                                .child(question.into()),
                        )
                        .child(
                            div()
                                .text_color(theme::text_variant())
                                .line_height(px(22.0))
                                .child(help.into()),
                        )
                        .child(content),
                ),
        )
        .child(footer)
}

/// Back on the left, the way forward on the right.
fn footer(back: Option<AnyElement>, forward: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .justify_between()
        .items_center()
        .child(back.unwrap_or_else(|| div().into_any_element()))
        .child(forward)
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
        step_layout(
            hub_illustration(
                if found {
                    theme::live()
                } else {
                    theme::primary()
                },
                !found,
            ),
            if found {
                "Your Hub is connected"
            } else {
                "Plug in your Harmony Hub"
            },
            "Use a micro-USB cable that carries data (some are for charging only). The Hub \
             takes its power from this computer, so it does not need its own adapter.",
            self.detection_view(),
            footer(
                None,
                primary_button("continue", "Continue", found, cx, |this, window, cx| {
                    this.go_to(WIFI, window, cx)
                }),
            ),
        )
    }

    fn detection_view(&self) -> AnyElement {
        match &self.detection {
            Detection::Looking => {
                status_chip(theme::primary(), "Looking for your Hub…", true).into_any_element()
            }
            Detection::Problem { title, detail } => {
                problem_card(title.to_string(), detail.clone()).into_any_element()
            }
            Detection::Found(status) => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(status_chip(
                    theme::live(),
                    &format!("Found: {}", status.model.name()),
                    false,
                ))
                .child(found_card(status))
                .with_animation(
                    SharedString::from(format!("found-{}", self.found_count)),
                    Animation::new(Duration::from_millis(400)).with_easing(ease_in_out),
                    |this, delta| this.opacity(delta).mt(px(6.0 * (1.0 - delta))),
                )
                .into_any_element(),
        }
    }

    fn wifi_step(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let back = |cx: &mut Context<Self>| {
            Some(
                secondary_button("back", "Back", cx, |this, window, cx| {
                    this.go_to(CONNECT, window, cx)
                })
                .into_any_element(),
            )
        };
        let to_install = |enabled: bool, cx: &mut Context<Self>| {
            primary_button("continue", "Continue", enabled, cx, |this, window, cx| {
                this.go_to(WIFI + 1, window, cx)
            })
        };

        if let Attempt::Running { ssid, started } = &self.wifi.attempt {
            let seconds = started.elapsed().as_secs();
            return step_layout(
                hub_illustration(theme::primary(), true),
                format!("Connecting your Hub to {}", shown_network(ssid)),
                "The Hub tests the network before it switches to it. This takes up to 40 \
                 seconds; keep the Hub plugged in.",
                status_chip(
                    theme::primary(),
                    &format!("Waiting for the Hub… {seconds} s"),
                    true,
                ),
                footer(None, to_install(false, cx)),
            )
            .into_any_element();
        }

        if let Attempt::Joined { ssid, address } = &self.wifi.attempt {
            return step_layout(
                hub_illustration(theme::live(), false),
                format!("Your Hub is on {}", shown_network(ssid)),
                "It keeps this network from now on, also after a restart.",
                details_card(vec![
                    ("Wi-Fi", shown_network(ssid)),
                    (
                        "Address",
                        address.clone().unwrap_or_else(|| "none yet".to_owned()),
                    ),
                ]),
                footer(back(cx), to_install(true, cx)),
            )
            .into_any_element();
        }

        if !self.wifi_form_shown() {
            let wifi = self.hub_network().cloned();
            let network = wifi
                .as_ref()
                .and_then(|w| w.network.as_deref())
                .map(shown_network)
                .unwrap_or_default();
            let address = wifi.and_then(|w| w.address).unwrap_or_default();
            return step_layout(
                hub_illustration(theme::live(), false),
                format!("Your Hub is on {network}"),
                "Keep this network, or move the Hub to another one.",
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(details_card(vec![
                        ("Wi-Fi", network.clone()),
                        ("Address", address),
                    ]))
                    .child(div().flex().child(secondary_button(
                        "another-network",
                        "Use another network",
                        cx,
                        |this, window, cx| {
                            this.wifi.changing = true;
                            this.focus_wifi_form(window, cx);
                            cx.notify();
                        },
                    ))),
                footer(back(cx), to_install(true, cx)),
            )
            .into_any_element();
        }

        let can_connect = !self.wifi.ssid.read(cx).text().is_empty();
        step_layout(
            hub_illustration(theme::primary(), false),
            "Which Wi-Fi should your Hub use?",
            "The Hub only uses 2.4 GHz Wi-Fi. If your router has a separate 2.4 GHz network, \
             pick that one.",
            self.wifi_form(window, cx),
            footer(
                back(cx),
                primary_button("connect", "Connect", can_connect, cx, |this, window, cx| {
                    this.connect(window, cx)
                }),
            ),
        )
        .into_any_element()
    }

    fn wifi_form(&self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut form = div().flex().flex_col().gap_3();
        if let Attempt::Failed { title, detail } = &self.wifi.attempt {
            form = form.child(problem_card(title.clone(), detail.clone()));
        }
        form = form
            .child(field_label("Network name"))
            .child(self.wifi.ssid.clone());
        if !self.wifi.open_network {
            let shown = self.wifi.show_password;
            form = form.child(field_label("Password")).child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().child(self.wifi.password.clone()))
                    .child(secondary_button(
                        "show-password",
                        if shown { "Hide" } else { "Show" },
                        cx,
                        |this, _, cx| {
                            this.wifi.show_password = !this.wifi.show_password;
                            let masked = !this.wifi.show_password;
                            this.wifi
                                .password
                                .update(cx, |field, cx| field.set_masked(masked, cx));
                            cx.notify();
                        },
                    )),
            );
        }
        form = form.child(switch(
            "open-network",
            "This network has no password",
            self.wifi.open_network,
            cx,
            |this, cx| {
                this.wifi.open_network = !this.wifi.open_network;
                cx.notify();
            },
        ));
        if let Some(problem) = &self.wifi.form_error {
            form = form.child(
                div()
                    .text_size(px(13.0))
                    .text_color(theme::error())
                    .child(problem.clone()),
            );
        }
        form
    }

    fn install_placeholder(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, line) = match self.found().map(|s| &s.system) {
            Some(System::HarmonyNg) => (
                "This Hub already runs Harmony-NG",
                "Updating it from here is coming. For now its web UI does updates.",
            ),
            _ => (
                "Next: install Harmony-NG",
                "The install screen is being built now. Until then the command-line tools do \
                 this step (docs/FIRST_INSTALL_HUB.md).",
            ),
        };
        step_layout(
            hub_illustration(theme::primary(), false),
            title,
            line,
            div(),
            footer(
                Some(
                    secondary_button("back", "Back", cx, |this, window, cx| {
                        this.go_to(WIFI, window, cx)
                    })
                    .into_any_element(),
                ),
                div(),
            ),
        )
    }
}

/// The Hub, drawn: a dark puck with its light, and a ring that pulses while the app waits.
fn hub_illustration(light: Rgba, pulsing: bool) -> impl IntoElement {
    const BOX: f32 = 240.0;
    const PUCK: f32 = 150.0;

    let mut stage = div()
        .relative()
        .flex_none()
        .size(px(BOX))
        .flex()
        .items_center()
        .justify_center();
    if pulsing {
        stage = stage.child(
            div()
                .absolute()
                .rounded_full()
                .border_2()
                .border_color(light)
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
/// changes; nothing sent to the Hub does. The simulated Hub's names are made up already.
fn screenshot_mode() -> bool {
    std::env::var_os("HNG_SCREENSHOT").is_some_and(|v| v == "1")
        && Backend::from_env() == Backend::Usb
}

/// A network's name as drawn.
fn shown_network(name: &str) -> String {
    if screenshot_mode() {
        "MyHomeWiFi".to_owned()
    } else {
        name.to_owned()
    }
}

/// An error message from `hng-core` as a sentence: a capital first, a full stop last.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let mut out: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => return String::new(),
    };
    if !out.ends_with('.') {
        out.push('.');
    }
    out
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
                Some(name) => shown_network(name),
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
    details_card(rows)
}

/// Label and value rows on a card.
fn details_card(rows: Vec<(&'static str, String)>) -> impl IntoElement {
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

/// Something went wrong: a title and what to do.
fn problem_card(title: String, detail: String) -> impl IntoElement {
    div()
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
                .child(title),
        )
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .child(detail),
        )
}

fn field_label(text: &'static str) -> impl IntoElement {
    div()
        .text_size(px(13.0))
        .text_color(theme::text_variant())
        .mb(px(-4.0))
        .child(text)
}

/// A pill with a dot: state as text and colour, never colour alone.
fn status_chip(colour: Rgba, label: &str, pulsing: bool) -> impl IntoElement {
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

/// An on/off switch with its label; the whole row toggles it.
fn switch(
    id: &'static str,
    label: &'static str,
    on: bool,
    cx: &mut Context<Setup>,
    on_toggle: impl Fn(&mut Setup, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .focusable()
        .tab_stop(true)
        .flex()
        .items_center()
        .gap_3()
        .py(px(8.0))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_toggle(this, cx)))
        .child(
            div()
                .flex_none()
                .w(px(40.0))
                .h(px(24.0))
                .p(px(3.0))
                .rounded_full()
                .flex()
                .when(on, |track| track.justify_end())
                .bg(if on {
                    theme::primary()
                } else {
                    theme::key_raised()
                })
                .child(div().size(px(18.0)).rounded_full().bg(if on {
                    theme::on_primary()
                } else {
                    theme::text_variant()
                })),
        )
        .child(label)
}

fn primary_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Window, &mut Context<Setup>) + 'static,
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
            .on_click(cx.listener(move |this, _, window, cx| on_press(this, window, cx)))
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
    on_press: impl Fn(&mut Setup, &mut Window, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .flex_none()
        .px(px(24.0))
        .py(px(12.0))
        .rounded_full()
        .bg(theme::key_raised())
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| style.bg(theme::primary_container()))
        .on_click(cx.listener(move |this, _, window, cx| on_press(this, window, cx)))
        .child(label)
}

fn main() {
    application().run(|cx: &mut App| {
        text_field::bind_keys(cx);
        cx.bind_keys([
            // Enter in a text field sends the form; on a focused button it presses the button
            KeyBinding::new("enter", Submit, Some("TextField")),
            KeyBinding::new("tab", FocusNext, None),
            KeyBinding::new("shift-tab", FocusPrevious, None),
        ]);
        let bounds = Bounds::centered(None, size(px(920.0), px(660.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Harmony-NG Setup".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Setup::new(window, cx)),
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
