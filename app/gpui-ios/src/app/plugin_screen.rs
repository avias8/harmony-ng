//! The plugin library screen, from the account sheet: the plugins the Hub can have, to install,
//! update or remove, none of them needed; after the Matter bridge, how to pair it. The steps and
//! words are the desktop setup app's (`app/desktop/src/plugins.rs`), which moves in step with
//! this one.
//!
//! The phone already holds a token for a Hub with sign-in on, so it goes straight to the list. A
//! Hub with sign-in off is offered to turn it on, with an admin account made here; the phone then
//! signs in as usual and keeps a token. The passwords are emptied once they have done their work.

use gpui::{
    ClickEvent, Context, Div, Entity, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    Task, TextContentType, div, prelude::*, px,
};

use super::{HngApp, Screen};
use crate::hub::{self, HubError, StoredLogin};
use crate::plugins::{self, Entry, OnHub, Pairing, PluginError, State, Stop};
use crate::problems::Problem;
use crate::store;
use crate::text_input::TextInput;
use crate::theme::{self, size};
use crate::ui::{self, Tone};

/// What runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Busy {
    Looking,
    SigningIn,
    Installing(String),
    Removing(String),
}

/// What the last install did, for the last step.
#[derive(Debug, Clone)]
pub struct Done {
    pub name: String,
    pub version: String,
    pub updated: bool,
    pub pairing: Option<Pairing>,
}

pub struct Plugins {
    username: Entity<TextInput>,
    password: Entity<TextInput>,
    confirm: Entity<TextInput>,
    /// The Hub's sign-in is off: the turn-on form comes first.
    sign_in_off: bool,
    on_hub: Option<OnHub>,
    entries: Vec<Entry>,
    busy: Option<Busy>,
    problem: Option<Stop>,
    /// The kept problem behind it, for Copy.
    kept: Option<Problem>,
    /// A line on what the last action did ("… was removed").
    notice: Option<String>,
    done: Option<Done>,
    work: Option<Task<()>>,
}

impl Plugins {
    pub fn new(cx: &mut Context<HngApp>) -> Self {
        Plugins {
            username: cx.new(|cx| TextInput::new("User name", TextContentType::Username, cx)),
            password: cx.new(|cx| TextInput::new("Password", TextContentType::NewPassword, cx)),
            confirm: cx
                .new(|cx| TextInput::new("Password again", TextContentType::NewPassword, cx)),
            sign_in_off: false,
            on_hub: None,
            entries: Vec::new(),
            busy: None,
            problem: None,
            kept: None,
            notice: None,
            done: None,
            work: None,
        }
    }
}

/// What the background work gives back.
type Lists = (OnHub, Vec<Entry>);

impl HngApp {
    pub(super) fn open_plugins(&mut self, cx: &mut Context<Self>) {
        self.leave_remote();
        self.screen = Screen::Plugins;
        self.look_for_plugins(cx);
    }

    /// Back to the remote, which follows the Hub again.
    fn close_plugins(&mut self, cx: &mut Context<Self>) {
        let p = &mut self.plugins;
        p.work = None;
        p.busy = None;
        p.problem = None;
        p.notice = None;
        p.done = None;
        self.show_remote(cx);
    }

    /// Looks at the Hub: its sign-in, then its lists.
    fn look_for_plugins(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        let p = &mut self.plugins;
        p.busy = Some(Busy::Looking);
        p.problem = None;
        p.notice = None;
        p.done = None;
        p.entries.clear();
        p.on_hub = None;
        cx.notify();
        let task = cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    let on = plugins::sign_in_on(&hub)?;
                    let lists = plugins::lists(&hub)?;
                    Ok::<_, PluginError>((on, lists))
                })
                .await;
            this.update(cx, |this, cx| {
                this.plugins.busy = None;
                match found {
                    Ok((on, (on_hub, entries))) => {
                        let p = &mut this.plugins;
                        p.sign_in_off = !on;
                        p.on_hub = Some(on_hub);
                        p.entries = entries;
                    }
                    Err(e) => this.plugin_stop(stop_with_request(
                        &e,
                        "list its plugins",
                        "GET /api/plugins",
                    )),
                }
                cx.notify();
            })
            .ok();
        });
        self.plugins.work = Some(task);
    }

    /// Keeps a problem for Copy and shows it on the screen.
    fn plugin_stop(&mut self, (stop, request): (Stop, String)) {
        let kept = self
            .problems
            .record(format!("{}: {}", stop.title, stop.detail), request);
        self.plugins.kept = Some(kept);
        self.plugins.problem = Some(stop);
    }

    /// Turns the Hub's sign-in on with the account typed here, then signs in with it.
    fn plugins_turn_on(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        let p = &mut self.plugins;
        if p.busy.is_some() {
            return;
        }
        let username = p.username.read(cx).text().trim().to_string();
        let password = p.password.read(cx).text();
        let confirm = p.confirm.read(cx).text();
        if let Some(stop) = plugins::check_turn_on(&username, &password, &confirm) {
            self.plugin_stop((stop, "Turn on sign-in: the form, nothing sent".into()));
            cx.notify();
            return;
        }
        p.problem = None;
        p.busy = Some(Busy::SigningIn);
        cx.notify();
        let name = hub::token_name(&store::device_name(), &store::today());
        let task = cx.spawn(async move |this, cx| {
            let attempt = hub.clone();
            let result = cx
                .background_spawn(async move {
                    plugins::turn_on_sign_in(&attempt, &username, &password).map_err(|e| {
                        stop_with_request(
                            &PluginError::from(e),
                            "turn its sign-in on",
                            "POST /api/system-action",
                        )
                    })?;
                    let login =
                        attempt
                            .sign_in(&username, &password, &name)
                            .map_err(|e| match e {
                                HubError::Unauthorized => {
                                    (plugins::wrong_password(), "POST /api/auth/token 401".into())
                                }
                                e => stop_with_request(
                                    &PluginError::from(e),
                                    "sign you in",
                                    "POST /api/auth/token",
                                ),
                            })?;
                    let signed = attempt.with_token(login.as_ref().map(|l| l.token.clone()));
                    let lists = plugins::lists(&signed).map_err(|e| {
                        stop_with_request(&e, "list its plugins", "GET /api/plugins")
                    })?;
                    Ok::<(Option<StoredLogin>, Lists), (Stop, String)>((login, lists))
                })
                .await;
            this.update(cx, |this, cx| {
                this.plugins.busy = None;
                match result {
                    Ok((login, (on_hub, entries))) => {
                        // the passwords have done their work: they leave the screen and memory
                        let p = &mut this.plugins;
                        p.password.update(cx, |f, cx| f.set_text("", cx));
                        p.confirm.update(cx, |f, cx| f.set_text("", cx));
                        p.sign_in_off = false;
                        p.on_hub = Some(on_hub);
                        p.entries = entries;
                        if let Some(login) = &login
                            && let Err(e) = store::save_login(&hub.origin, login)
                        {
                            log::warn!("could not keep the token: {e}");
                        }
                        this.hub = Some(hub.with_token(login.as_ref().map(|l| l.token.clone())));
                        this.login = login;
                    }
                    Err(stop) => this.plugin_stop(stop),
                }
                cx.notify();
            })
            .ok();
        });
        self.plugins.work = Some(task);
    }

    fn plugin_install(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        let p = &mut self.plugins;
        let Some(entry) = p.entries.get(index).cloned() else {
            return;
        };
        let Some(offer) = entry.offer.clone() else {
            return;
        };
        if p.busy.is_some() {
            return;
        }
        p.notice = None;
        if let Err(no_room) = plugins::fits(&offer, p.on_hub.as_ref().and_then(|h| h.storage)) {
            let stop = plugins::no_room(&offer.name, no_room);
            self.plugin_stop((
                stop,
                format!("{} {}: {no_room:?}, nothing sent", offer.id, offer.version),
            ));
            cx.notify();
            return;
        }
        let updated = matches!(entry.state(), State::UpdateAvailable { .. });
        p.problem = None;
        p.busy = Some(Busy::Installing(offer.id.clone()));
        cx.notify();
        let task = cx.spawn(async move |this, cx| {
            let chosen = offer.clone();
            let result = cx
                .background_spawn(async move {
                    plugins::install(&hub, &chosen).map_err(|e| {
                        stop_with_request(
                            &e,
                            "install it",
                            &format!("POST /api/plugins/install {}", chosen.download_url),
                        )
                    })?;
                    plugins::lists(&hub)
                        .map_err(|e| stop_with_request(&e, "list its plugins", "GET /api/plugins"))
                })
                .await;
            this.update(cx, |this, cx| {
                this.plugins.busy = None;
                match result {
                    Ok((on_hub, entries)) => {
                        let p = &mut this.plugins;
                        p.on_hub = Some(on_hub);
                        p.entries = entries;
                        p.done = Some(Done {
                            name: offer.name.clone(),
                            version: offer.version.clone(),
                            updated,
                            pairing: offer.pairing,
                        });
                    }
                    Err(stop) => this.plugin_stop(stop),
                }
                cx.notify();
            })
            .ok();
        });
        self.plugins.work = Some(task);
    }

    fn plugin_remove(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        let p = &mut self.plugins;
        let Some(entry) = p.entries.get(index).cloned() else {
            return;
        };
        if p.busy.is_some() {
            return;
        }
        let id = entry.id().to_owned();
        let name = entry.name().to_owned();
        p.problem = None;
        p.notice = None;
        p.busy = Some(Busy::Removing(id.clone()));
        cx.notify();
        let task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    plugins::remove(&hub, &id).map_err(|e| {
                        stop_with_request(
                            &e,
                            "remove it",
                            &format!("POST /api/plugins/uninstall {id}"),
                        )
                    })?;
                    plugins::lists(&hub)
                        .map_err(|e| stop_with_request(&e, "list its plugins", "GET /api/plugins"))
                })
                .await;
            this.update(cx, |this, cx| {
                this.plugins.busy = None;
                match result {
                    Ok((on_hub, entries)) => {
                        let p = &mut this.plugins;
                        p.on_hub = Some(on_hub);
                        p.entries = entries;
                        p.notice = Some(plugins::removed(&name));
                    }
                    Err(stop) => this.plugin_stop(stop),
                }
                cx.notify();
            })
            .ok();
        });
        self.plugins.work = Some(task);
    }

    // ---- Views ------------------------------------------------------------------------------

    pub(super) fn plugins_view(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = &self.plugins;
        if p.busy == Some(Busy::Looking) {
            return heading(
                "Add plugins to your Hub?",
                format!("Looking at {}…", self.hub_name),
            )
            .into_any_element();
        }
        if p.done.is_some() {
            return self.plugins_done(cx).into_any_element();
        }
        if p.sign_in_off {
            return self.plugins_turn_on_view(cx).into_any_element();
        }
        self.plugins_list(cx).into_any_element()
    }

    fn plugins_list(&mut self, cx: &mut Context<Self>) -> Div {
        let p = &self.plugins;
        let busy = p.busy.clone();
        let mut body = heading(
            "Add plugins to your Hub?",
            "Plugins add to what the Hub does; none is needed. The Hub downloads each one itself \
             and checks it against its published checksum before it installs it.",
        );
        if let Some(storage) = p.on_hub.as_ref().and_then(|h| h.storage) {
            body = body.child(details(vec![
                ("Hub", self.hub_name.to_string()),
                ("Free for plugins", plugins::shown_size(storage.free_bytes)),
            ]));
        }
        if let Some(stop) = p.problem.clone() {
            body = body.child(self.stop_card(stop, cx));
            if matches!(self.plugins.problem.as_ref(), Some(s) if s.title == "Signed out") {
                body = body.child(
                    ui::button("plugins-sign-in", "Sign in", Tone::Filled)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.show_sign_in(cx))),
                );
            } else if self.plugins.on_hub.is_none() {
                body = body.child(
                    ui::button("plugins-retry", "Try again", Tone::Tonal).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.look_for_plugins(cx)),
                    ),
                );
            }
        }
        let p = &self.plugins;
        if let Some(notice) = &p.notice {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(ui::dot(theme::live()))
                    .child(div().flex_1().min_w_0().child(ui::subtitle(notice.clone()))),
            );
        }
        if p.on_hub.is_some() && p.entries.is_empty() {
            body = body.child(
                card()
                    .child(row_title("No plugins to show"))
                    .child(ui::subtitle(
                        "The Hub lists none, and its repositories did not answer.",
                    )),
            );
        }
        let entries = p.entries.clone();
        for (i, entry) in entries.iter().enumerate() {
            body = body.child(plugin_row(i, entry, busy.as_ref(), cx));
        }
        body.child(
            ui::button("plugins-done", "Done", Tone::Filled)
                .mt_2()
                .when(busy.is_some(), |b| b.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if this.plugins.busy.is_none() {
                        this.close_plugins(cx)
                    }
                })),
        )
    }

    fn plugins_turn_on_view(&mut self, cx: &mut Context<Self>) -> Div {
        let p = &self.plugins;
        let busy = p.busy.is_some();
        let mut body = heading(
            "Turn on the Hub's sign-in",
            format!(
                "The Hub at {} has no admin account yet. Keep the password somewhere safe.",
                self.hub_name
            ),
        )
        .child(
            card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(ui::dot(theme::warning()))
                        .child(row_title("Sign-in is off on this Hub")),
                )
                .child(ui::subtitle(
                    "Anyone on your network can change it, and a plugin runs with full rights on \
                     it, so the Hub installs plugins only with sign-in on. Make its admin account \
                     here: the web UI asks for it from then on.",
                )),
        )
        .child(p.username.clone())
        .child(p.password.clone())
        .child(p.confirm.clone());
        if busy {
            body = body.child(ui::subtitle("Turning sign-in on…"));
        } else if let Some(stop) = p.problem.clone() {
            body = body.child(self.stop_card(stop, cx));
        }
        body.child(
            ui::button(
                "plugins-turn-on",
                if busy {
                    "Turning sign-in on…"
                } else {
                    "Turn on sign-in"
                },
                Tone::Filled,
            )
            .mt_2()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.plugins_turn_on(cx))),
        )
        .child(
            ui::button("plugins-back", "Back", Tone::Tonal).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    if this.plugins.busy.is_none() {
                        this.close_plugins(cx)
                    }
                },
            )),
        )
    }

    /// After an install: what it was, and for the Matter bridge, how to pair it.
    fn plugins_done(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(done) = self.plugins.done.clone() else {
            return div();
        };
        let (question, help) = match (done.pairing, done.updated) {
            (Some(Pairing::Matter), true) => (
                "The Matter bridge is updated",
                "It kept its pairings: Apple Home and Google Home find it again by themselves \
                 within a minute.",
            ),
            (Some(Pairing::Matter), false) => (
                "Pair the Matter bridge",
                "It runs on the Hub now. Add it in Apple Home or Google Home once: its activities \
                 show as switches and the remote's keys as buttons.",
            ),
            (None, true) => (
                "The plugin is updated",
                "It runs on the Hub now. Its settings are on the web UI's Plugins page.",
            ),
            (None, false) => (
                "The plugin is installed",
                "It runs on the Hub now. Its settings are on the web UI's Plugins page.",
            ),
        };
        let mut body = heading(question, help).child(details(vec![
            ("Plugin", done.name.clone()),
            ("Version", done.version.clone()),
            ("Hub", self.hub_name.to_string()),
        ]));
        if done.pairing == Some(Pairing::Matter) {
            body = body.child(matter_steps());
        }
        body.child(
            ui::button("plugins-finish", "Done", Tone::Filled)
                .mt_2()
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_plugins(cx))),
        )
        .child(
            ui::button("more-plugins", "More plugins", Tone::Tonal).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.plugins.done = None;
                    cx.notify();
                },
            )),
        )
    }

    /// A problem: its title, what to do, and Copy for the problem kept with it.
    fn stop_card(&self, stop: Stop, cx: &mut Context<Self>) -> Div {
        card()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .text_size(px(size::BODY))
                    .text_color(theme::error())
                    .child(ui::icon("alert", 18., theme::error()))
                    .child(div().flex_1().min_w_0().child(stop.title)),
            )
            .child(ui::subtitle(stop.detail))
            .when_some(self.plugins.kept.clone(), |d, problem| {
                d.child(
                    div().flex().justify_end().child(
                        super::copy_chip("copy-plugin-problem")
                            .child("Copy")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.copy_problem(&problem, cx)
                            })),
                    ),
                )
            })
    }
}

/// The stop for an error, and the request it came from for the copied problem.
fn stop_with_request(error: &PluginError, doing: &str, request: &str) -> (Stop, String) {
    (
        plugins::stop_for(error, doing),
        format!("{request}\n{error:?}"),
    )
}

fn heading(title: impl Into<SharedString>, help: impl Into<SharedString>) -> Div {
    div().flex().flex_col().gap_3().child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pb_2()
            .child(ui::screen_title(title))
            .child(ui::subtitle(help)),
    )
}

fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded(px(20.))
        .bg(theme::card())
}

fn row_title(text: impl Into<SharedString>) -> Div {
    div()
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(size::ROW))
        .child(text.into())
}

/// Label and value pairs, as the desktop app's details card.
fn details(rows: Vec<(&'static str, String)>) -> Div {
    let mut list = card().gap_1();
    for (label, value) in rows {
        list = list.child(
            div()
                .flex()
                .justify_between()
                .gap_3()
                .text_size(px(size::BODY))
                .child(div().text_color(theme::muted()).child(label))
                .child(div().flex_1().min_w_0().text_right().child(value)),
        );
    }
    list
}

/// One plugin: its name, version and state, what it does, and its buttons.
fn plugin_row(index: usize, entry: &Entry, busy: Option<&Busy>, cx: &mut Context<HngApp>) -> Div {
    let incompatible = hng_plugins::text::incompatible(entry);
    let this_one = busy.and_then(|b| match b {
        Busy::Installing(id) | Busy::Removing(id) if id == entry.id() => Some(b.clone()),
        _ => None,
    });
    let free_hand = busy.is_none();
    let mut row = card().child(row_title(entry.name().to_owned())).child(
        div()
            .text_size(px(size::CAPTION))
            .text_color(theme::muted())
            .child(hng_plugins::text::row_line(entry)),
    );
    if !entry.description().is_empty() {
        row = row.child(
            div()
                .text_size(px(size::BODY))
                .child(entry.description().to_owned()),
        );
    }
    if let Some(why) = incompatible.clone() {
        row = row.child(
            div()
                .text_size(px(size::BODY))
                .text_color(theme::error())
                .child(why),
        );
    }
    if let Some(running) = this_one {
        row = row.child(ui::subtitle(match running {
            Busy::Installing(_) => "The Hub downloads and installs it (up to two minutes)…",
            _ => "Removing…",
        }));
    }
    let mut buttons = div().flex().gap_2().pt_1();
    if let Some(label) = hng_plugins::text::install_button(entry) {
        let enabled = free_hand && incompatible.is_none();
        buttons = buttons.child(
            ui::button(("plugin-install", index), label, Tone::Filled)
                .h(px(40.))
                .when(!enabled, |b| b.opacity(0.4))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if enabled {
                        this.plugin_install(index, cx)
                    }
                })),
        );
    }
    if entry.installed.is_some() {
        row = row.child(ui::subtitle(hng_plugins::text::REMOVE_WARNING));
        buttons = buttons.child(
            ui::button(("plugin-remove", index), "Remove", Tone::Tonal)
                .h(px(40.))
                .when(!free_hand, |b| b.opacity(0.4))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if free_hand {
                        this.plugin_remove(index, cx)
                    }
                })),
        );
    }
    row.child(buttons)
}

/// How to add the Matter bridge in Apple Home and Google Home. The desktop app shows the code
/// when it can read the bridge's log over SSH; the phone has no SSH, so step 2 says where it is.
fn matter_steps() -> Div {
    let step = |n: &'static str, words: &'static str| {
        div()
            .flex()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .size(px(24.))
                    .rounded_full()
                    .bg(theme::accent_container())
                    .text_color(theme::on_accent_container())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(size::CAPTION))
                    .font_weight(FontWeight::MEDIUM)
                    .child(n),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(size::BODY))
                    .child(words),
            )
    };
    card()
        .gap_3()
        .child(step("1", MATTER_STEP_1))
        .child(step("2", MATTER_STEP_2))
        .child(step("3", MATTER_STEP_3))
}

pub const MATTER_STEP_1: &str = "Apple Home: + › Add Accessory › More options, and choose the \
    Matter bridge. Google Home: Devices › Add › Matter-enabled device.";
pub const MATTER_STEP_2: &str = "When it asks for the setup code: the bridge writes it in its \
    log on the Hub when it starts, the line \"Manual pairing code\" of \
    /tmp/plugins/harmony-matter.log. This phone cannot read it: the Harmony-NG setup app on the \
    computer that installed the Hub shows it.";
pub const MATTER_STEP_3: &str = "The bridge accepts a new pairing for 15 minutes after it \
    starts. If that time has passed, restart it from the web UI's Plugins page and try again.";
