//! The remotes screen, from the Hub page: the remotes the Hub knows, each drawn as its kind of
//! remote. A key pressed on a real remote lights up on its drawing and the remote glows; a remote
//! can be unpaired, and a PS3 Blu-ray remote paired. The list, the drawings, the lighting and the
//! words are `hng_remotes`, shared with the setup app (docs/REMOTES_SCREEN.md); this file sends
//! the requests with the phone's client and lays the cards out for a phone.

use std::time::{Duration, Instant};

use gpui::{
    ClickEvent, Context, Div, FontWeight, IntoElement, ParentElement, Styled, Task, div,
    prelude::*, px,
};
use hng_remotes::api::{self, Problem};
use hng_remotes::text::{self, Device};
use hng_remotes::{Event as RemoteEvent, Lights, Remote, Remotes};

use super::{HngApp, Screen};
use crate::hub::Hub;
use crate::live::{self, Event, Live};
use crate::remote_art::{key_words, remote_drawing};
use crate::theme::{self, size};
use crate::ui::{self, Tone};

const DEVICE: Device = Device::Phone;
/// How long the Hub looks for a PS3 remote, and a little more.
const PS3_SEARCH_MS: u64 = 20_000;
/// How tall a remote is drawn.
const DRAWING_H: f32 = 300.;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Busy {
    Looking,
    Unpairing(String),
    Pairing,
}

/// A title and the sentence under it.
#[derive(Debug, Clone)]
pub struct Stop {
    pub title: String,
    pub detail: String,
    /// The Hub wants an admin's sign-in.
    pub sign_in: bool,
}

pub struct RemotesScreen {
    remotes: Remotes,
    lights: Lights,
    /// The list has been read.
    loaded: bool,
    busy: Option<Busy>,
    problem: Option<Stop>,
    notice: Option<String>,
    /// The remote whose unpairing waits for an answer.
    confirm: Option<String>,
    link_lost: bool,
    ps3_until: Option<u64>,
    started: Instant,
    live: Option<Live>,
    tasks: Vec<Task<()>>,
    /// Redraws while a key is lit or a remote glows.
    ticker: Option<Task<()>>,
}

impl RemotesScreen {
    pub fn new() -> Self {
        RemotesScreen {
            remotes: Remotes::default(),
            lights: Lights::default(),
            loaded: false,
            busy: None,
            problem: None,
            notice: None,
            confirm: None,
            link_lost: false,
            ps3_until: None,
            started: Instant::now(),
            live: None,
            tasks: Vec::new(),
            ticker: None,
        }
    }

    fn now(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// Leaves the screen: the socket and the work end.
    fn stop(&mut self) {
        self.lights = Lights::default();
        self.live = None;
        self.tasks.clear();
        self.ticker = None;
        self.busy = None;
        self.confirm = None;
        self.ps3_until = None;
    }
}

fn stop_for(problem: &Problem, doing: &str) -> Stop {
    let m = text::problem(problem, doing);
    Stop {
        title: m.title,
        detail: m.detail,
        sign_in: *problem == Problem::SignInNeeded,
    }
}

fn unreachable(e: &str) -> Stop {
    Stop {
        title: "The Hub did not answer".into(),
        detail: format!("{e}. Check that it is on and on this Wi-Fi, then try again."),
        sign_in: false,
    }
}

/// One of the crate's requests: its JSON, or why not.
fn send(hub: &Hub, call: api::Call, doing: &str) -> Result<serde_json::Value, Stop> {
    let (status, body) = hub.raw(&call).map_err(|e| unreachable(&e))?;
    api::read(status, &body).map_err(|p| stop_for(&p, doing))
}

/// The remotes the Hub knows: its RF and Bluetooth status.
fn list(hub: &Hub) -> Result<Remotes, Stop> {
    let mut remotes = Remotes::default();
    remotes.apply_rf_status(&send(hub, api::rf_status(), "list its remotes")?);
    match send(hub, api::bt_status(), "list its remotes") {
        Ok(bt) => remotes.apply_bt_status(&bt),
        // a Hub without Bluetooth still has its RF remotes
        Err(stop) if stop.sign_in => return Err(stop),
        Err(_) => {}
    }
    Ok(remotes)
}

impl HngApp {
    pub(super) fn open_remotes(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.leave_remote();
        self.screen = Screen::Remotes;
        let r = &mut self.remotes;
        r.stop();
        r.loaded = false;
        r.problem = None;
        r.notice = None;
        r.lights = Lights::default();
        r.busy = Some(Busy::Looking);
        cx.notify();

        let reader = hub.clone();
        r.tasks.push(cx.spawn(async move |this, cx| {
            let found = cx.background_spawn(async move { list(&reader) }).await;
            this.update(cx, |this, cx| {
                let r = &mut this.remotes;
                r.busy = None;
                match found {
                    Ok(list) => {
                        r.remotes = list;
                        r.loaded = true;
                    }
                    Err(stop) => r.problem = Some(stop),
                }
                cx.notify();
            })
            .ok();
        }));

        // Keys and changes come on the Hub's socket; any session may follow it.
        let (live, events) = live::follow(&hub);
        r.live = Some(live);
        r.tasks.push(cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this
                    .update(cx, |this, cx| this.remotes_event(event, cx))
                    .is_err()
                {
                    return;
                }
            }
        }));
    }

    pub(super) fn close_remotes(&mut self, cx: &mut Context<Self>) {
        self.remotes.stop();
        self.open_hub_page(cx);
    }

    fn remotes_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let r = &mut self.remotes;
        let now = r.now();
        match event {
            Event::Connected => r.link_lost = false,
            Event::Disconnected => r.link_lost = true,
            Event::Remotes(RemoteEvent::Key(key)) => {
                if let Some(remote) = r.remotes.who_pressed(&key).cloned() {
                    r.lights.key(&remote, &key, now);
                    self.remotes_tick(cx);
                }
            }
            Event::Remotes(event) => {
                // the snapshot of a session that cannot read the remotes holds none
                if r.loaded {
                    r.remotes.apply(&event);
                }
            }
            _ => return,
        }
        self.remotes_ps3_check();
        cx.notify();
    }

    /// Redraws every frame while something is lit, then stops.
    fn remotes_tick(&mut self, cx: &mut Context<Self>) {
        if self.remotes.ticker.is_some() {
            return;
        }
        self.remotes.ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let going = this.update(cx, |this, cx| {
                    let r = &mut this.remotes;
                    let now = r.now();
                    // one more frame after the last light, to draw it dark
                    let going = r.lights.active(now.saturating_sub(100));
                    r.lights.expire(now);
                    this.remotes_ps3_check();
                    cx.notify();
                    going || this.remotes.ps3_until.is_some()
                });
                if !matches!(going, Ok(true)) {
                    if let Ok(()) = this.update(cx, |this, _| this.remotes.ticker = None) {}
                    return;
                }
            }
        }));
    }

    /// The end of the Hub's search for a PS3 remote.
    fn remotes_ps3_check(&mut self) {
        let r = &mut self.remotes;
        let Some(until) = r.ps3_until else { return };
        if r.remotes.ps3.is_some() {
            r.ps3_until = None;
            r.busy = None;
            r.notice = Some(text::PS3_PAIRED.to_owned());
        } else if r.now() > until && !r.remotes.ps3_pairing {
            r.ps3_until = None;
            r.busy = None;
            r.problem = Some(Stop {
                title: text::PS3_NOT_FOUND.0.into(),
                detail: text::PS3_NOT_FOUND.1.into(),
                sign_in: false,
            });
        }
    }

    fn remote_uncheck(&mut self, id: String, cx: &mut Context<Self>) {
        if self.remotes.busy.is_none() {
            self.remotes.confirm = Some(id);
            self.remotes.notice = None;
            cx.notify();
        }
    }

    fn remote_unpair(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        let r = &mut self.remotes;
        let Some(id) = r.confirm.take() else { return };
        let Some(remote) = r.remotes.get(&id).cloned() else {
            return;
        };
        r.busy = Some(Busy::Unpairing(id));
        r.problem = None;
        let gone = remote.clone();
        r.tasks.push(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    send(&hub, api::unpair(&gone), "unpair it")?;
                    list(&hub)
                })
                .await;
            this.update(cx, |this, cx| {
                let r = &mut this.remotes;
                r.busy = None;
                match result {
                    Ok(list) => {
                        r.remotes = list;
                        r.notice = Some(text::unpaired(&remote.name));
                    }
                    Err(stop) => r.problem = Some(stop),
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn remote_pair_ps3(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        let r = &mut self.remotes;
        if r.busy.is_some() {
            return;
        }
        r.busy = Some(Busy::Pairing);
        r.problem = None;
        r.notice = None;
        r.tasks.push(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let (status, body) = hub.raw(&api::pair_ps3()).map_err(|e| unreachable(&e))?;
                    match api::read(status, &body) {
                        Ok(_) => Ok(true),
                        Err(Problem::NotSupported) => Ok(false),
                        Err(p) => Err(stop_for(&p, "look for the remote")),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                let r = &mut this.remotes;
                match result {
                    Ok(true) => {
                        r.ps3_until = Some(r.now() + PS3_SEARCH_MS);
                        this.remotes_tick(cx);
                    }
                    Ok(false) => {
                        r.busy = None;
                        r.remotes.ps3_supported = false;
                        r.notice = Some(text::PS3_UNSUPPORTED.to_owned());
                    }
                    Err(stop) => {
                        r.busy = None;
                        r.problem = Some(stop);
                    }
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub(super) fn remotes_view(
        &mut self,
        width: f32,
        viewport_h: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let r = &self.remotes;
        let now = r.now();
        let list = r.remotes.list();
        let mut body = div().flex().flex_col().gap_4().child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(ui::screen_title(text::TITLE))
                .child(ui::subtitle(if r.loaded {
                    text::help(list.len())
                } else {
                    format!("Looking at {}…", self.hub_name)
                })),
        );
        if r.link_lost {
            let m = text::link_lost(DEVICE);
            body = body.child(note_card("alert", m.title, m.detail));
        }
        if let Some(stop) = r.problem.clone() {
            body = body.child(note_card("alert", stop.title.clone(), stop.detail.clone()));
            if stop.sign_in {
                body = body.child(
                    ui::button("remotes-sign-in", "Sign in as an admin", Tone::Filled).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.sign_in_for(super::hubs_screen::AfterOpen::Remotes, cx)
                        }),
                    ),
                );
            } else if !r.loaded {
                body = body.child(
                    ui::button("remotes-retry", "Try again", Tone::Tonal)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_remotes(cx))),
                );
            }
        }
        if let Some(Busy::Unpairing(_)) = &r.busy {
            body = body.child(status_line(theme::warning(), text::UNPAIRING));
        } else if let Some(notice) = &r.notice {
            body = body.child(status_line(theme::live(), notice));
        }
        if !r.loaded {
            return body.into_any_element();
        }
        if list.is_empty() {
            body = body.child(note_card("remote", text::NO_REMOTES.0, text::NO_REMOTES.1));
        }
        // The content and card each have 16 px on each side, plus a 1 px border.
        // Leave room for the card header and navigation in a short landscape window.
        let max_height = DRAWING_H.min(width * 0.9).min((viewport_h - 150.).max(80.));
        for (i, remote) in list.iter().enumerate() {
            let unpairing = matches!(&r.busy, Some(Busy::Unpairing(id)) if *id == remote.id);
            let confirming = r.confirm.as_deref() == Some(remote.id.as_str());
            let (_, height) = remote.family.design().fit(width - 66., max_height);
            body = body.child(self.remote_card(i, remote, now, unpairing, confirming, height, cx));
        }
        if r.remotes.ps3_supported && r.remotes.ps3.is_none() {
            body = body.child(self.ps3_card(cx));
        }
        body = body.child(
            ui::button("remotes-done", "Done", Tone::Tonal)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_remotes(cx))),
        );
        body.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn remote_card(
        &self,
        i: usize,
        remote: &Remote,
        now: u64,
        unpairing: bool,
        confirming: bool,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let lights = &self.remotes.lights;
        let heard = lights.glow(&remote.id, now);
        let id = remote.id.clone();
        let drawing = remote_drawing(
            remote.family.design(),
            height,
            |key| key.names.iter().any(|n| lights.lit(&remote.id, n, now)),
            heard,
            unpairing || confirming,
        );
        let status: String = if heard > 0.0 {
            text::HEARD.into()
        } else {
            text::status_line(remote)
        };
        let unplaced = lights
            .unplaced(&remote.id, now)
            .map(|k| text::unplaced_key(&key_words(k)));
        let busy = self.remotes.busy.is_some();

        let mut card = div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(px(24.))
            .bg(theme::card())
            .border_1()
            .border_color(if heard > 0.0 {
                theme::accent()
            } else {
                theme::border()
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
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
                                    .child(remote.name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(ui::dot(if heard > 0.0 {
                                        theme::accent()
                                    } else if remote.connected {
                                        theme::live()
                                    } else {
                                        theme::muted()
                                    }))
                                    .child(ui::subtitle(status)),
                            ),
                    )
                    .when(!confirming && !unpairing, |d| {
                        d.child(
                            div()
                                .id(("remote-unpair", i))
                                .flex_none()
                                .px_3()
                                .py_2()
                                .rounded_full()
                                .bg(theme::key())
                                .text_size(px(size::CAPTION + 1.))
                                .font_weight(FontWeight::MEDIUM)
                                .when(busy, |d| d.opacity(0.5))
                                .active(|s| s.opacity(0.7))
                                .child(text::UNPAIR)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.remote_uncheck(id.clone(), cx)
                                })),
                        )
                    }),
            )
            .child(div().flex().justify_center().py_2().child(drawing))
            .children(unplaced.map(|line| div().flex().justify_center().child(ui::subtitle(line))));
        if let Some(label) = text::layout_switch(remote).filter(|_| !confirming && !unpairing) {
            let id = remote.id.clone();
            card = card.child(
                ui::button(("remote-layout", i), label, Tone::Tonal).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.remotes.remotes.toggle_keyboard(&id);
                        cx.notify();
                    },
                )),
            );
        }
        if confirming {
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded(px(16.))
                    .bg(theme::key())
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(text::UNPAIR_SHORT.0),
                    )
                    .child(ui::subtitle(text::UNPAIR_SHORT.1))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .pt_1()
                            .child(
                                ui::button(("remote-keep", i), text::KEEP, Tone::Tonal)
                                    .flex_1()
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.remotes.confirm = None;
                                        cx.notify()
                                    })),
                            )
                            .child(
                                ui::button(("remote-yes", i), text::UNPAIR, Tone::Power)
                                    .flex_1()
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.remote_unpair(cx)
                                    })),
                            ),
                    ),
            );
        }
        card
    }

    fn ps3_card(&self, cx: &mut Context<Self>) -> Div {
        let looking = self.remotes.busy == Some(Busy::Pairing);
        let busy = self.remotes.busy.is_some();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(px(24.))
            .bg(theme::card())
            .border_1()
            .border_color(theme::border())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(ui::icon_tile("plus", looking))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .child(text::PS3_TITLE),
                    ),
            )
            .child(ui::subtitle(if looking {
                text::PS3_LOOKING
            } else {
                text::PS3_HOW
            }))
            .child(
                ui::button(
                    "ps3-pair",
                    if looking {
                        "Looking…"
                    } else {
                        text::PS3_PAIR
                    },
                    Tone::Filled,
                )
                .when(busy, |b| b.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.remote_pair_ps3(cx))),
            )
    }
}

/// A card with an icon, a title and the sentence under it.
pub(super) fn note_card(
    icon: &'static str,
    title: impl Into<gpui::SharedString>,
    detail: impl Into<gpui::SharedString>,
) -> Div {
    div()
        .flex()
        .gap_3()
        .p_4()
        .rounded(px(20.))
        .bg(theme::card())
        .child(ui::icon(icon, 22., theme::muted()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
                .child(ui::subtitle(detail)),
        )
}

/// A dot and a line.
pub(super) fn status_line(color: gpui::Hsla, line: impl Into<gpui::SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(ui::dot(color))
        .child(div().flex_1().min_w_0().child(ui::subtitle(line)))
}
