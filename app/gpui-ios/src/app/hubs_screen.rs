//! The Hubs screen and the Hub page.
//!
//! The Hubs screen is the app's home: the Hubs this phone knows, each with whether it answers and
//! its version, the Hubs found on this Wi-Fi, and a field for an address. A Hub is used by
//! tapping it; its page comes from the ☰ menu or the button beside it.
//!
//! The Hub page is what the setup app does for a Hub on the network (`app/desktop/src/flows.rs`),
//! as far as a phone can: what it runs, its online update (the Hub downloads, checks and installs
//! the release itself, docs/API.md 2), its remotes, its plugins, the sign-in, forgetting it.
//! Installing Harmony-NG and recovering a Hub stay with the setup app: they need the Hub on USB
//! and the backups kept on the computer.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{
    ClickEvent, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled,
    Task, div, prelude::*, px,
};

use super::remotes_screen::{note_card, status_line};
use super::{CONFIRM_WINDOW, HngApp, Screen, row, row_text};
use crate::hub::{Hub, HubError, HubStatus, UpdateStatus};
use crate::store::{self, SavedHub};
use crate::theme::{self, size};
use crate::ui::{self, Tone};

/// What opening a Hub leads to once it lets the phone in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AfterOpen {
    #[default]
    Remote,
    HubPage,
    Remotes,
}

/// What a known Hub answered on the Hubs screen.
#[derive(Debug, Clone, PartialEq)]
enum Look {
    Looking,
    Up {
        version: Option<String>,
        /// The phone holds no working sign-in for it.
        signed_out: bool,
    },
    Away,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UpdateBusy {
    Reading,
    Checking,
    Starting,
}

/// How long the update is followed at most: the Hub's own limit for a run, and the restart.
const UPDATE_FOLLOW: Duration = Duration::from_secs(40 * 60);

pub struct HubsState {
    saved: Vec<SavedHub>,
    looks: HashMap<String, Look>,
    probes: Vec<Task<()>>,
    /// The Hubs screen has a remote to go back to.
    back_to_remote: bool,
    /// What opening a Hub leads to.
    pub after_open: AfterOpen,

    // The Hub page
    status: Option<HubStatus>,
    update: Option<UpdateStatus>,
    busy: Option<UpdateBusy>,
    /// The update's state could not be read: why.
    update_problem: Option<String>,
    /// The Hub shows its updates to an admin only.
    admin_needed: bool,
    /// The version that ran when this phone started an update, and the run's id.
    started: Option<(Option<String>, Option<String>)>,
    /// The update this phone started ended: the version now.
    updated_to: Option<String>,
    /// A button that asks for a second tap ("update", "forget"), and when the first came.
    confirm: Option<(&'static str, Instant)>,
    work: Vec<Task<()>>,
    follow: Option<Task<()>>,
}

impl HubsState {
    pub fn update_known(&self) -> bool {
        self.update.is_some()
    }

    pub fn set_update(&mut self, update: UpdateStatus) {
        self.update = Some(update);
    }

    /// The release an admin can install from this phone, if there is one.
    pub fn update_ready(&self) -> Option<String> {
        self.update.as_ref().filter(|u| u.installable()).map(|u| {
            u.remote_version
                .clone()
                .unwrap_or_else(|| "the new release".into())
        })
    }

    pub fn new() -> Self {
        HubsState {
            saved: Vec::new(),
            looks: HashMap::new(),
            probes: Vec::new(),
            back_to_remote: false,
            after_open: AfterOpen::Remote,
            status: None,
            update: None,
            busy: None,
            update_problem: None,
            admin_needed: false,
            started: None,
            updated_to: None,
            confirm: None,
            work: Vec::new(),
            follow: None,
        }
    }

    fn ask(&mut self, what: &'static str, cx: &mut Context<HngApp>) {
        self.confirm = Some((what, Instant::now()));
        // the button reads as before once the second tap may no longer come
        self.work.push(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CONFIRM_WINDOW).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        }));
        cx.notify();
    }

    fn confirming(&self, what: &str) -> bool {
        matches!(self.confirm, Some((w, at)) if w == what && at.elapsed() < CONFIRM_WINDOW)
    }
}

/// Free space as people read it: "1.3 MB free of 5.0 MB".
fn space(status: &HubStatus) -> Option<String> {
    let (free, total) = (status.free_kb?, status.total_kb?);
    let mb = |kb: u64| format!("{:.1} MB", kb as f64 / 1024.);
    Some(format!("{} free of {}", mb(free), mb(total)))
}

/// What an update that failed to start says.
fn start_problem(e: &HubError) -> String {
    match e {
        HubError::Unauthorized | HubError::Status(403, _) => {
            "Only an admin may update the Hub. Sign in as an admin.".into()
        }
        HubError::Status(409, m) if !m.is_empty() => format!("{m}."),
        HubError::Status(409, _) => "An update is already running.".into(),
        other => format!("{other}."),
    }
}

impl HngApp {
    // ---- The Hubs screen -------------------------------------------------------------------------

    /// The Hubs screen; from the remote, it can go back.
    pub(super) fn show_hubs(&mut self, cx: &mut Context<Self>) {
        let from_remote = self.screen == Screen::Remote;
        self.leave_remote();
        self.hubs.back_to_remote = from_remote || (self.hubs.back_to_remote && self.hub.is_some());
        self.screen = Screen::Hubs;
        self.home_open = false;
        self.hubs.saved = store::saved_hubs();
        self.probe_hubs(cx);
        self.search(cx);
        cx.notify();
    }

    /// Asks each known Hub whether it answers, and what it runs.
    fn probe_hubs(&mut self, cx: &mut Context<Self>) {
        self.hubs.probes.clear();
        for saved in self.hubs.saved.clone() {
            let origin = saved.origin.clone();
            let token = store::load_login(&origin).map(|l| l.token);
            self.hubs
                .looks
                .entry(origin.clone())
                .or_insert(Look::Looking);
            let hub = Hub::new(&origin, token);
            let task = cx.spawn(async move |this, cx| {
                let look = cx
                    .background_spawn(async move {
                        match hub.status() {
                            Ok(status) => (
                                Look::Up {
                                    version: status.version,
                                    signed_out: false,
                                },
                                status.hub_name,
                            ),
                            Err(HubError::Unauthorized) => {
                                let version = hub
                                    .get("/health")
                                    .ok()
                                    .and_then(|v| v.get("version")?.as_str().map(str::to_string));
                                (
                                    Look::Up {
                                        version,
                                        signed_out: true,
                                    },
                                    None,
                                )
                            }
                            Err(_) => (Look::Away, None),
                        }
                    })
                    .await;
                this.update(cx, |this, cx| {
                    let (look, name) = look;
                    if let Some(name) = name {
                        store::name_hub(&origin, &name);
                        if let Some(h) = this.hubs.saved.iter_mut().find(|h| h.origin == origin) {
                            h.name = name;
                        }
                    }
                    this.hubs.looks.insert(origin, look);
                    cx.notify();
                })
                .ok();
            });
            self.hubs.probes.push(task);
        }
    }

    /// Uses a Hub as the remote.
    fn use_hub(&mut self, origin: String, name: Option<String>, cx: &mut Context<Self>) {
        self.hubs.after_open = AfterOpen::Remote;
        if self.hub.as_ref().is_some_and(|h| h.origin == origin) && self.hubs.back_to_remote {
            return self.show_remote(cx);
        }
        self.open_hub(origin, name, cx);
    }

    /// The page of a Hub: the one in use, or opened first.
    fn manage_hub(&mut self, origin: String, cx: &mut Context<Self>) {
        if self.hub.as_ref().is_some_and(|h| h.origin == origin) && self.hubs.back_to_remote {
            return self.open_hub_page(cx);
        }
        self.hubs.after_open = AfterOpen::HubPage;
        self.open_hub(origin, None, cx);
    }

    /// Where a Hub that let the phone in goes.
    pub(super) fn hub_opened(&mut self, cx: &mut Context<Self>) {
        match std::mem::take(&mut self.hubs.after_open) {
            AfterOpen::Remote => self.show_remote(cx),
            AfterOpen::HubPage => self.open_hub_page(cx),
            AfterOpen::Remotes => self.open_remotes(cx),
        }
    }

    pub(super) fn hubs_back(&mut self, cx: &mut Context<Self>) {
        match self.screen {
            Screen::Hubs if self.hubs.back_to_remote && self.hub.is_some() => self.show_remote(cx),
            Screen::HubPage => self.show_remote(cx),
            Screen::Remotes => self.close_remotes(cx),
            _ => {}
        }
    }

    /// Whether the top bar has a back button.
    pub(super) fn has_back(&self) -> bool {
        match self.screen {
            Screen::Hubs => self.hubs.back_to_remote && self.hub.is_some(),
            Screen::HubPage | Screen::Remotes => true,
            _ => false,
        }
    }

    pub(super) fn hubs_view(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let current = self.hub.as_ref().map(|h| h.origin.clone());
        let saved = self.hubs.saved.clone();
        let mut body = div().flex().flex_col().gap_4().child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(ui::screen_title("Your Hubs"))
                .child(ui::subtitle(if saved.is_empty() {
                    "Hubs on this Wi-Fi show up here. Tap one to use it."
                } else {
                    "Tap a Hub to use it as your remote."
                })),
        );

        if !saved.is_empty() {
            let mut list = div()
                .flex()
                .flex_col()
                .rounded(px(20.))
                .bg(theme::card())
                .overflow_hidden();
            for (i, h) in saved.iter().enumerate() {
                let in_use = current.as_deref() == Some(h.origin.as_str());
                let look = self
                    .hubs
                    .looks
                    .get(&h.origin)
                    .cloned()
                    .unwrap_or(Look::Looking);
                let (dot, state): (Hsla, String) = match &look {
                    Look::Looking => (theme::warning(), "Looking…".into()),
                    Look::Up {
                        version,
                        signed_out,
                    } => (
                        theme::live(),
                        match (version, signed_out) {
                            (Some(v), false) => format!("Harmony-NG {v}"),
                            (Some(v), true) => format!("Harmony-NG {v} · sign in"),
                            (None, _) => "Answers".into(),
                        },
                    ),
                    Look::Away => (theme::error(), "Not answering".into()),
                };
                let mut detail = format!("{} · {state}", store::shown_address(&h.origin));
                if in_use {
                    detail = format!("In use · {detail}");
                }
                let open = h.origin.clone();
                let name = h.name.clone();
                let manage = h.origin.clone();
                list = list.child(
                    row(("saved-hub", i), i > 0)
                        .child(
                            div().relative().child(ui::icon_tile("hub", in_use)).child(
                                div()
                                    .absolute()
                                    .right(px(-2.))
                                    .bottom(px(-2.))
                                    .p(px(2.))
                                    .rounded_full()
                                    .bg(theme::card())
                                    .child(ui::dot(dot)),
                            ),
                        )
                        .child(row_text(h.name.clone(), detail))
                        .child(
                            ui::round_button(
                                ("hub-manage", i),
                                "more",
                                theme::key(),
                                theme::text(),
                            )
                            .size(px(40.))
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.manage_hub(manage.clone(), cx)
                                },
                            )),
                        )
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.use_hub(open.clone(), Some(name.clone()), cx)
                        })),
                );
            }
            body = body.child(list);
        }

        // Found on the Wi-Fi, not known yet
        let new: Vec<_> = self
            .found
            .iter()
            .filter(|f| !saved.iter().any(|s| s.origin == f.origin))
            .cloned()
            .collect();
        body = body.child(ui::section_label("On this Wi-Fi"));
        if !new.is_empty() {
            let mut list = div()
                .flex()
                .flex_col()
                .rounded(px(20.))
                .bg(theme::card())
                .overflow_hidden();
            for (i, h) in new.into_iter().enumerate() {
                let detail = format!(
                    "{}{}",
                    store::shown_address(&h.origin),
                    h.version
                        .as_deref()
                        .map(|v| format!(" · Harmony-NG {v}"))
                        .unwrap_or_default()
                );
                list = list.child(
                    row(("found-hub", i), i > 0)
                        .child(ui::icon_tile("hub", false))
                        .child(row_text(h.name.clone(), detail))
                        .child(ui::icon("plus", 20., theme::muted()))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.use_hub(h.origin.clone(), Some(h.name.clone()), cx)
                        })),
                );
            }
            body = body.child(list);
        }
        let status: Option<SharedString> = if self.searching {
            Some("Looking for Hubs on this Wi-Fi…".into())
        } else if let Some(e) = &self.search_error {
            Some(format!("The search failed: {e}").into())
        } else if self.found.is_empty() {
            Some("No Hub found on this Wi-Fi.".into())
        } else if saved
            .iter()
            .all(|s| self.found.iter().any(|f| f.origin == s.origin))
            && self.found.len() == saved.len()
        {
            Some("Every Hub found here is in your list.".into())
        } else {
            None
        };
        body = body.when_some(status, |d, s| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(self.searching, |d| d.child(ui::dot(theme::warning())))
                    .child(div().flex_1().min_w_0().child(ui::subtitle(s)))
                    .child(
                        div()
                            .id("search-again")
                            .flex_none()
                            .px_3()
                            .py_2()
                            .rounded_full()
                            .bg(theme::key())
                            .text_size(px(size::CAPTION + 1.))
                            .font_weight(FontWeight::MEDIUM)
                            .when(self.searching, |d| d.opacity(0.5))
                            .active(|s| s.opacity(0.7))
                            .child("Search again")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.search(cx))),
                    ),
            )
        });

        body = body
            .child(ui::section_label("Add a Hub by its address"))
            .child(self.address.clone())
            .when_some(self.connect_error.clone(), |d, e| {
                d.child(self.error_row(e, cx))
            })
            .child(
                ui::button("connect", "Connect", Tone::Filled).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.hubs.after_open = AfterOpen::Remote;
                        this.connect_typed(cx)
                    },
                )),
            )
            .child(note_card(
                "fix",
                "Installing and recovering",
                "Putting Harmony-NG on a Hub, and taking one back to Logitech's firmware, \
                 need the Harmony-NG Setup app on a Mac or PC: they work over USB and keep the \
                 backups on the computer.",
            ))
            .when(self.problems.len() > 0, |d| d.child(self.problems_row(cx)));
        body.into_any_element()
    }

    // ---- The Hub page ----------------------------------------------------------------------------

    pub(super) fn open_hub_page(&mut self, cx: &mut Context<Self>) {
        self.leave_remote();
        self.home_open = false;
        self.screen = Screen::HubPage;
        let h = &mut self.hubs;
        h.confirm = None;
        h.updated_to = None;
        if h.follow.is_none() {
            h.started = None;
        }
        self.read_hub(true, cx);
    }

    /// Reads the Hub's status and its update's state; `fresh` clears what was shown.
    fn read_hub(&mut self, fresh: bool, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        let h = &mut self.hubs;
        if fresh {
            h.status = None;
            h.update = None;
        }
        h.busy = Some(UpdateBusy::Reading);
        h.update_problem = None;
        h.admin_needed = false;
        cx.notify();
        let origin = hub.origin.clone();
        let task = cx.spawn(async move |this, cx| {
            let (status, update) = cx
                .background_spawn(async move { (hub.status(), hub.update_status()) })
                .await;
            this.update(cx, |this, cx| {
                let h = &mut this.hubs;
                h.busy = None;
                if let Ok(status) = status {
                    if let Some(name) = status.hub_name.as_deref().filter(|n| !n.trim().is_empty())
                    {
                        store::name_hub(&origin, name);
                        this.hub_name = name.to_string().into();
                    }
                    this.hubs.status = Some(status);
                }
                let h = &mut this.hubs;
                match update {
                    Ok(update) => {
                        let running = update.updating;
                        h.update = Some(update);
                        if running {
                            this.follow_update(cx);
                        }
                    }
                    Err(HubError::Unauthorized | HubError::Status(403, _)) => h.admin_needed = true,
                    Err(e) => h.update_problem = Some(e.to_string()),
                }
                cx.notify();
            })
            .ok();
        });
        self.hubs.work = vec![task];
    }

    fn check_update(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        if self.hubs.busy.is_some() {
            return;
        }
        self.hubs.busy = Some(UpdateBusy::Checking);
        self.hubs.update_problem = None;
        self.hubs.updated_to = None;
        cx.notify();
        let task = cx.spawn(async move |this, cx| {
            let checked = cx
                .background_spawn(async move {
                    let check = hub.update_check()?;
                    // the check's answer lacks the run's state: read it whole
                    let mut status = hub.update_status()?;
                    status.message = check.message;
                    Ok::<_, HubError>(status)
                })
                .await;
            this.update(cx, |this, cx| {
                let h = &mut this.hubs;
                h.busy = None;
                match checked {
                    Ok(status) => h.update = Some(status),
                    Err(HubError::Unauthorized | HubError::Status(403, _)) => h.admin_needed = true,
                    Err(e) => h.update_problem = Some(format!("The check failed: {e}.")),
                }
                cx.notify();
            })
            .ok();
        });
        self.hubs.work = vec![task];
    }

    /// The first tap asks; the second starts the Hub's own update.
    fn apply_update(&mut self, cx: &mut Context<Self>) {
        if !self.hubs.confirming("update") {
            return self.hubs.ask("update", cx);
        }
        let Some(hub) = self.hub.clone() else { return };
        let h = &mut self.hubs;
        h.confirm = None;
        h.busy = Some(UpdateBusy::Starting);
        h.update_problem = None;
        h.updated_to = None;
        let before = h.update.as_ref().and_then(|u| u.current_version.clone());
        cx.notify();
        let task = cx.spawn(async move |this, cx| {
            let started = cx.background_spawn(async move { hub.update_apply() }).await;
            this.update(cx, |this, cx| {
                let h = &mut this.hubs;
                h.busy = None;
                match started {
                    Ok(run) => {
                        h.started = Some((before, run));
                        if let Some(u) = &mut h.update {
                            u.updating = true;
                            u.update_state = Some("running".into());
                            u.update_step = None;
                        }
                        this.follow_update(cx);
                    }
                    Err(e) => h.update_problem = Some(start_problem(&e)),
                }
                cx.notify();
            })
            .ok();
        });
        self.hubs.work = vec![task];
    }

    /// Reads the update's state every two seconds until it ends. While the Hub's services
    /// restart nothing answers: that is the restart, not a failure.
    fn follow_update(&mut self, cx: &mut Context<Self>) {
        if self.hubs.follow.is_some() {
            return;
        }
        let Some(hub) = self.hub.clone() else { return };
        let since = Instant::now();
        self.hubs.follow = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let reader = hub.clone();
                let read = cx
                    .background_spawn(async move { reader.update_status() })
                    .await;
                let done = this.update(cx, |this, cx| {
                    let h = &mut this.hubs;
                    let done = match read {
                        Ok(status) => {
                            let ended = !status.updating;
                            if ended {
                                let ours = h.started.take();
                                let version = status.current_version.clone();
                                if status.state() != "failed"
                                    && ours.is_some_and(|(before, _)| before != version)
                                {
                                    h.updated_to = version;
                                }
                            }
                            h.update = Some(status);
                            ended
                        }
                        // the old services stopped, the new ones are starting
                        Err(HubError::Unreachable(_)) | Err(HubError::Status(502..=504, _)) => {
                            if let Some(u) = &mut h.update {
                                u.update_state = Some("restarting".into());
                            }
                            false
                        }
                        Err(_) => false,
                    };
                    cx.notify();
                    done || since.elapsed() > UPDATE_FOLLOW || this.screen != Screen::HubPage
                });
                if !matches!(done, Ok(false)) {
                    this.update(cx, |this, _| this.hubs.follow = None).ok();
                    return;
                }
            }
        }));
    }

    fn forget_this_hub(&mut self, cx: &mut Context<Self>) {
        if !self.hubs.confirming("forget") {
            return self.hubs.ask("forget", cx);
        }
        self.hubs.confirm = None;
        let Some(hub) = self.hub.take() else { return };
        if let Some(login) = self.login.take() {
            let h = hub.clone();
            cx.background_spawn(async move { h.revoke(&login) })
                .detach();
        }
        store::forget_hub(&hub.origin);
        self.hubs.looks.remove(&hub.origin);
        self.hub_name = "".into();
        self.loaded = false;
        self.hubs.back_to_remote = false;
        self.show_hubs(cx);
    }

    /// Signs in again, as an admin, and comes back to `then`.
    pub(super) fn sign_in_for(&mut self, then: AfterOpen, cx: &mut Context<Self>) {
        self.hubs.after_open = then;
        self.show_sign_in(cx);
    }

    pub(super) fn hub_page_view(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let origin = self
            .hub
            .as_ref()
            .map(|h| h.origin.clone())
            .unwrap_or_default();
        let h = &self.hubs;
        // the update's state is read last, and again during an update
        let version = h
            .update
            .as_ref()
            .and_then(|u| u.current_version.clone())
            .or_else(|| h.status.as_ref().and_then(|s| s.version.clone()));

        let header = div()
            .flex()
            .items_center()
            .gap_4()
            .child(
                div()
                    .size(px(64.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(20.))
                    .bg(theme::accent_container())
                    .child(ui::icon("hub", 34., theme::on_accent_container())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(ui::screen_title(self.hub_name.clone()))
                    .child(ui::subtitle(match &version {
                        Some(v) => format!("{} · Harmony-NG {v}", store::shown_address(&origin)),
                        None => store::shown_address(&origin),
                    })),
            );

        let mut facts: Vec<(&str, String)> = vec![("Address", store::shown_address(&origin))];
        if let Some(v) = &version {
            facts.push(("Harmony-NG", v.clone()));
        }
        if let Some(channel) = h.update.as_ref().and_then(|u| u.channel.clone()) {
            facts.push(("Updates", channel_name(&channel)));
        }
        if let Some(space) = h.status.as_ref().and_then(space) {
            facts.push(("Space", space));
        }
        facts.push((
            "Sign-in",
            match &self.login {
                Some(l) => format!("{} ({})", l.username, l.role),
                None => "None needed".into(),
            },
        ));

        let mut actions = div()
            .flex()
            .flex_col()
            .rounded(px(20.))
            .bg(theme::card())
            .overflow_hidden()
            .child(
                action(
                    0,
                    "remote",
                    "Remotes",
                    "The remotes it knows, live. Unpair, pair a PS3 remote.",
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_remotes(cx))),
            )
            .child(
                action(1, "plus", "Plugins", "Matter bridge and more")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_plugins(cx))),
            )
            .child(
                action(
                    2,
                    "list",
                    "Activities and devices",
                    "Add and change them on its web page",
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(hub) = &this.hub {
                        cx.open_url(&hub.origin);
                    }
                })),
            );
        if self.login.is_some() {
            actions = actions.child(
                action(
                    3,
                    "account",
                    "Sign out",
                    "This phone's token for it is withdrawn",
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.sign_out(cx))),
            );
        }
        let forgetting = h.confirming("forget");
        actions = actions.child(
            action(
                4,
                "trash",
                if forgetting {
                    "Tap again to forget it"
                } else {
                    "Forget this Hub"
                },
                "Out of this phone's list, its sign-in too. The Hub keeps its setup.",
            )
            .when(forgetting, |d| d.text_color(theme::error()))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.forget_this_hub(cx))),
        );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(header)
            .child(self.update_card(cx))
            .child(details(facts))
            .child(actions)
            .into_any_element()
    }

    fn update_card(&mut self, cx: &mut Context<Self>) -> Div {
        let h = &self.hubs;
        let card = div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(px(24.))
            .bg(theme::card())
            .border_1()
            .border_color(theme::border());
        let title = |icon: &'static str, color: Hsla, text: String| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(ui::icon(icon, 22., color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .child(text),
                )
        };
        let check_button = |label: &'static str, busy: bool| {
            ui::button("update-check", label, Tone::Tonal)
                .when(busy, |b| b.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.check_update(cx)))
        };

        if h.admin_needed {
            return card
                .child(title("download", theme::muted(), "Software update".into()))
                .child(ui::subtitle(
                    "The Hub shows its updates to an admin only. Sign in with its admin account \
                     to see them and install them.",
                ))
                .child(
                    ui::button("update-sign-in", "Sign in as an admin", Tone::Tonal).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.sign_in_for(AfterOpen::HubPage, cx)
                        }),
                    ),
                );
        }
        let Some(u) = h.update.clone() else {
            return match &h.update_problem {
                Some(p) => card
                    .child(title(
                        "alert",
                        theme::error(),
                        "Couldn't read its software".into(),
                    ))
                    .child(ui::subtitle(p.clone()))
                    .child(check_button("Try again", false)),
                None => card
                    .child(title("download", theme::muted(), "Software update".into()))
                    .child(status_line(theme::warning(), "Looking at its software…")),
            };
        };
        let current = u.current_version.clone().unwrap_or_else(|| "?".into());
        let busy = h.busy.is_some();
        let mut card = card;

        if let Some(to) = &h.updated_to {
            card = card
                .child(title(
                    "check",
                    theme::live(),
                    format!("Updated to Harmony-NG {to}"),
                ))
                .child(ui::subtitle(
                    "The Hub runs the new release. Its remote works as before.",
                ));
        } else if u.updating {
            let restarting = u.state() == "restarting";
            card = card
                .child(title(
                    "download",
                    theme::accent(),
                    if restarting {
                        "Restarting the Hub's services…".into()
                    } else {
                        format!(
                            "Updating to Harmony-NG {}…",
                            u.update_target
                                .clone()
                                .or(u.remote_version.clone())
                                .unwrap_or_default()
                        )
                    },
                ))
                .child(status_line(
                    theme::warning(),
                    if restarting {
                        "It answers again in a minute or so.".to_string()
                    } else {
                        u.update_step
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| "Downloading and checking the release…".into())
                    },
                ))
                .child(ui::subtitle(
                    "Keep the Hub plugged in. The phone can be closed: the Hub carries on.",
                ));
            return card;
        } else if u.state() == "failed" {
            card = card
                .child(title(
                    "alert",
                    theme::error(),
                    "The last update failed".into(),
                ))
                .child(ui::subtitle(
                    u.update_error
                        .clone()
                        .unwrap_or_else(|| "It ended with an error.".into()),
                ))
                .child(ui::subtitle(format!(
                    "The Hub still runs Harmony-NG {current}."
                )));
        } else if u.installable() {
            let remote = u.remote_version.clone().unwrap_or_default();
            let asking = h.confirming("update");
            card = card
                .child(title(
                    "download",
                    theme::accent(),
                    format!("Harmony-NG {remote} is ready"),
                ))
                .child(ui::subtitle(if asking {
                    "The Hub downloads it, checks its signature, installs it and restarts its \
                     services. The remote pauses for a minute or two. Tap again to start."
                        .to_string()
                } else {
                    format!("It runs {current} now.")
                }))
                .child(
                    ui::button(
                        "update-apply",
                        if asking {
                            "Tap again to update"
                        } else {
                            "Update"
                        },
                        Tone::Filled,
                    )
                    .when(busy, |b| b.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.apply_update(cx))),
                );
            if let Some(url) = u.release_url.clone() {
                card = card.child(
                    div()
                        .id("release-notes")
                        .text_size(px(size::SUBTITLE))
                        .text_color(theme::accent())
                        .child("What's new")
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(&url))),
                );
            }
        } else if u.update_available {
            card = card
                .child(title(
                    "download",
                    theme::muted(),
                    format!(
                        "Harmony-NG {} installs from a computer",
                        u.remote_version.clone().unwrap_or_default()
                    ),
                ))
                .child(ui::subtitle(format!(
                    "It runs {current}. This release is installed with the Harmony-NG Setup app \
                     on a Mac or PC, not online."
                )));
        } else {
            card = card
                .child(title(
                    "check",
                    theme::live(),
                    format!("Harmony-NG {current} is up to date"),
                ))
                .when_some(u.message.clone(), |d, m| d.child(ui::subtitle(m)));
        }
        if let Some(next) = u.next_major() {
            card = card.child(ui::subtitle(format!(
                "Harmony-NG {next}, the next major version, installs from a computer with the \
                 Setup app."
            )));
        }
        if let Some(p) = &h.update_problem {
            card = card.child(status_line(theme::error(), p.clone()));
        }
        if !u.installable() {
            card = card.child(check_button(
                if h.busy == Some(UpdateBusy::Checking) {
                    "Checking…"
                } else {
                    "Check for updates"
                },
                busy,
            ));
        }
        card
    }
}

/// How the update channel reads.
fn channel_name(channel: &str) -> String {
    match channel {
        "stable" => "Releases".into(),
        "beta" => "Releases and betas".into(),
        "nightly" => "Nightly builds".into(),
        other => format!("Development builds ({other})"),
    }
}

/// A row of the Hub page's list.
fn action(
    i: usize,
    icon: &'static str,
    title: impl Into<SharedString>,
    detail: &'static str,
) -> gpui::Stateful<Div> {
    row(("hub-action", i), i > 0)
        .child(ui::icon_tile(icon, false))
        .child(row_text(title, detail))
        .child(ui::icon("chevron-right", 20., theme::muted()))
}

/// Label and value pairs in a card.
fn details(facts: Vec<(&str, String)>) -> Div {
    let mut card = div()
        .flex()
        .flex_col()
        .rounded(px(20.))
        .bg(theme::card())
        .px_4()
        .py_1();
    for (i, (label, value)) in facts.into_iter().enumerate() {
        card = card.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .py_3()
                .when(i > 0, |d| d.border_t_1().border_color(theme::border()))
                .child(
                    div()
                        .flex_none()
                        .text_color(theme::muted())
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .justify_end()
                        .child(div().truncate().child(value)),
                ),
        );
    }
    card
}
