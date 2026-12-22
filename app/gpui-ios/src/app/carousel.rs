//! Picking an activity: glass cards to swipe through, over light that takes the colours of the one
//! in the middle. It fills the window, comes in with a movement of its own and leaves with the
//! chosen card.

use super::home_screen::Change;
use super::{
    Context, HngApp,
    activity_cards::{STARTING, STARTING_ROUND, light, panel, small, square_in_card},
    haptics, theme, ui,
};
use crate::{
    assets,
    hub::Activity,
    platform_actions::{Control, control},
    press,
};
use gpui::{
    Div, FontWeight, Hsla, ObjectFit, SharedString, Window, WindowInsets, div, img,
    prelude::*, px, relative,
};
use std::{sync::OnceLock, time::Instant};

/// How long the way in and the way out take, in seconds.
const ENTER: f32 = 0.85;
const LEAVE: f32 = 0.46;
/// The spring a card settles with: how fast it swings, just damped enough not to come back.
const SPRING: f32 = 13.;

/// Seconds since the app started.
fn clock() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

#[derive(Default)]
pub(super) struct Carousel {
    /// Which card is in the middle, in cards; between two while one passes the other. With three or
    /// more they go round, so this counts on past the last.
    at: f32,
    speed: f32,
    target: f32,
    /// Where it was when the finger took it.
    grabbed: Option<f32>,
    /// Where the finger was last, and when, for the speed it lets go with.
    last_pull: (f32, f32),
    pull: press::Start,
    ticked: usize,
    drawn: f32,
    entered: Option<f32>,
    /// The card tapped, and when. It stays gone until the page is drawn anew.
    leaving: Option<(String, f32)>,
    left: bool,
}

impl Carousel {
    /// Another page is shown, so it comes in anew the next time.
    pub(super) fn put_away(&mut self) {
        self.entered = None;
    }
}

fn white(alpha: f32) -> Hsla {
    gpui::white().opacity(alpha)
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(4)
}

fn ease_in(t: f32) -> f32 {
    t.clamp(0., 1.).powi(2)
}

/// Past the first or the last card the pull gets heavier.
fn held(at: f32, last: f32) -> f32 {
    let give = |over: f32| 0.34 * (1. - 1. / (1. + over * 1.6));
    if at < 0. { -give(-at) } else if at > last { last + give(at - last) } else { at }
}

/// Which card a let go of the carousel settles on.
fn settles(from: f32, at: f32, speed: f32, count: usize) -> f32 {
    // A flick goes on to the next card at least.
    let flick = if speed.abs() > 0.9 { speed.signum() } else { 0. };
    let mut to = (at + speed * 0.06 + flick * 0.35).round();
    if flick != 0. && to == from.round() {
        to += flick;
    }
    if goes_round(count) { to } else { to.clamp(0., count.saturating_sub(1) as f32) }
}

fn goes_round(count: usize) -> bool {
    count >= 3
}

/// The card at this place in the round.
fn card_at(at: f32, count: usize) -> usize {
    (at.round() as i64).rem_euclid(count.max(1) as i64) as usize
}

/// How far a card is from the middle, the short way round.
fn away(i: usize, at: f32, count: usize) -> f32 {
    let d = i as f32 - at;
    if !goes_round(count) {
        return d;
    }
    let n = count as f32;
    (d + n / 2.).rem_euclid(n) - n / 2.
}

/// What the cards and the row under them measure in a window.
struct Room {
    w: f32,
    card_w: f32,
    card_h: f32,
    /// A phone held sideways: the artwork stands beside the text.
    wide: bool,
    /// The middle of the cards.
    y: f32,
    step: f32,
    tile: f32,
    tile_step: f32,
    tiles_y: f32,
}

impl Room {
    fn new(w: f32, top: f32, bottom: f32) -> Self {
        let wide = bottom - top < 380. && w > (bottom - top) * 1.6;
        let tile = if w >= 700. { 60. } else { 50. };
        let tiles_y = bottom - tile / 2. - 14.;
        let free = tiles_y - tile / 2. - top;
        let (tall, shape) = if wide { (0.94, 2.05) } else { (0.8, 0.7) };
        let card_h = (free * tall).min(620.).min(w * 0.74 / shape);
        // Beside the scene both buttons need their room.
        let card_w = (card_h * shape).max(if wide { (card_h + 256.).min(w * 0.8) } else { 0. });
        Room {
            w,
            card_w,
            card_h,
            wide,
            y: top + free / 2. + if wide { 0. } else { card_h * 0.05 },
            step: card_w + (w * 0.03).clamp(12., 40.),
            tile,
            tile_step: tile + 12.,
            tiles_y,
        }
    }
}

impl Room {
    /// The middle of the first small tile. They all stand still in the middle when they fit, and
    /// move along with the cards when they don't.
    fn tiles_x(&self, at: f32, count: usize) -> f32 {
        let last = count.saturating_sub(1) as f32;
        let long = last * self.tile_step;
        if long + self.tile + 24. <= self.w {
            return (self.w - long) / 2.;
        }
        let mut at = if goes_round(count) { at.rem_euclid(count as f32) } else { at };
        if at > last {
            // From the last back to the first.
            at = last * (1. - (at - last)).max(0.);
        }
        let first = self.w / 2. - at * self.tile_step;
        let margin = self.tile / 2. + 16.;
        first.min(margin).max(self.w - margin - long)
    }
}

impl HngApp {
    pub(super) fn carousel_shown(&self) -> bool {
        self.home_open
            && self.screen == super::Screen::Remote
            && self.loaded
            && self.home.editor.is_none()
            && !self.home.devices_shown()
            && !self.activities.is_empty()
    }

    /// Which activity is in the middle.
    pub(super) fn carousel_card(&self) -> usize {
        card_at(self.home.carousel.at, self.activities.len())
    }

    fn carousel_middle(&self) -> Option<Activity> {
        self.activities.get(self.carousel_card()).cloned()
    }

    /// Moves everything on by the time since the last frame, and asks for another while it moves.
    fn carousel_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        let now = clock();
        let count = self.activities.len();
        let running = self
            .target
            .as_deref()
            .or(self.pending.as_deref())
            .or(self.running_activity().map(|a| a.id.as_str()))
            .and_then(|id| self.activities.iter().position(|a| a.id == id));
        let c = &mut self.home.carousel;
        if c.entered.is_none() {
            c.entered = Some(now);
            c.leaving = None;
            c.left = false;
            c.grabbed = None;
            c.speed = 0.;
            c.ticked = running.unwrap_or_else(|| card_at(c.target, count));
            c.target = c.ticked as f32;
            c.at = c.target;
        }
        let dt = (now - c.drawn).clamp(0., 0.034);
        c.drawn = now;
        if !goes_round(count) {
            c.target = c.target.min((count - 1) as f32);
        }
        if c.grabbed.is_none() {
            // A critically damped spring, exact for any length of frame.
            let off = c.at - c.target;
            let k = c.speed + SPRING * off;
            let fall = (-SPRING * dt).exp();
            c.at = c.target + (off + k * dt) * fall;
            c.speed = (k - SPRING * (off + k * dt)) * fall;
            if (c.at - c.target).abs() < 0.0005 && c.speed.abs() < 0.005 {
                c.at = c.target;
                c.speed = 0.;
            }
        }
        let middle = card_at(c.at, count);
        if middle != c.ticked {
            c.ticked = middle;
            haptics::tap();
        }
        let entering = now - c.entered.unwrap_or(now) < ENTER;
        let left = c.leaving.as_ref().map(|(_, at)| now - at);
        if entering || c.speed != 0. || c.grabbed.is_some() || left.is_some() {
            window.request_animation_frame();
        }
        if left.is_some_and(|t| t >= LEAVE) && !c.left {
            // The page under it shows the same scene, starting.
            c.left = true;
            let id = c.leaving.as_ref().map(|(id, _)| id.clone()).unwrap_or_default();
            let this = cx.entity().downgrade();
            cx.defer(move |cx| {
                this.update(cx, |this, cx| this.activity_chosen(&id, cx)).ok();
            });
        }
        now
    }

    fn carousel_pulled(&mut self, by: f32, step: f32, cx: &mut Context<Self>) {
        let last = self.activities.len().saturating_sub(1) as f32;
        let now = clock();
        let c = &mut self.home.carousel;
        if c.leaving.is_some() {
            return;
        }
        let from = *c.grabbed.get_or_insert(c.at);
        let at = from - by / step;
        let at = if goes_round(self.activities.len()) { at } else { held(at, last) };
        let dt = now - c.last_pull.1;
        if dt > 0.004 {
            let speed = (at - c.last_pull.0) / dt;
            c.speed = if dt > 0.15 { 0. } else { c.speed * 0.45 + speed * 0.55 };
            c.last_pull = (at, now);
        }
        c.at = at;
        cx.notify();
    }

    fn carousel_let_go(&mut self, by: (f32, f32), at: Option<(f32, f32)>, room: &Room, cx: &mut Context<Self>) {
        let count = self.activities.len();
        let now = clock();
        let c = &mut self.home.carousel;
        if c.leaving.is_some() {
            return;
        }
        // A slow device can lift the finger before it has told of all its way there.
        let from = c.grabbed.take().or((by.0 != 0.).then_some(c.at));
        if by.0.abs() < 8. && by.1.abs() < 8. {
            c.speed = 0.;
            if let Some(at) = at {
                self.carousel_tapped(at, room, cx);
            }
        } else if let Some(from) = from {
            if now - c.last_pull.1 > 0.1 {
                c.speed = 0.;
            }
            let at = from - by.0 / room.step;
            c.at = if goes_round(count) { at } else { held(at, count.saturating_sub(1) as f32) };
            c.speed = c.speed.clamp(-14., 14.);
            c.target = settles(from, c.at, c.speed, count);
        }
        cx.notify();
    }

    fn carousel_tapped(&mut self, (x, y): (f32, f32), room: &Room, cx: &mut Context<Self>) {
        let count = self.activities.len();
        let c = &mut self.home.carousel;
        if (y - room.tiles_y).abs() < room.tile / 2. + 10. {
            let first = room.tiles_x(c.at, count);
            let i = ((x - first) / room.tile_step).round();
            if (0. ..count as f32).contains(&i) {
                c.target = (c.at + away(i as usize, c.at, count)).round();
            }
            return;
        }
        let d = (x - room.w / 2.) / room.step;
        if d.abs() > 0.5 {
            // A card at the side comes to the middle.
            let i = c.at.round() + d.round();
            c.target = if goes_round(count) { i } else { i.clamp(0., (count - 1) as f32) };
            haptics::tap();
            return;
        }
        if (y - room.y).abs() > room.card_h * 0.56 {
            return;
        }
        let Some(a) = self.carousel_middle() else { return };
        haptics::tap();
        let on = self.running_activity().is_some_and(|r| r.id == a.id);
        let power_x = room.w / 2. + room.card_w / 2. - 20. - 26.;
        let foot = room.y + room.card_h / 2. - 20. - 26.;
        if on && (x - power_x).abs() < 32. && (y - foot).abs() < 32. {
            self.power_off(cx);
            return;
        }
        self.home.carousel.leaving = Some((a.id, clock()));
    }

    pub(super) fn carousel_view(
        &mut self,
        window: &mut Window,
        insets: &WindowInsets,
        cx: &mut Context<Self>,
    ) -> Div {
        let now = self.carousel_tick(window, cx);
        let (w, h) = (
            f32::from(window.viewport_size().width),
            f32::from(window.viewport_size().height),
        );
        let (safe_top, safe_bottom) =
            (f32::from(insets.safe_area.top), f32::from(insets.safe_area.bottom));
        let bar = safe_top + if h < 500. { 52. } else { 52. + 8. + 50. };
        let room = Room::new(w, bar + 6., h - safe_bottom - 6.);

        // The middle of the scene on the page of a starting activity (`transition_view`).
        let lowered = if crate::wall::is_ipad() { (h - safe_top - safe_bottom) * 0.2 } else { 32. };
        let starts_y = safe_top + 60. + lowered + STARTING / 2.;

        // With the remote beside the Hub that page stands elsewhere, so the artwork fades instead.
        #[cfg(target_os = "android")]
        let beside = self.dual_pane();
        #[cfg(not(target_os = "android"))]
        let beside = false;

        let still = cx.reduce_motion();
        let c = &self.home.carousel;
        let since = now - c.entered.unwrap_or(now);
        let come = if still { 1. } else { ease_out(since / ENTER) };
        let gone = c.leaving.as_ref().map_or(0., |(_, at)| ((now - at) / LEAVE).min(1.));
        let at = c.at;
        let running = self.running_activity().map(|a| a.id.clone());
        let going = self.target.clone().or_else(|| self.pending.clone());

        // The light of the two cards on either side of the middle, one turning into the other.
        let count = self.activities.len();
        let below = if goes_round(count) { at.floor() } else { at.floor().clamp(0., (count - 1) as f32) };
        let share = (at - below).clamp(0., 1.);
        let (low, high) = (card_at(below, count), card_at(below + 1., count));
        let share = if !goes_round(count) && below as usize + 1 >= count { 0. } else { share };
        let scenes = self.scenes();
        let mut backdrop = div().absolute().inset_0().overflow_hidden().bg(gpui::rgb(0x05070f));
        for (i, alpha, off) in [(low, 1., share), (high, share, share - 1.)] {
            if alpha <= 0. {
                continue;
            }
            // Slower than the cards, so that they float in front of it.
            let slide = off * -0.10;
            backdrop = backdrop.children(light(scenes[i]).map(|light| {
                img(light)
                    .absolute()
                    .left(relative(slide - 0.15))
                    .top(relative(-0.08))
                    .w(relative(1.3))
                    .h(relative(1.16))
                    .object_fit(ObjectFit::Fill)
                    .opacity(alpha)
            }));
        }

        // Far cards first, so that nearer ones are over them.
        let mut order: Vec<usize> = (0..self.activities.len())
            .filter(|i| away(*i, at, count).abs() < (w / room.step / 2. + 1.2))
            .collect();
        order.sort_by(|a, b| {
            let far = |i: &usize| away(*i, at, count).abs();
            far(b).total_cmp(&far(a))
        });
        let mut cards = div().absolute().inset_0();
        for i in order {
            let a = &self.activities[i];
            let d = away(i, at, count);
            let near = (1. - d.abs()).clamp(0., 1.);
            // Where the round closes, a card leaves on one side and comes back on the other.
            let there = if goes_round(count) {
                ((count as f32 / 2. - d.abs()) * 2.5).clamp(0., 1.)
            } else {
                1.
            };
            // The middle one comes first, the others follow from the sides.
            let late = ((since - 0.07 * d.abs().min(3.)) / ENTER).clamp(0., 1.);
            let come = if still { 1. } else { ease_out(late) };
            let apart = 1. + 0.55 * (1. - come) + 1.1 * ease_in(gone);
            let picked = d.abs() < 0.5;
            let grow = (0.84 + 0.16 * near)
                * (0.86 + 0.14 * come)
                * if picked { 1. + 0.16 * ease_in(gone) } else { 1. };
            let (cw, ch) = (room.card_w * grow, room.card_h * grow);
            let x = room.w / 2. + d * room.step * apart * (1. - 0.05 * d.abs().min(1.));
            let y = room.y + 26. * (1. - near) + (1. - come) * 90.;
            let alpha = come * there * (0.64 + 0.36 * near);
            let pane = alpha * if picked { 1. - ease_out(gone * 1.2) } else { 1. - gone };

            // The chosen card's scene goes to where the page of a starting activity shows it.
            let go = if picked && !beside { gone * gone * (3. - 2. * gone) } else { 0. };
            let to = |from: f32, there: f32| from + (there - from) * go;
            let there_y = starts_y - (y - ch / 2.);
            let (left, top, side) =
                if room.wide { (0., 0., ch / cw) } else { square_in_card(scenes[i]) };
            let picture = |part: &str, alpha: f32| {
                img(assets::scene(scenes[i], part))
                    .absolute()
                    .object_fit(ObjectFit::Cover)
                    .opacity(alpha)
            };

            let on = running.as_deref() == Some(a.id.as_str()) && going.is_none();
            let starting = going.as_deref() == Some(a.id.as_str());
            let line: SharedString = if on {
                match self.playing_line() {
                    Some(playing) => format!("On now · {playing}").into(),
                    None => "On now".into(),
                }
            } else if starting {
                "Starting…".into()
            } else {
                self.used_devices(a)
            };
            let name = (if room.wide { ch * 0.12 } else { cw * 0.1 }).clamp(20., 42.);
            let small = (cw * 0.05).clamp(14., 19.);
            let foot = 52.;
            cards = cards.child(
                div()
                    .absolute()
                    .left(px(x - cw / 2.))
                    .top(px(y - ch / 2.))
                    .w(px(cw))
                    .h(px(ch))
                    .child(if room.wide {
                        // The scene at the left runs out into the colour the text stands on.
                        let panel = panel(scenes[i]);
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(ch * 0.12))
                            .bg(panel)
                            .opacity(pane)
                            .child(picture("-square", 1.).left_0().top_0().size(px(ch)).rounded(px(ch * 0.12)))
                            .child(
                                div().absolute().top_0().bottom_0().left(px(ch * 0.8)).w(px(ch * 0.2 + 1.)).bg(
                                    gpui::linear_gradient(
                                        90.,
                                        gpui::linear_color_stop(panel.opacity(0.), 0.),
                                        gpui::linear_color_stop(panel, 1.),
                                    ),
                                ),
                            )
                            .into_any_element()
                    } else {
                        picture("", pane).inset_0().size_full().rounded(px(ch * 0.088)).into_any_element()
                    })
                    // It comes in where the card shows the same part, so only that part moves.
                    .when(go > 0., |d| {
                        d.child(
                            picture("-square", alpha * (gone * 7.).min(1.))
                                .left(px(to(left * cw, (cw - STARTING) / 2.)))
                                .top(px(to(top * cw, there_y - STARTING / 2.)))
                                .size(px(to(side * cw, STARTING)))
                                .rounded(px(to(ch * 0.06, STARTING_ROUND))),
                        )
                    })
                    .child(
                        // The picture of the edge is upright; stretched, its corners would show it.
                        if room.wide {
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(ch * 0.12))
                                .border_1()
                                .border_color(white(0.14 + 0.3 * near))
                                .opacity(pane)
                                .into_any_element()
                        } else {
                            img(assets::CARD_EDGE)
                                .absolute()
                                .inset_0()
                                .size_full()
                                .object_fit(ObjectFit::Fill)
                                .opacity(pane)
                                .into_any_element()
                        },
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(if room.wide { ch + 14. } else { 20. * grow }))
                            .right(px(20. * grow))
                            .bottom(px(20. * grow))
                            .opacity(pane)
                            .flex()
                            .flex_col()
                            .items_center()
                            .text_center()
                            .child(
                                div()
                                    .w_full()
                                    .text_size(px(name))
                                    .line_height(relative(1.14))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(gpui::white())
                                    .line_clamp(2)
                                    .text_ellipsis()
                                    .overflow_hidden()
                                    .child(a.name.clone()),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .pt_1()
                                    .flex()
                                    .justify_center()
                                    .items_center()
                                    .gap_2()
                                    .text_size(px(small))
                                    .text_color(white(0.7))
                                    .when(on, |d| d.child(ui::dot(theme::live())))
                                    .when(starting, |d| d.child(ui::dot(theme::warning())))
                                    .child(div().min_w_0().truncate().child(line)),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .pt(px(ch * 0.045))
                                    .flex()
                                    .gap_2()
                                    .child(
                                        div()
                                            // Those at the sides are reached by their small tiles.
                                            .children(picked.then(|| {
                                                let kind =
                                                    if on { Control::Selected } else { Control::Button };
                                                control(&a.name, kind)
                                            }).flatten())
                                            .flex_1()
                                            .h(px(foot * grow))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap_2()
                                            .rounded_full()
                                            .bg(white(0.1 + 0.16 * near))
                                            .border_1()
                                            .border_color(white(0.12 + 0.3 * near))
                                            .text_size(px(17.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(gpui::white())
                                            .child(ui::icon(
                                                if on { "remote" } else { "play" },
                                                19.,
                                                gpui::white(),
                                            ))
                                            .child(if on { "Open remote" } else { "Start" }),
                                    )
                                    .when(on, |d| {
                                        d.child(
                                            div()
                                                .children(control("Power", Control::Button))
                                                .flex_none()
                                                .size(px(foot * grow))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded_full()
                                                .bg(white(0.18))
                                                .border_1()
                                                .border_color(white(0.25))
                                                .child(ui::icon("power", 21., gpui::white())),
                                        )
                                    }),
                            ),
                    ),
            );
        }

        let chrome = come * (1. - gone);
        // Every activity as a small tile, the middle one's in a ring of light.
        let mut tiles = div().absolute().inset_0().opacity(chrome);
        if self.activities.len() > 1 {
            let first = room.tiles_x(at, count);
            for i in 0..count {
                let near = (1. - away(i, at, count).abs()).clamp(0., 1.);
                let side = room.tile * (0.84 + 0.2 * near);
                let x = first + i as f32 * room.tile_step;
                if x < -room.tile || x > w + room.tile {
                    continue;
                }
                tiles = tiles.child(
                    div()
                        .children(control(&format!("Show {}", self.activities[i].name), Control::Button))
                        .absolute()
                        .left(px(x - side / 2.))
                        .top(px(room.tiles_y - side / 2. + (1. - come) * 40.))
                        .size(px(side))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(side * 0.32))
                        .bg(white(0.09 + 0.11 * near))
                        .border_1()
                        .border_color(white(0.12 + 0.6 * near))
                        .child(
                            small(scenes[i], side - 2.)
                            .opacity(0.6 + 0.4 * near),
                        ),
                );
            }
        }

        let step = room.step;
        let (moved, ended) = (cx.entity().downgrade(), cx.entity().downgrade());
        let start = self.home.carousel.pull.clone();
        let surface = press::pull(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(bar))
                .bottom_0(),
            start.clone(),
            move |by, _, cx| {
                moved.update(cx, |this, cx| this.carousel_pulled(f32::from(by.x), step, cx)).ok();
            },
            move |by, _, cx| {
                // Where it went down, unless the system took the touch away.
                let at = start.get().map(|p| (f32::from(p.x), f32::from(p.y)));
                ended
                    .update(cx, |this, cx| {
                        this.carousel_let_go((f32::from(by.x), f32::from(by.y)), at, &room, cx)
                    })
                    .ok();
            },
        );

        let bar_w = w - if w >= 700. { 24. } else { 0. };
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .occlude()
            .bg(gpui::black())
            .text_color(gpui::white())
            .child(backdrop.opacity(if still { 1. } else { 0.4 + 0.6 * ease_out(since / 0.5) }))
            .child(cards)
            .child(tiles)
            .child(surface)
            .child(
                div()
                    .absolute()
                    .top(px(safe_top))
                    .left(px((w - bar_w) / 2.))
                    .w(px(bar_w))
                    // Beside a phone's camera, or its buttons when held sideways.
                    .pl(insets.safe_area.left)
                    .pr(insets.safe_area.right)
                    .opacity(chrome)
                    .child(self.top_bar(true, cx))
                    .children(self.banner())
                    // Without the height for a row of their own they share the bar's.
                    .when(h < 500. && w >= 640., |d| {
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .right(insets.safe_area.right + px(84.))
                                .h(px(52.))
                                .w(px(320.))
                                .flex()
                                .items_center()
                                .child(self.home_segments(cx).flex_1()),
                        )
                    })
                    .when(h >= 500., |d| {
                        d.child(
                            div()
                                .px_4()
                                .pt_2()
                                .flex()
                                .justify_center()
                                .items_center()
                                .gap_2()
                                .child(self.home_segments(cx).flex_1().max_w(px(420.)))
                                .children(self.can_edit().then(|| {
                                    ui::round_button("edit-activity", "sliders", white(0.1), gpui::white())
                                        .size(px(46.))
                                        .border_1()
                                        .border_color(white(0.14))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            haptics::tap();
                                            if let Some(a) = this.carousel_middle() {
                                                let order = a.order.map(|o| o as u8);
                                                this.edit_from_card(
                                                    &a.name,
                                                    Change::Activity { id: a.id, order },
                                                    cx,
                                                );
                                            }
                                        }))
                                })),
                        )
                    }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_pull_settles_on_the_nearest_card() {
        assert_eq!(settles(1., 1.3, 0.1, 5), 1.);
        assert_eq!(settles(1., 1.7, 0.1, 5), 2.);
    }

    #[test]
    fn a_flick_goes_on_and_round() {
        assert_eq!(settles(1., 1.1, 2., 5), 2.);
        assert_eq!(settles(0., -0.2, -2., 5), -1.);
        assert_eq!(card_at(-1., 5), 4);
        assert_eq!(settles(1., 1.2, 4., 2), 1.);
    }

    #[test]
    fn cards_are_the_short_way_round() {
        assert_eq!(away(4, 0., 5), -1.);
        assert_eq!(away(0, 4., 5), 1.);
        assert_eq!(away(1, 0., 2), 1.);
    }

    #[test]
    fn the_ends_give_way_but_hold() {
        assert_eq!(held(2., 4.), 2.);
        assert!(held(-1., 4.) > -0.34 && held(-1., 4.) < 0.);
        assert!(held(9., 4.) < 4.34);
    }
}
