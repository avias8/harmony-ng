//! The plugin library: which Hub, sign in, then the plugins it can have (`hng_core::hub::plugins`):
//! install, update or remove each, none of them needed. After the Matter bridge is installed the
//! last step says how to pair it with Apple Home or Google Home.
//!
//! The Hub installs plugins only with its sign-in on (a plugin runs as root), so a Hub with it
//! off is offered to turn it on, with an admin account made here. The session token stays in
//! memory; the password fields are emptied once they have done their work.
//!
//! The work runs off the UI thread. The simulated Hub (`HNG_SIMULATE=1`) keeps its plugins in
//! memory, for trying the screens.

use std::sync::Mutex as StdMutex;

use hng_core::hub::plugins::{
    self, Auth, Entry, Offer, OnHub, Pairing, PluginError, Session, State,
};
use hng_core::net::Host;

use super::*;
use crate::flows::{FINISHED, HUB, WORK};
use crate::install::Stop;

/// The steps of the plugin library.
pub const PLUGIN_STEPS: [&str; 3] = ["Hub", "Plugins", "Done"];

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
pub struct Installed {
    pub name: String,
    pub version: String,
    pub updated: bool,
    pub pairing: Option<Pairing>,
    /// The Matter pairing code, when the bridge printed one and this computer could read it.
    pub code: Option<String>,
}

pub struct PluginStep {
    pub username: Entity<TextField>,
    pub password: Entity<TextField>,
    pub confirm: Entity<TextField>,
    pub host: Option<Host>,
    pub auth: Option<Auth>,
    pub session: Option<Session>,
    pub on_hub: Option<OnHub>,
    pub entries: Vec<Entry>,
    pub busy: Option<Busy>,
    pub problem: Option<Stop>,
    /// A line on what the last action did ("Removed ...").
    pub notice: Option<String>,
    pub installed: Option<Installed>,
    /// Opened from the end of the install: "Finish" instead of "Back".
    pub after_install: bool,
}

impl PluginStep {
    pub fn new(cx: &mut Context<Setup>) -> Self {
        Self {
            username: cx.new(|cx| TextField::new("User name", "For example admin", cx)),
            password: cx.new(|cx| TextField::new("Password", "Its password", cx).password()),
            confirm: cx.new(|cx| TextField::new("Password again", "The same", cx).password()),
            host: None,
            auth: None,
            session: None,
            on_hub: None,
            entries: Vec::new(),
            busy: None,
            problem: None,
            notice: None,
            installed: None,
            after_install: false,
        }
    }

    /// Signed in, or the Hub's sign-in is off and nothing more can be done before it is on.
    fn signed_in(&self) -> bool {
        self.session.as_ref().is_some_and(Session::signed_in)
    }

    fn free_bytes(&self) -> Option<u64> {
        self.on_hub.as_ref()?.storage.map(|s| s.free_bytes)
    }
}

/// Sizes as people read them: "1.8 MB", "640 KB".
pub fn shown_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

/// What the screens say about a request that failed.
fn stop_for(error: &PluginError, doing: &str) -> Stop {
    match error {
        PluginError::Net(e) => Stop::new(
            "The Hub did not answer",
            format!(
                "{}. Check that it is on and on this network, then try again.",
                sentence(&e.to_string()).trim_end_matches('.')
            ),
        ),
        PluginError::SignInOff => Stop::new(
            "The Hub's sign-in is off",
            "It installs plugins only with sign-in on, because a plugin runs with full rights \
             on the Hub. Go back and look at the Hub again to turn it on.",
        ),
        PluginError::SignInNeeded => Stop::new(
            "Signed out",
            "The Hub ended the session (after 24 hours, or a change of accounts). Sign in again.",
        ),
        PluginError::WrongPassword => Stop::new(
            "Wrong user name or password",
            "Use the account of the Hub's web UI, an admin. Letters are case-sensitive.",
        ),
        PluginError::Locked { seconds } => Stop::new(
            "Too many wrong passwords",
            format!(
                "The Hub waits {seconds} seconds before it takes another try from this computer."
            ),
        ),
        PluginError::Refused { message, .. } => {
            Stop::new(format!("The Hub did not {doing}"), sentence(message))
        }
        PluginError::BadAnswer(detail) => Stop::new(
            "The Hub's answer was not understood",
            format!(
                "{} Its Harmony-NG may be older than this app: update it first.",
                sentence(detail)
            ),
        ),
    }
}

/// What the Hub has and can get. The marketplace is optional: a Hub that cannot reach its
/// repositories still has the plugins built into this app.
fn lists(session: &Session) -> Result<(OnHub, Vec<Entry>), Stop> {
    let on_hub = plugins::on_hub(session).map_err(|e| stop_for(&e, "list its plugins"))?;
    let market = plugins::marketplace(session).unwrap_or_default();
    let entries = plugins::library(plugins::built_in(), market, &on_hub);
    Ok((on_hub, entries))
}

/// The look at the Hub: its sign-in, and its lists when sign-in is off (anyone may read them).
type Looked = (Host, Auth, Option<(Session, OnHub, Vec<Entry>)>);

fn look(backend: Backend, address: &str) -> Result<Looked, Stop> {
    let host = install::host_at(address)?;
    if backend == Backend::Simulated {
        std::thread::sleep(Duration::from_millis(600));
        return sim::look(host);
    }
    let auth = plugins::auth(&host).map_err(|e| match e {
        PluginError::Refused { status: 404, .. } => Stop::new(
            "This Hub's Harmony-NG has no plugins",
            "It is older than the plugin support: update it first, from the start screen.",
        ),
        other => stop_for(&other, "answer"),
    })?;
    let read = if auth.auth_enabled {
        None
    } else {
        let session = Session::open(host.clone());
        let (on_hub, entries) = lists(&session)?;
        Some((session, on_hub, entries))
    };
    Ok((host, auth, read))
}

fn sign_in(
    backend: Backend,
    host: Host,
    username: &str,
    password: &str,
    turn_on: bool,
) -> Result<(Session, OnHub, Vec<Entry>), Stop> {
    if backend == Backend::Simulated {
        std::thread::sleep(Duration::from_millis(800));
        return sim::sign_in(host, turn_on);
    }
    let doing = if turn_on {
        "turn its sign-in on"
    } else {
        "sign you in"
    };
    let session = if turn_on {
        plugins::turn_on_sign_in(&host, username, password)
    } else {
        plugins::sign_in(&host, username, password)
    }
    .map_err(|e| stop_for(&e, doing))?;
    let (on_hub, entries) = lists(&session)?;
    Ok((session, on_hub, entries))
}

/// Installs, then reads the lists again; for the Matter bridge, its pairing code when this
/// computer can read the bridge's log over SSH.
fn install_offer(
    backend: Backend,
    session: &Session,
    offer: &Offer,
) -> Result<(OnHub, Vec<Entry>, Option<String>), Stop> {
    if backend == Backend::Simulated {
        std::thread::sleep(Duration::from_secs(3));
        return sim::install(offer);
    }
    plugins::install(session, offer).map_err(|e| stop_for(&e, "install it"))?;
    let (on_hub, entries) = lists(session)?;
    let code = match offer.pairing {
        Some(Pairing::Matter) => matter_code(session.host.as_str()),
        None => None,
    };
    Ok((on_hub, entries, code))
}

/// The bridge prints its code in its first seconds; a few tries.
fn matter_code(address: &str) -> Option<String> {
    let (mut ssh, _) = maintain::connect(address).ok()?;
    for _ in 0..5 {
        if let Ok(out) = hng_core::ssh::Remote::exec(
            &mut ssh,
            plugins::MATTER_CODE_COMMAND,
            b"",
            Duration::from_secs(10),
        ) {
            if let Some(code) = plugins::matter_code(&out.stdout_text()) {
                return Some(code);
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    None
}

fn remove_plugin(
    backend: Backend,
    session: &Session,
    id: &str,
) -> Result<(OnHub, Vec<Entry>), Stop> {
    if backend == Backend::Simulated {
        std::thread::sleep(Duration::from_secs(1));
        return sim::remove(id);
    }
    plugins::remove(session, id).map_err(|e| stop_for(&e, "remove it"))?;
    lists(session)
}

impl Setup {
    /// The library for the Hub at `address`, opened from the end of the install: looks at it at
    /// once.
    pub fn plugins_for(&mut self, address: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.begin(Flow::Plugins, window, cx);
        self.plugins.after_install = true;
        self.maintain
            .address
            .update(cx, |field, cx| field.set_text(address, cx));
        self.look_for_plugins(cx);
    }

    /// Looks at the Hub typed in the Hub step.
    pub fn look_for_plugins(&mut self, cx: &mut Context<Self>) {
        let address = self.maintain.address.read(cx).text().trim().to_owned();
        if address.is_empty() || self.plugins.busy.is_some() {
            return;
        }
        let p = &mut self.plugins;
        p.busy = Some(Busy::Looking);
        p.problem = None;
        p.notice = None;
        p.session = None;
        p.installed = None;
        let backend = self.backend;
        let task = cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { look(backend, &address) })
                .await;
            this.update(cx, |this, cx| {
                let p = &mut this.plugins;
                p.busy = None;
                match found {
                    Ok((host, auth, read)) => {
                        p.host = Some(host);
                        p.auth = Some(auth);
                        match read {
                            Some((session, on_hub, entries)) => {
                                p.session = Some(session);
                                p.on_hub = Some(on_hub);
                                p.entries = entries;
                            }
                            None => {
                                p.on_hub = None;
                                p.entries = Vec::new();
                            }
                        }
                        this.step = WORK;
                    }
                    Err(stop) => p.problem = Some(stop),
                }
                cx.notify();
            })
            .ok();
        });
        self._work = vec![task];
        cx.notify();
    }

    /// Signs in, or turns the sign-in on first; checks the form before anything is sent.
    pub fn plugins_sign_in(&mut self, cx: &mut Context<Self>) {
        let p = &mut self.plugins;
        let (Some(host), Some(auth)) = (p.host.clone(), p.auth.clone()) else {
            return;
        };
        if p.busy.is_some() {
            return;
        }
        let turn_on = !auth.auth_enabled;
        let username = p.username.read(cx).text().trim().to_owned();
        let password = p.password.read(cx).text().to_owned();
        let confirm = p.confirm.read(cx).text().to_owned();
        let problem = if username.is_empty() {
            Some(("Type a user name", "The account's name, such as admin."))
        } else if password.is_empty() {
            Some((
                "Type the password",
                "The sign-in needs the account's password.",
            ))
        } else if turn_on && password.chars().count() < 8 {
            Some((
                "Use a longer password",
                "At least 8 characters: the account can install software on the Hub.",
            ))
        } else if turn_on && password != confirm {
            Some((
                "The two passwords differ",
                "Type the same password in both fields.",
            ))
        } else {
            None
        };
        if let Some((title, detail)) = problem {
            p.problem = Some(Stop::new(title, detail));
            cx.notify();
            return;
        }
        p.problem = None;
        p.busy = Some(Busy::SigningIn);
        let backend = self.backend;
        let task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { sign_in(backend, host, &username, &password, turn_on) })
                .await;
            this.update(cx, |this, cx| {
                let p = &mut this.plugins;
                p.busy = None;
                match result {
                    Ok((session, on_hub, entries)) => {
                        // the passwords have done their work: they leave the screen and memory
                        p.password.update(cx, |f, cx| f.set_text("", cx));
                        p.confirm.update(cx, |f, cx| f.set_text("", cx));
                        if turn_on {
                            if let Some(auth) = &mut p.auth {
                                auth.auth_enabled = true;
                            }
                        }
                        p.session = Some(session);
                        p.on_hub = Some(on_hub);
                        p.entries = entries;
                    }
                    Err(stop) => p.problem = Some(stop),
                }
                cx.notify();
            })
            .ok();
        });
        self._work = vec![task];
        cx.notify();
    }

    fn plugin_install(&mut self, index: usize, cx: &mut Context<Self>) {
        let p = &mut self.plugins;
        let (Some(session), Some(entry)) = (p.session.clone(), p.entries.get(index).cloned())
        else {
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
            p.problem = Some(Stop::new(
                format!("Not enough room on the Hub for {}", offer.name),
                format!(
                    "It needs {} free and the Hub has {}. Remove a plugin you do not use, or the \
                     custom icons you uploaded, then try again. Nothing was changed.",
                    shown_size(no_room.need),
                    shown_size(no_room.free)
                ),
            ));
            cx.notify();
            return;
        }
        let updated = matches!(entry.state(), State::UpdateAvailable { .. });
        p.problem = None;
        p.busy = Some(Busy::Installing(offer.id.clone()));
        let backend = self.backend;
        let task = cx.spawn(async move |this, cx| {
            let chosen = offer.clone();
            let result = cx
                .background_executor()
                .spawn(async move { install_offer(backend, &session, &chosen) })
                .await;
            this.update(cx, |this, cx| {
                let p = &mut this.plugins;
                p.busy = None;
                match result {
                    Ok((on_hub, entries, code)) => {
                        p.on_hub = Some(on_hub);
                        p.entries = entries;
                        p.installed = Some(Installed {
                            name: offer.name.clone(),
                            version: offer.version.clone(),
                            updated,
                            pairing: offer.pairing,
                            code,
                        });
                        this.step = FINISHED;
                    }
                    Err(stop) => p.problem = Some(stop),
                }
                cx.notify();
            })
            .ok();
        });
        self._work = vec![task];
        cx.notify();
    }

    fn plugin_remove(&mut self, index: usize, cx: &mut Context<Self>) {
        let p = &mut self.plugins;
        let (Some(session), Some(entry)) = (p.session.clone(), p.entries.get(index).cloned())
        else {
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
        let backend = self.backend;
        let task = cx.spawn(async move |this, cx| {
            let gone = id.clone();
            let result = cx
                .background_executor()
                .spawn(async move { remove_plugin(backend, &session, &gone) })
                .await;
            this.update(cx, |this, cx| {
                let p = &mut this.plugins;
                p.busy = None;
                match result {
                    Ok((on_hub, entries)) => {
                        p.on_hub = Some(on_hub);
                        p.entries = entries;
                        p.notice = Some(format!(
                            "{name} was removed. Its settings stay on the Hub, for a later install."
                        ));
                    }
                    Err(stop) => p.problem = Some(stop),
                }
                cx.notify();
            })
            .ok();
        });
        self._work = vec![task];
        cx.notify();
    }

    /// The sign-in, or the library.
    pub fn plugins_step(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.plugins;
        let back = |cx: &mut Context<Self>| {
            Some(
                secondary_button("back", "Back", cx, |this, window, cx| {
                    this.step = HUB;
                    this.plugins.problem = None;
                    let field = this.maintain.address.read(cx).focus_handle(cx);
                    window.focus(&field, cx);
                    cx.notify();
                })
                .into_any_element(),
            )
        };
        if !p.signed_in() {
            return self.plugins_sign_in_view(back(cx), cx);
        }
        let busy = p.busy.is_some();
        let mut content = div().flex().flex_col().gap_3();
        if let Some(free) = p.free_bytes() {
            content = content.child(details_card(vec![
                (
                    "Hub",
                    p.host
                        .as_ref()
                        .map(|h| h.as_str().to_owned())
                        .unwrap_or_default(),
                ),
                ("Free for plugins", shown_size(free)),
            ]));
        }
        if let Some(stop) = &p.problem {
            content = content.child(problem_card(stop.title.clone(), stop.detail.clone()));
        }
        if let Some(notice) = &p.notice {
            content = content.child(status_chip(theme::primary(), notice, false));
        }
        if p.entries.is_empty() {
            content = content.child(notice_card(
                theme::text_variant(),
                "No plugins to show",
                "The Hub lists none, and its repositories did not answer.",
            ));
        }
        for (i, entry) in p.entries.iter().enumerate() {
            content = content.child(plugin_row(i, entry, p.busy.as_ref(), cx));
        }
        let finish = if p.after_install { "Finish" } else { "Done" };
        step_layout(
            self.narrow,
            hub_illustration(match &p.busy {
                Some(Busy::Installing(_)) => HubLook::Writing,
                Some(Busy::Removing(_)) => HubLook::Working,
                Some(_) => HubLook::Searching,
                None if p.problem.is_some() => HubLook::Stopped,
                None => HubLook::Live,
            }),
            "Add plugins to your Hub?",
            "Plugins add to what the Hub does; none is needed. The Hub downloads each one itself \
             and checks it against its published checksum before it installs it.",
            content,
            footer(
                back(cx),
                primary_button("plugins-done", finish, !busy, cx, |this, _, cx| {
                    this.go_start(cx)
                }),
            ),
        )
        .into_any_element()
    }

    fn plugins_sign_in_view(&self, back: Option<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.plugins;
        let turn_on = p.auth.as_ref().is_some_and(|a| !a.auth_enabled);
        let busy = p.busy.is_some();
        let mut content = div().flex().flex_col().gap_3();
        if turn_on {
            content = content.child(notice_card(
                theme::warning(),
                "Sign-in is off on this Hub",
                "Anyone on your network can change it, and a plugin runs with full rights on \
                 it, so the Hub installs plugins only with sign-in on. Make its admin account \
                 here: the web UI asks for it from then on.",
            ));
        }
        content = content
            .child(field_label("User name"))
            .child(p.username.clone())
            .child(field_label("Password"))
            .child(p.password.clone());
        if turn_on {
            content = content
                .child(field_label("Password again"))
                .child(p.confirm.clone());
        }
        if busy {
            content = content.child(status_chip(
                theme::primary(),
                if turn_on {
                    "Turning sign-in on…"
                } else {
                    "Signing in…"
                },
                true,
            ));
        } else if let Some(stop) = &p.problem {
            content = content.child(problem_card(stop.title.clone(), stop.detail.clone()));
        }
        let address = p
            .host
            .as_ref()
            .map(|h| h.as_str().to_owned())
            .unwrap_or_default();
        step_layout(
            self.narrow,
            hub_illustration(if busy {
                HubLook::Joining
            } else if p.problem.is_some() {
                HubLook::Stopped
            } else {
                HubLook::Idle
            }),
            if turn_on {
                "Turn on the Hub's sign-in"
            } else {
                "Sign in to your Hub"
            },
            if turn_on {
                format!("The Hub at {address} has no admin account yet. Keep the password somewhere safe.")
            } else {
                format!("The Hub at {address} asks for an admin account: the one of its web UI.")
            },
            content,
            footer(
                back,
                primary_button(
                    "plugins-sign-in",
                    if turn_on { "Turn on sign-in" } else { "Sign in" },
                    !busy,
                    cx,
                    |this, _, cx| this.plugins_sign_in(cx),
                ),
            ),
        )
        .into_any_element()
    }

    /// After an install: what it was, and for the Matter bridge, how to pair it.
    pub fn plugins_done(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &self.plugins;
        let Some(done) = &p.installed else {
            return div().into_any_element();
        };
        let mut content = div().flex().flex_col().gap_4().child(details_card(vec![
            ("Plugin", done.name.clone()),
            ("Version", done.version.clone()),
            (
                "Hub",
                p.host
                    .as_ref()
                    .map(|h| h.as_str().to_owned())
                    .unwrap_or_default(),
            ),
        ]));
        let (question, help) = match done.pairing {
            Some(Pairing::Matter) => {
                content = content.child(matter_steps(done.code.as_deref()));
                (
                    if done.updated {
                        "The Matter bridge is updated"
                    } else {
                        "Pair the Matter bridge"
                    },
                    if done.updated {
                        "It kept its pairings: Apple Home and Google Home find it again by \
                         themselves within a minute."
                    } else {
                        "It runs on the Hub now. Add it in Apple Home or Google Home once: its \
                         activities show as switches and the remote's keys as buttons."
                    },
                )
            }
            None => (
                if done.updated {
                    "The plugin is updated"
                } else {
                    "The plugin is installed"
                },
                "It runs on the Hub now. Its settings are on the web UI's Plugins page.",
            ),
        };
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Live),
            question,
            help,
            content,
            footer(
                Some(
                    secondary_button("more-plugins", "More plugins", cx, |this, _, cx| {
                        this.step = WORK;
                        cx.notify();
                    })
                    .into_any_element(),
                ),
                primary_button(
                    "plugins-finish",
                    if p.after_install { "Finish" } else { "Done" },
                    true,
                    cx,
                    |this, _, cx| this.go_start(cx),
                ),
            ),
        )
        .into_any_element()
    }

    /// `HNG_DEMO` states of the plugin library, with the simulated Hub.
    pub fn open_plugins_demo(&mut self, state: &str, window: &mut Window, cx: &mut Context<Self>) {
        sim::reset(state != "plugins-sign-in-off" && state != "plugins-turn-on-short");
        self.begin(Flow::Plugins, window, cx);
        if state == "plugins-hub" {
            return;
        }
        self.maintain
            .address
            .update(cx, |field, cx| field.set_text("192.168.1.50", cx));
        let host = Host::parse("192.168.1.50").expect("an address");
        let Ok((host, auth, read)) = sim::look(host) else {
            return;
        };
        let p = &mut self.plugins;
        p.host = Some(host.clone());
        p.auth = Some(auth);
        self.step = WORK;
        match state {
            "plugins-sign-in-off" | "plugins-sign-in" => {}
            "plugins-turn-on-short" => {
                p.username.update(cx, |f, cx| f.set_text("admin", cx));
                p.password.update(cx, |f, cx| f.set_text("short", cx));
                p.confirm.update(cx, |f, cx| f.set_text("short", cx));
                self.plugins_sign_in(cx);
            }
            _ => {
                let _ = read;
                let Ok((session, on_hub, entries)) = sim::sign_in(host, false) else {
                    return;
                };
                p.session = Some(session);
                p.on_hub = Some(on_hub);
                p.entries = entries;
                match state {
                    "plugins-installing" => {
                        p.busy = Some(Busy::Installing("harmony-matter".into()))
                    }
                    "plugins-no-room" => {
                        sim::fill_flash();
                        let (on_hub, entries) = sim::lists();
                        p.on_hub = Some(on_hub);
                        p.entries = entries;
                        self.plugin_install(0, cx);
                    }
                    "plugins-installed" => {
                        let offer = plugins::built_in().remove(0);
                        if let Ok((on_hub, entries, code)) = sim::install(&offer) {
                            p.on_hub = Some(on_hub);
                            p.entries = entries;
                            p.installed = Some(Installed {
                                name: offer.name,
                                version: offer.version,
                                updated: false,
                                pairing: offer.pairing,
                                code,
                            });
                            self.step = FINISHED;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// One plugin: its name, version and state, what it does, and its buttons.
fn plugin_row(
    index: usize,
    entry: &Entry,
    busy: Option<&Busy>,
    cx: &mut Context<Setup>,
) -> impl IntoElement {
    let offered = entry.offer.as_ref().map(|o| o.version.clone());
    let state = entry.state();
    let line = match (&state, &offered) {
        (State::Available, Some(v)) => format!("Version {v} · not installed"),
        (State::Current, _) => format!(
            "Installed, version {}",
            entry
                .installed
                .as_ref()
                .map(|i| i.version.as_str())
                .unwrap_or_default()
        ),
        (State::UpdateAvailable { installed }, Some(v)) => {
            format!("Installed, version {installed} · {v} is available")
        }
        (State::InstalledOnly, _) => format!(
            "Installed, version {} · not offered by any catalog",
            entry
                .installed
                .as_ref()
                .map(|i| i.version.as_str())
                .unwrap_or_default()
        ),
        _ => String::new(),
    };
    let incompatible = entry.offer.as_ref().filter(|o| !o.compatible).map(|o| {
        o.incompatible_reason
            .clone()
            .unwrap_or_else(|| "This Hub cannot run it.".to_owned())
    });
    let this_one = busy.and_then(|b| match b {
        Busy::Installing(id) | Busy::Removing(id) if id == entry.id() => Some(b.clone()),
        _ => None,
    });
    let free_hand = busy.is_none();
    let mut buttons = div().flex().gap_2().flex_none();
    let install_label = match state {
        State::Available => Some("Install"),
        State::UpdateAvailable { .. } => Some("Update"),
        _ => None,
    };
    if let Some(label) = install_label {
        buttons = buttons.child(row_button(
            ("plugin-install", index),
            label,
            true,
            free_hand && incompatible.is_none(),
            cx,
            move |this, cx| this.plugin_install(index, cx),
        ));
    }
    if entry.installed.is_some() {
        buttons = buttons.child(row_button(
            ("plugin-remove", index),
            "Remove",
            false,
            free_hand,
            cx,
            move |this, cx| this.plugin_remove(index, cx),
        ));
    }
    let mut text = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .child(entry.name().to_owned()),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(theme::text_variant())
                .child(line),
        );
    if !entry.description().is_empty() {
        text = text.child(
            div()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .child(entry.description().to_owned()),
        );
    }
    if let Some(why) = incompatible {
        text = text.child(
            div()
                .text_size(px(13.0))
                .text_color(theme::error())
                .child(sentence(&why)),
        );
    }
    if let Some(running) = this_one {
        text = text.child(status_chip(
            theme::primary(),
            match running {
                Busy::Installing(_) => "The Hub downloads and installs it (up to two minutes)…",
                _ => "Removing…",
            },
            true,
        ));
    }
    div()
        .flex()
        .items_start()
        .gap_4()
        .p(px(16.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::card())
        .child(text)
        .child(buttons)
}

/// A button on a plugin's row.
fn row_button(
    id: (&'static str, usize),
    label: &'static str,
    primary: bool,
    enabled: bool,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    let button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .px(px(18.0))
        .py(px(8.0))
        .rounded_full()
        .text_size(px(14.0))
        .font_weight(FontWeight::MEDIUM)
        .child(label);
    if !enabled {
        return button
            .bg(theme::key_raised())
            .text_color(theme::text_variant());
    }
    let button = button
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_press(this, cx)));
    if primary {
        button
            .bg(theme::primary())
            .text_color(theme::on_primary())
            .hover(|style| style.opacity(0.9))
    } else {
        button
            .bg(theme::key_raised())
            .hover(|style| style.bg(theme::primary_container()))
    }
}

/// How to add the Matter bridge in Apple Home and Google Home.
fn matter_steps(code: Option<&str>) -> impl IntoElement {
    let step = |n: &'static str, words: String| {
        div()
            .flex()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .size(px(24.0))
                    .rounded_full()
                    .bg(theme::primary_container())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .child(n),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .line_height(px(22.0))
                    .child(words),
            )
    };
    let mut card = div()
        .flex()
        .flex_col()
        .gap_3()
        .p(px(16.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::key())
        .child(step(
            "1",
            "Apple Home: + › Add Accessory › More options, and choose the Matter bridge. Google \
             Home: Devices › Add › Matter-enabled device."
                .to_owned(),
        ))
        .child(step(
            "2",
            match code {
                Some(_) => "When it asks for the setup code, type this one:".to_owned(),
                None => "When it asks for the setup code: the bridge writes it in its log on the \
                         Hub when it starts, the line \"Manual pairing code\" of \
                         /tmp/plugins/harmony-matter.log. This computer could not read it (it \
                         needs the Hub's SSH key, which the install leaves here)."
                    .to_owned(),
            },
        ));
    if let Some(code) = code {
        card = card.child(
            div()
                .ml(px(36.0))
                .self_start()
                .px(px(16.0))
                .py(px(10.0))
                .rounded(px(theme::RADIUS_SMALL_CARD))
                .bg(theme::card())
                .font_family(MONOSPACE)
                .text_size(px(22.0))
                .child(code.to_owned()),
        );
    }
    card.child(step(
        "3",
        "The bridge accepts a new pairing for 15 minutes after it starts. If that time has \
         passed, restart it from the web UI's Plugins page and try again."
            .to_owned(),
    ))
}

/// The simulated Hub's plugins, in memory.
mod sim {
    use super::*;

    struct SimHub {
        auth_enabled: bool,
        installed: Vec<plugins::Installed>,
        free: u64,
    }

    static HUB: StdMutex<SimHub> = StdMutex::new(SimHub {
        auth_enabled: true,
        installed: Vec::new(),
        free: 3_400_000,
    });

    fn hub() -> std::sync::MutexGuard<'static, SimHub> {
        HUB.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn reset(auth_enabled: bool) {
        let mut h = hub();
        h.auth_enabled = auth_enabled;
        h.installed = vec![plugins::Installed {
            id: "hello-plugin".to_owned(),
            name: "Hello plugin".to_owned(),
            version: "1.0.0".to_owned(),
            description: Some("An example that answers a test command.".to_owned()),
            enabled: true,
            running: true,
            compatible: true,
        }];
        h.free = 3_400_000;
    }

    pub fn fill_flash() {
        hub().free = 1_900_000;
    }

    fn market() -> Vec<Offer> {
        vec![Offer {
            id: "hello-plugin".to_owned(),
            name: "Hello plugin".to_owned(),
            version: "1.1.0".to_owned(),
            description: "An example that answers a test command.".to_owned(),
            download_url: "https://example.invalid/hello-plugin.tar.gz".to_owned(),
            sha256: "0".repeat(64),
            compatible: true,
            incompatible_reason: None,
            unpacked_bytes: Some(40_000),
            pairing: None,
            source: plugins::Source::Hub,
        }]
    }

    pub fn lists() -> (OnHub, Vec<Entry>) {
        let h = hub();
        let on_hub = OnHub {
            plugins: h.installed.clone(),
            storage: Some(plugins::Storage {
                free_bytes: h.free,
                total_bytes: 8_000_000,
            }),
        };
        let entries = plugins::library(plugins::built_in(), market(), &on_hub);
        (on_hub, entries)
    }

    pub fn look(host: Host) -> Result<Looked, Stop> {
        let enabled = hub().auth_enabled;
        let auth = Auth {
            auth_enabled: enabled,
            authenticated: !enabled,
            username: None,
            role: None,
        };
        let read = (!enabled).then(|| {
            let (on_hub, entries) = lists();
            (Session::open(host.clone()), on_hub, entries)
        });
        Ok((host, auth, read))
    }

    pub fn sign_in(host: Host, turn_on: bool) -> Result<(Session, OnHub, Vec<Entry>), Stop> {
        if turn_on {
            hub().auth_enabled = true;
        }
        let session = sim_session(host);
        let (on_hub, entries) = lists();
        Ok((session, on_hub, entries))
    }

    /// A signed-in session for the simulated Hub: never sent anywhere.
    fn sim_session(host: Host) -> Session {
        Session::simulated(host)
    }

    pub fn install(offer: &Offer) -> Result<(OnHub, Vec<Entry>, Option<String>), Stop> {
        {
            let mut h = hub();
            h.installed.retain(|p| p.id != offer.id);
            h.installed.push(plugins::Installed {
                id: offer.id.clone(),
                name: offer.name.clone(),
                version: offer.version.clone(),
                description: Some(offer.description.clone()),
                enabled: true,
                running: true,
                compatible: true,
            });
            h.free = h.free.saturating_sub(offer.unpacked_bytes.unwrap_or(0));
        }
        let (on_hub, entries) = lists();
        // a made-up code: the simulated bridge pairs with nothing
        let code = (offer.pairing == Some(Pairing::Matter)).then(|| "0000-000-0000".to_owned());
        Ok((on_hub, entries, code))
    }

    pub fn remove(id: &str) -> Result<(OnHub, Vec<Entry>), Stop> {
        hub().installed.retain(|p| p.id != id);
        Ok(lists())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_people_say_them() {
        assert_eq!(shown_size(1_900_000), "1.8 MB");
        assert_eq!(shown_size(640 * 1024), "640 KB");
        assert_eq!(shown_size(1), "1 KB");
    }

    #[test]
    fn the_simulated_hub_installs_and_removes() {
        sim::reset(true);
        let offer = plugins::built_in().remove(0);
        let (_, entries, code) = sim::install(&offer).unwrap();
        assert_eq!(entries[0].state(), State::Current);
        assert!(code.is_some());
        let (_, entries) = sim::remove(&offer.id).unwrap();
        assert_eq!(entries[0].state(), State::Available);
    }
}
