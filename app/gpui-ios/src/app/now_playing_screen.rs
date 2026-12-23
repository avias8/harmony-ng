//! Now playing, over the whole screen of an iPad while an activity runs: the cover, title and
//! position when a device reports them, a large clock when none does. For an iPad that stays on
//! a wall or a table.
//!
//! It opens when an activity starts and comes back two minutes after the last touch. After a while
//! without one it rests: the keys fade, the cover grows into their place and the backdrop sinks
//! to black in a dark room, so it does not light up a home theatre. The first touch only wakes it.
//! While it shows, the iPad stays awake without its status bar.
//!
//! An OLED screen wears where it is lit, and evenly only if the light moves. So at rest everything
//! wanders each minute, the cover and the text change places, the white is warm (blue wears first)
//! and the light is lower the longer nobody touches it. With nothing running, a page left open
//! gives way to a wandering clock on black.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, ObjectFit,
    RenderImage, Rgba, SharedString, Stateful, StyledImage, Window, div, ease_in_out, img, prelude::*,
    px, relative, rgba,
};

use super::{HngApp, Link, Mode, Screen, Tab};
use crate::artwork::{self, Art, Query};
use crate::haptics;
use crate::hub::{NowPlaying, Playback, activity_devices};
use crate::keypad::Key;
use crate::platform_actions::{Control, control};
use crate::text_input::last_edited;
use crate::theme;
use crate::ui;
use crate::wall;

/// Without a touch: the keys fade, and the screen comes back over the remote.
const QUIET: Duration = Duration::from_secs(12);
const RETURN: Duration = Duration::from_secs(120);
/// A Hub not heard from for this long may have turned everything off.
const UNHEARD: Duration = Duration::from_secs(900);
/// A look-up that failed (no internet) is tried again after this.
const RETRY: Duration = Duration::from_secs(60);
/// How long it takes to rest, and to wake.
const REST: f32 = 2.4;
const WAKE: f32 = 0.35;
/// The keys' height with the space above them, in one row and in two.
const KEYS: (f32, f32) = (96., 172.);
/// Room for all keys in one row.
const ONE_ROW: f32 = 760.;
/// The question's height with the space above it.
const QUESTION: f32 = 122.;
/// Shorter items say no time they end at.
const LONG: f64 = 600.;
/// How often the cover and the text change places at rest, and how long that takes.
const TURN: Duration = Duration::from_secs(600);
const TURNING: f32 = 2.4;
/// Everything glides to its next place in this many seconds at the start of a minute.
const GLIDE: f32 = 4.;
/// With nothing running, a page left open this long gives way to the clock.
const LEFT_OPEN: Duration = Duration::from_secs(300);
/// Paused this long at rest, an item gives way to the clock.
const PAUSED: Duration = Duration::from_secs(900);
/// The most light a cover gives at rest, as a share of a white one's.
const COVER_LIGHT: f32 = 0.18;
/// Covers kept, for going back and forth between items.
const KEPT: usize = 4;

pub(super) struct NowPlayingScreen {
    /// The space inside the safe area.
    pub(super) size: (f32, f32),
    /// The sidebar's width in this window (`ipad.rs`), 0 without one.
    pub(super) sidebar: f32,
    open: bool,
    touched: Instant,
    /// How far it has come to rest, 0 to 1, and when that last moved.
    rest: f32,
    moved: Instant,
    /// Whether the cover and text have changed places, and since when.
    turned: bool,
    turned_at: Instant,
    turning: bool,
    paused: Option<Instant>,
    /// UIKit's own sheet lies over the app (the Device library).
    pub(super) native_sheet: bool,
    /// What the Hub last said plays.
    reported: NowPlaying,
    allowed: Option<bool>,
    /// What was looked up, the newest last. `None`: there is no cover.
    covers: Vec<(Vec<Query>, Option<Arc<Art>>)>,
    looking: Option<Vec<Query>>,
    failed: Option<(Vec<Query>, Instant)>,
    glows: HashMap<&'static str, Arc<RenderImage>>,
    /// The backdrop shown and the one it fades in over.
    backdrops: (Option<Arc<RenderImage>>, Option<Arc<RenderImage>>),
}

impl NowPlayingScreen {
    pub(super) fn new() -> Self {
        Self {
            size: (0., 0.),
            sidebar: 0.,
            open: false,
            touched: Instant::now(),
            rest: 0.,
            moved: Instant::now(),
            turned: false,
            turned_at: Instant::now(),
            turning: false,
            paused: None,
            native_sheet: false,
            reported: NowPlaying::default(),
            allowed: artwork::allowed(),
            covers: Vec::new(),
            looking: None,
            failed: None,
            glows: HashMap::new(),
            backdrops: (None, None),
        }
    }

    /// An iPad's window with room for it; not a phone, even one that unfolds, nor a narrow window
    /// beside another app.
    fn fits(&self) -> bool {
        wall::is_ipad() && self.size.0.min(self.size.1) >= 560.
    }
}

pub(super) struct Summary {
    pub title: String,
    pub detail: String,
    /// How far it is, 0 to 1.
    pub progress: Option<f32>,
    pub accent: Option<Hsla>,
    /// The cover, and its width for each unit of height.
    pub art: Option<(Arc<RenderImage>, f32)>,
}

/// `rest` after `seconds` more on the way to resting or waking.
fn towards(rest: f32, quiet: bool, seconds: f32) -> f32 {
    if quiet { (rest + seconds / REST).min(1.) } else { (rest - seconds / WAKE).max(0.) }
}

/// How black the veil over the backdrop is: awake and at rest, for a screen's brightness.
fn veil(brightness: f32, rest: f32) -> f32 {
    let lit = ((brightness - 0.25) / 0.45).clamp(0., 1.);
    let (awake, resting) = (0.5 - 0.5 * lit, 1. - 0.4 * lit);
    awake + (resting - awake) * rest
}

/// A cover's opacity at rest: a pale one is dimmed to the light of a dark one.
fn cover_level(light: f32) -> f32 {
    (COVER_LIGHT / light.max(0.001)).powf(1. / 2.2).clamp(0.62, 1.)
}

/// The light left at rest, `minutes` after the last touch.
fn dimmed(minutes: f32, brightness: f32) -> f32 {
    let least = if brightness > 0.5 { 0.6 } else { 0.45 };
    0.8 - (0.8 - least) * ((minutes - 5.) / 25.).clamp(0., 1.)
}

/// Where in its room everything is at rest, -1 to 1 each way. The two paths take 34 and 21
/// minutes, so it is half a day before they repeat.
fn wander(minute: u64) -> (f32, f32) {
    // A triangle rather than a sine, which would linger at the edges.
    let path = |period: u64, start: u64| {
        let at = ((minute + start) % period) as f32 / period as f32;
        1. - 4. * (at - 0.5).abs()
    };
    (path(34, 8), path(21, 5))
}

/// The height left free at rest for the cover and text to wander in. Upright, the cover stays over
/// the middle of the screen when it changes places with the text, so it needs more.
fn resting_room(w: f32, h: f32) -> f32 {
    if w > h { h * 0.07 } else { h * 0.1 }
}

/// `wander`, gliding over the first seconds of each minute.
fn wandering(seconds: f32) -> (f32, f32) {
    let minute = (seconds / 60.) as u64;
    let (from, to) = (wander(minute.saturating_sub(1)), wander(minute));
    let t = ease_in_out(((seconds % 60.) / GLIDE).min(1.));
    (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
}

/// White awake; at rest warmer, with less of the blue that wears first.
fn lamp(rest: f32) -> Hsla {
    Rgba { r: 1., g: 1. - 0.08 * rest, b: 1. - 0.22 * rest, a: 1. }.into()
}

/// The colour an activity glows in without a cover.
fn tint(icon: &str) -> u32 {
    match icon {
        "game" => 0x1f8f68,
        "movie" => 0x6a48c8,
        "music" => 0xc25340,
        _ => 0x1c78b8,
    }
}

/// `1:02:09` or `4:05`
pub(super) fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    match s / 3600 {
        0 => format!("{}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

/// Title, line under it and a quieter third, whichever way round an episode was reported.
fn lines(n: &NowPlaying) -> (String, String, String) {
    match n.episode() {
        Some(e) => {
            let number = format!("Season {}, Episode {}", e.season, e.number);
            if e.name.is_empty() {
                (e.series, number, String::new())
            } else {
                (e.series, e.name, number)
            }
        }
        None => {
            let album = if n.album == n.title { String::new() } else { n.album.clone() };
            (n.title.clone(), n.artist.clone(), album)
        }
    }
}

/// A large title that still fits when it is long.
fn title_size(width: f32, title: &str) -> f32 {
    let full = (width / 8.2).clamp(34., 88.);
    let by_length = match title.chars().count() {
        0..=16 => 1.,
        17..=32 => 0.8,
        33..=60 => 0.62,
        _ => 0.5,
    };
    (full * by_length).max(28.)
}

/// Room for the cover in portrait: what the header, the text and what is `below` it leave, the
/// text's lines guessed from its length.
fn portrait_cover(h: f32, text_w: f32, title: &str, second: &str, below: f32) -> f32 {
    let size = title_size(text_w, title);
    let lines = |text: &str, size: f32, most: f32| {
        (text.chars().count() as f32 * size * 0.58 / text_w).ceil().min(most)
    };
    let second_size = (size * 0.48).clamp(22., 32.);
    let text = 36. + lines(title, size, 3.) * size * 1.12
        + 12. + lines(second, second_size, 2.) * second_size * 1.25
        + 28. // the third line
        + 72. // the progress line
        + below;
    (h - 168. - text).min(h * 0.52).max(140.)
}

fn faint(alpha: u32) -> Hsla {
    rgba(0xffffff00 | alpha).into()
}

impl HngApp {
    pub(super) fn now_playing_shown(&self) -> bool {
        (self.now.open && self.now_playing_possible()) || self.left_open()
    }

    /// Any page left open, unless an activity's own screen takes over. The iPad locks as its owner
    /// set it, and one that never does would show the same page for days.
    fn left_open(&self) -> bool {
        self.now.fits()
            && self.screen != Screen::Loading
            && (self.screen != Screen::Remote || self.running_activity().is_none())
            && !self.now.native_sheet
            && self.sheet.is_none()
            && self.home.editor.is_none()
            && self.pending.is_none()
            && self.mode != Mode::Keyboard
            && self.held.is_none()
            && self.now.touched.elapsed() >= LEFT_OPEN
            && last_edited().is_none_or(|at| at.elapsed() >= LEFT_OPEN)
    }

    /// Whether an activity runs, as far as the Hub still says so. The other pages do not follow it,
    /// and what it said before they opened must not keep the iPad awake for days.
    fn running_for_sure(&self) -> bool {
        self.screen == Screen::Remote
            && !matches!(self.link, Link::Lost(since) if since.elapsed() >= UNHEARD)
            && self.running_activity().is_some()
    }

    /// The remote's own small card of what plays (`ipad.rs`).
    pub(super) fn card_shown(&self) -> bool {
        wall::is_ipad()
            && self.screen == Screen::Remote
            && !self.home_open
            && self.tab == Tab::Activity
            && self.device_page.is_none()
            && self.running_activity().is_some()
    }

    fn now_playing_possible(&self) -> bool {
        self.now.fits()
            && self.screen == Screen::Remote
            && !self.now.native_sheet
            && self.sheet.is_none()
            && self.home.editor.is_none()
            && self.current.state == 2
            && self.pending.is_none()
            && self.running_activity().is_some()
    }

    /// What the running activity plays: what the Hub resolved, else a Home Assistant player's.
    pub(super) fn media(&self) -> Option<NowPlaying> {
        if self.now.reported.has_media() {
            return Some(self.now.reported.clone());
        }
        let activity = self.running_activity()?;
        activity.device_ids.iter().find_map(|id| self.now_players.get(id)).cloned()
    }

    pub(super) fn now_playing_reported(&mut self, n: NowPlaying, cx: &mut Context<Self>) {
        self.now.reported = n;
        self.find_cover(cx);
    }

    /// Asks the Hub once, when the event stream comes up: the stream only says what changes.
    pub(super) fn read_now_playing(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.tasks.push(cx.spawn(async move |this, cx| {
            let asked = cx.background_spawn(async move { hub.now_playing() }).await;
            // An older Hub has no answer, and the screen then shows the clock.
            let n = asked.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.now_playing_reported(n, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn now_playing_touched(&mut self) {
        self.now.touched = Instant::now();
    }

    pub(super) fn leave_now_playing(&mut self) {
        self.now.open = false;
        self.now.reported = NowPlaying::default();
        // The task that would have finished it goes with the Hub.
        self.now.looking = None;
        self.now.native_sheet = false;
        self.now_players.clear();
        wall::keep_awake(false);
        wall::whole_screen(false);
    }

    pub(super) fn open_now_playing(&mut self, cx: &mut Context<Self>) {
        self.now.open = true;
        self.now_playing_touched();
        self.now.rest = 0.;
        wall::whole_screen(self.now_playing_shown());
        // Its keys are the activity's, not those of a device page left open.
        self.tab = Tab::Activity;
        self.device_page = None;
        self.mode = Mode::Buttons;
        self.refresh_keymap();
        self.find_cover(cx);
        cx.notify();
    }

    fn hide_now_playing(&mut self) {
        self.now.open = false;
        // At once: what shows next lays itself out below the status bar.
        wall::whole_screen(false);
    }

    fn close_now_playing(&mut self, home: bool, cx: &mut Context<Self>) {
        haptics::tap();
        self.hide_now_playing();
        self.home_open = home;
        cx.notify();
    }

    /// The running activity changed: open over a new one, and go home when everything is off.
    pub(super) fn now_playing_activity(&mut self, started: bool, cx: &mut Context<Self>) {
        if started {
            self.open_now_playing(cx);
        } else if self.current.running_id().is_none() && self.now.open {
            self.hide_now_playing();
            self.home_open = true;
        }
    }

    /// Once a second: the position and clock move on, and an untouched remote gives way.
    pub(super) fn now_playing_tick(&mut self, cx: &mut Context<Self>) {
        let shown = self.now_playing_shown();
        if self.media().is_some_and(|m| m.state == Playback::Paused) {
            self.now.paused.get_or_insert_with(Instant::now);
        } else {
            self.now.paused = None;
        }
        wall::keep_awake(shown && self.running_for_sure());
        if !shown {
            self.now.rest = 0.;
        }
        if shown || self.card_shown() {
            self.find_cover(cx);
            cx.notify();
        }
        if shown {
            // It has the screen already.
        } else if self.now_playing_possible()
            && self.mode != Mode::Keyboard
            && self.held.is_none()
            && self.now.touched.elapsed() >= RETURN
        {
            self.open_now_playing(cx);
            // It came by itself, so nobody is looking for its keys.
            self.now.touched = Instant::now().checked_sub(QUIET).unwrap_or_else(Instant::now);
            self.now.rest = 1.;
        }
    }

    fn find_cover(&mut self, cx: &mut Context<Self>) {
        if self.now.allowed != Some(true) || !(self.now_playing_shown() || self.card_shown()) || self.now.looking.is_some() {
            return;
        }
        let Some(media) = self.media() else { return };
        let queries = artwork::queries(&media);
        let failed = |(q, at): &(Vec<Query>, Instant)| *q == queries && at.elapsed() < RETRY;
        if queries.is_empty()
            || self.now.covers.iter().any(|(q, _)| *q == queries)
            || self.now.failed.as_ref().is_some_and(failed)
        {
            return;
        }
        self.now.looking = Some(queries.clone());
        self.tasks.push(cx.spawn(async move |this, cx| {
            let asked = queries.clone();
            let found = cx.background_spawn(async move { artwork::find(&asked) }).await;
            this.update(cx, |this, cx| {
                this.now.looking = None;
                match found {
                    Ok(art) => {
                        this.now.covers.push((queries, art.map(Arc::new)));
                        if this.now.covers.len() > KEPT
                            && let Some(old) = this.now.covers.remove(0).1
                        {
                            // Off the GPU too: this screen may run for months.
                            cx.drop_image(old.cover.clone(), None);
                            cx.drop_image(old.backdrop.clone(), None);
                        }
                    }
                    Err(e) => {
                        log::info!("cover art: {e}");
                        this.now.failed = Some((queries, Instant::now()));
                    }
                }
                // Something else may have started meanwhile.
                this.find_cover(cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// The Hub page's row for it, where this screen can show: what it says, and whether it is on.
    pub(super) fn cover_art_setting(&self) -> Option<(&'static str, bool)> {
        self.now.fits().then_some(if self.now.allowed == Some(true) {
            ("On. Titles that play are looked up with Apple and TVmaze", true)
        } else {
            ("Off. Look up what plays with Apple and TVmaze", false)
        })
    }

    pub(super) fn allow_covers(&mut self, on: bool, cx: &mut Context<Self>) {
        haptics::tap();
        artwork::allow(on);
        self.now.allowed = Some(on);
        self.find_cover(cx);
        cx.notify();
    }

    fn cover(&self, media: &NowPlaying) -> Option<Arc<Art>> {
        if self.now.allowed != Some(true) {
            return None;
        }
        let queries = artwork::queries(media);
        let (_, art) = self.now.covers.iter().find(|(q, _)| *q == queries)?;
        art.clone()
    }

    /// What the remote's card shows of it.
    pub(super) fn now_summary(&self) -> Option<Summary> {
        let media = self.media()?;
        let art = self.cover(&media);
        let (title, second, third) = lines(&media);
        let detail = [second, third, media.app.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .take(2)
            .collect::<Vec<_>>()
            .join("  ·  ");
        Some(Summary {
            title,
            detail,
            progress: (media.duration > 0.)
                .then(|| (media.position() / media.duration).clamp(0., 1.) as f32),
            accent: art.as_ref().map(|a| a.accent),
            art: art.map(|a| (a.cover.clone(), a.aspect.clamp(0.5, 1.9))),
        })
    }

    /// What plays, in one line for a phone's remote and overview.
    pub(super) fn playing_line(&self) -> Option<SharedString> {
        let media = self.media().filter(|m| m.state == Playback::Playing)?;
        let (title, second, _) = lines(&media);
        Some(if second.is_empty() { title } else { format!("{title} · {second}") }.into())
    }

    // ---- View -----------------------------------------------------------------------------------

    pub(super) fn now_playing_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let activity = self.running_activity().filter(|_| self.running_for_sure()).cloned();
        let name = activity.as_ref().map(|a| a.name.clone()).unwrap_or_default();
        let icon = activity.as_ref().map_or("tv", ui::activity_icon);
        let forgotten = self.now.paused.is_some_and(|at| at.elapsed() >= PAUSED)
            && self.now.touched.elapsed() >= QUIET;
        let media = self.media().filter(|_| activity.is_some() && !forgotten);
        let art = media.as_ref().and_then(|m| self.cover(m));
        let quiet = self.now.touched.elapsed() >= QUIET;
        // A frame's worth at a time: the last one may be long ago.
        let seconds = self.now.moved.elapsed().as_secs_f32().min(0.05);
        self.now.moved = Instant::now();
        self.now.rest = towards(self.now.rest, quiet, seconds);
        if self.now.rest != if quiet { 1. } else { 0. } {
            window.request_animation_frame();
        }
        let rest = ease_in_out(self.now.rest);
        // The keys are gone before the cover and text move into their place.
        let faded = (rest / 0.4).min(1.);
        let grown = ((rest - 0.4) / 0.6).max(0.);

        if media.is_some() && quiet && self.now.rest == 1. && self.now.turned_at.elapsed() >= TURN {
            self.now.turning = true;
            self.now.turned_at = Instant::now();
        }
        // Out, to the other side, and in again.
        let mut present = 1.;
        if self.now.turning {
            let t = self.now.turned_at.elapsed().as_secs_f32() / TURNING;
            if t >= 0.5 {
                self.now.turned = !self.now.turned;
                self.now.turning = false;
                self.now.turned_at = Instant::now();
            }
            present = (1. - 2. * t).clamp(0., 1.);
            window.request_animation_frame();
        } else if self.now.turned_at.elapsed().as_secs_f32() < TURNING / 2. {
            present = self.now.turned_at.elapsed().as_secs_f32() * 2. / TURNING;
            window.request_animation_frame();
        }
        let turned = self.now.turned;
        let since = self.epoch.elapsed().as_secs_f32();
        if rest > 0. && since % 60. < GLIDE {
            window.request_animation_frame();
        }
        let place = wandering(since);
        let untouched = self.now.touched.elapsed().as_secs_f32() / 60.;
        let light = (1. + (dimmed(untouched, wall::brightness()) - 1.) * rest) * present;

        let backdrop = match &art {
            Some(art) => Some(art.backdrop.clone()),
            None => {
                if !self.now.glows.contains_key(icon)
                    && let Some(glow) = artwork::glow(tint(icon))
                {
                    self.now.glows.insert(icon, glow);
                }
                self.now.glows.get(icon).cloned()
            }
        };
        if self.now.backdrops.0 != backdrop {
            let before = std::mem::replace(&mut self.now.backdrops.0, backdrop.clone());
            self.now.backdrops.1 = before;
        }
        // Larger than the screen, and drifting so slowly that a step each second does not show.
        let at = self.epoch.elapsed().as_secs() as f32;
        let (sway_x, sway_y) = ((at / 41.).sin() * 0.09, (at / 59.).cos() * 0.09);
        let full = |image: Arc<RenderImage>| {
            img(image)
                .absolute()
                .left(relative(sway_x - 0.1))
                .top(relative(sway_y - 0.1))
                .w(relative(1.2))
                .h(relative(1.2))
                .object_fit(ObjectFit::Cover)
        };

        let insets = window.insets().safe_area;
        let (w, h) = self.now.size;
        let pad = (w * 0.05).clamp(32., 72.);
        let inner = w - pad * 2.;
        let keys = if inner >= ONE_ROW { KEYS.0 } else { KEYS.1 } * (1. - grown);
        let middle = match &media {
            Some(media) => {
                self.media_view(media, art.as_deref(), icon, (inner, h), keys, (faded, grown), cx)
            }
            None => self.idle_view(icon, &name, (inner, h), place, (faded, grown)),
        };
        // The clock has room of its own to wander in; the cover and text have the margins, and what
        // `resting_room` keeps free above and below them.
        let (dx, dy, further) = match &media {
            Some(_) => (
                place.0 * pad * 0.7 * grown,
                place.1 * 16. * grown,
                place.1 * (resting_room(inner, h) / 2. - 12.) * grown,
            ),
            None => (0., 0., 0.),
        };
        let veil = veil(wall::brightness(), rest);
        // In a window, iPadOS shows its buttons over the top left corner for a moment after a touch
        // near them, also without the status bar.
        #[cfg(target_os = "ios")]
        let clear = {
            let inset = f32::from(gpui_platform_ios::ios::window_controls_inset());
            if inset > 0. { (inset + 16. - pad).max(0.) } else { 0. }
        };
        #[cfg(not(target_os = "ios"))]
        let clear = 0.;
        let header = div()
            .opacity(1. - 0.3 * grown)
            .pl(px(clear * (1. - grown)))
            .flex()
            .when(turned, |d| d.flex_row_reverse())
            .items_center()
            .justify_between()
            .h(px(44.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .min_w_0()
                    .text_color(faint(0xb8))
                    .text_size(px(19.))
                    .font_weight(FontWeight::MEDIUM)
                    // Without media the activity is the headline already.
                    .when(media.is_some(), |d| {
                        d.child(ui::icon(icon, 22., faint(0xb8)))
                            .child(div().truncate().child(name.clone()))
                    }),
            )
            .when(media.is_some(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(px(24.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(faint(0xd8))
                        .child(wall::time()),
                )
            });

        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(theme::canvas())
            .text_color(lamp(rest))
            .children(self.now.backdrops.1.clone().map(full))
            .children(backdrop.map(|image| {
                let id = SharedString::from(format!("backdrop-{:?}", image.id));
                full(image).with_animation(
                    id,
                    Animation::new(Duration::from_millis(1200)).with_easing(ease_in_out),
                    |el, t| el.opacity(t),
                )
            }))
            .child(div().absolute().inset_0().bg(gpui::black().opacity(veil)))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .opacity(light)
                    .pt(insets.top + px(12.))
                    .pb(insets.bottom + px(20.))
                    .pl(insets.left + px(pad))
                    .pr(insets.right + px(pad))
                    .child(
                        div()
                            .size_full()
                            .relative()
                            .left(px(dx))
                            .top(px(dy))
                            .flex()
                            .flex_col()
                            .child(header)
                            .child(middle.flex_1().min_h_0().relative().top(px(further)))
                            .child(div().flex_none().h(px(keys)))
                            .when(activity.is_some() && faded < 1., |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .bottom_0()
                                        .left_0()
                                        .right_0()
                                        .opacity(1. - faded)
                                        .child(self.chrome(inner, cx)),
                                )
                            }),
                    ),
            )
            // The first touch only wakes the keys, wherever it lands.
            .when(quiet, |d| {
                d.child(
                    div()
                        .id("wake")
                        .children(control("Show controls", Control::Button))
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.now_playing_touched();
                            cx.notify();
                        })),
                )
            })
    }

    fn media_view(
        &self,
        media: &NowPlaying,
        art: Option<&Art>,
        icon: &'static str,
        (w, h): (f32, f32),
        keys: f32,
        (faded, grown): (f32, f32),
        cx: &mut Context<Self>,
    ) -> Div {
        let wide = w > h;
        let (title, second, third) = lines(media);
        let asking = art.is_none()
            && self.now.allowed.is_none()
            && !artwork::queries(media).is_empty();
        let question = if asking { QUESTION * (1. - grown) } else { 0. };
        let room = resting_room(w, h) * grown;
        // The largest box the cover may take, then the cover's own shape in it.
        let (box_w, box_h) = if wide {
            (w * (0.45 + 0.03 * grown), (h - 150. - keys - room).max(180.))
        } else {
            (w * 0.78, portrait_cover(h, w * 0.9, &title, &second, keys + question + room))
        };
        let aspect = art.map_or(1., |a| a.aspect.clamp(0.5, 1.9));
        let (art_w, art_h) = if box_w / aspect <= box_h {
            (box_w, box_w / aspect)
        } else {
            (box_h * aspect, box_h)
        };
        let accent = art.map_or_else(theme::accent, |a| a.accent);
        let frame = div()
            .flex_none()
            .w(px(art_w))
            .h(px(art_h))
            .rounded(px(22.));
        let cover: AnyElement = match art {
            Some(art) => {
                let id = SharedString::from(format!("cover-{:?}", art.cover.id));
                frame
                    .shadow(vec![
                        // Its own light on the wall behind it.
                        gpui::BoxShadow::new(px(0.), px(0.), accent.opacity(0.2 + 0.16 * grown))
                            // Closer at rest, so that more of the screen is off.
                            .blur_radius(px(150. - 70. * grown)),
                        gpui::BoxShadow::new(px(0.), px(24.), gpui::hsla(0., 0., 0., 0.5))
                            .blur_radius(px(60.)),
                    ])
                    .child(
                        img(art.cover.clone())
                            .size_full()
                            .opacity(1. + (cover_level(art.light) - 1.) * grown)
                            .rounded(px(22.))
                            .object_fit(ObjectFit::Cover),
                    )
                    .with_animation(
                        id,
                        Animation::new(Duration::from_millis(900)).with_easing(ease_in_out),
                        |el, t| el.opacity(t),
                    )
                    .into_any_element()
            }
            None => frame
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(faint(0x1c))
                .bg(faint(0x0f))
                .child(ui::icon(icon, art_w * 0.34, faint(0x8c - (80. * grown) as u32)))
                .into_any_element(),
        };

        let text_w = if wide { w - art_w - 56. } else { w * 0.9 };
        let state = match media.state {
            Playback::Paused => Some("Paused"),
            Playback::Loading => Some("Loading"),
            _ => None,
        };
        let source = [state.unwrap_or_default(), media.app.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("  ·  ");
        let size = title_size(text_w, &title);
        let text = div()
            .w(px(text_w))
            .flex()
            .flex_col()
            .when(!wide, |d| d.items_center().text_center())
            .when(!source.is_empty(), |d| {
                d.child(
                    div()
                        .pb_3()
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(accent)
                        .child(source),
                )
            })
            .child(
                div()
                    .w_full()
                    .text_size(px(size))
                    .line_height(relative(1.12))
                    .font_weight(FontWeight::BOLD)
                    .line_clamp(3)
                    .child(title),
            )
            .when(!second.is_empty(), |d| {
                d.child(
                    div()
                        .w_full()
                        .pt_3()
                        .text_size(px((size * 0.48).clamp(22., 32.)))
                        .line_height(relative(1.25))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(faint(0xd8))
                        .line_clamp(2)
                        .child(second),
                )
            })
            .when(!third.is_empty(), |d| {
                d.child(
                    div()
                        .w_full()
                        .pt_1()
                        .text_size(px(19.))
                        .text_color(faint(0xa0))
                        .truncate()
                        .child(third),
                )
            })
            .child(self.progress(media, accent))
            .when(asking, |d| {
                d.child(
                    div()
                        .h(px(question))
                        .overflow_hidden()
                        .opacity(1. - faded)
                        .child(self.ask_for_covers(wide, cx)),
                )
            });
        div()
            .flex()
            .items_center()
            .justify_center()
            .when(wide, |d| d.gap(px(56.)))
            .when(wide && self.now.turned, |d| d.flex_row_reverse())
            .when(!wide, |d| d.flex_col().gap(px(44.)))
            .when(!wide && self.now.turned, |d| d.flex_col_reverse())
            .child(cover)
            .child(text)
    }

    fn progress(&self, media: &NowPlaying, accent: Hsla) -> Div {
        let at = media.position();
        if media.duration <= 0. {
            return div().w_full();
        }
        let left = media.duration - at;
        let ends = (media.state == Playback::Playing && media.duration >= LONG && left > 0.)
            .then(|| format!("Ends at {}", wall::time_in(left)));
        let time = |text: String| div().text_size(px(17.)).text_color(faint(0xb0)).child(text);
        div()
            .w_full()
            .pt_8()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div().w_full().h(px(6.)).rounded_full().bg(faint(0x2c)).child(
                    div()
                        .h_full()
                        .min_w(px(6.))
                        .w(relative((at / media.duration).clamp(0., 1.) as f32))
                        .rounded_full()
                        .bg(accent),
                ),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(time(clock(at)))
                    .children(ends.map(time))
                    .child(time(format!("-{}", clock(left)))),
            )
    }

    /// Once: the title would leave the home network, so the person says whether it may.
    fn ask_for_covers(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        div()
            .pt_8()
            .flex()
            .flex_col()
            .gap_3()
            .when(!wide, |d| d.items_center())
            .child(
                div()
                    .text_size(px(16.))
                    .text_color(faint(0xb0))
                    .child("Show cover art? Titles are looked up with Apple and TVmaze."),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(glass("covers-on", "Show covers").on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.allow_covers(true, cx)),
                    ))
                    .child(glass("covers-off", "No thanks").on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.allow_covers(false, cx)),
                    )),
            )
    }

    /// Nothing reports what plays: the time, as large as fits, and what is on.
    fn idle_view(&self, icon: &'static str, name: &str, (w, h): (f32, f32),
        place: (f32, f32), (faded, grown): (f32, f32)) -> Div {
        let devices = self
            .running_activity()
            .map(|a| activity_devices(a, &self.devices))
            .unwrap_or_default();
        let names = devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join("  ·  ");
        let time = wall::time();
        let (before, digits, after) = wall::time_parts(&time);
        let half = !(before.is_empty() && after.is_empty());
        // Smaller at rest: it needs room to move.
        let size = (w * if half { 0.36 } else { 0.38 }).min(h * 0.42) * (1. - 0.3 * grown);
        let wide = size
            * (digits.chars().map(|c| if c.is_numeric() { 0.62 } else { 0.3 }).sum::<f32>()
                + if half { 0.32 } else { 0. });
        let high = size + 150.;
        let room = |all: f32, taken: f32| ((all - taken) / 2.).max(0.) * grown;
        let (dx, dy) = (place.0 * room(w, wide), place.1 * room(h - 76., high));
        let small = |text: &str| {
            div()
                .flex_none()
                .text_size(px(size * 0.15))
                .font_weight(FontWeight::MEDIUM)
                .text_color(faint(0x9c))
                .child(text.to_owned())
        };
        div()
            .relative()
            .left(px(dx))
            .top(px(dy))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_center()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(size * 0.05))
                    .when(!before.is_empty(), |d| d.child(small(before)))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(size))
                            .line_height(relative(1.))
                            .font_weight(FontWeight::EXTRA_LIGHT)
                            .child(digits.to_owned()),
                    )
                    .when(!after.is_empty(), |d| d.child(small(after))),
            )
            .child(
                div()
                    .text_size(px((size * 0.12).clamp(24., 38.)))
                    .text_color(faint(0xb8))
                    .child(wall::date()),
            )
            .when(!name.is_empty(), |d| {
                d.child(
                    div()
                        .pt(px(h * 0.06 * (1. - 0.5 * grown)))
                        .max_w(px(w * 0.9))
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(ui::icon(icon, 26., faint(0xb8)))
                        .child(
                            div()
                                .text_size(px(26.))
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(name.to_owned()),
                        ),
                )
                .child(
                    div()
                        .pt_2()
                        .max_w(px(w * 0.8))
                        .opacity(1. - faded)
                        .text_size(px(18.))
                        .text_color(faint(0xa0))
                        .truncate()
                        .child(names),
                )
            })
    }

    /// The keys along the bottom.
    fn chrome(&mut self, w: f32, cx: &mut Context<Self>) -> Div {
        // With nothing reported it may be either, so the key says Play.
        let playing = self.media().is_some_and(|m| m.state != Playback::Paused);
        // One key: the one that changes what is so, else whichever the activity has.
        let (first, other) = if playing { (Key::Pause, Key::Play) } else { (Key::Play, Key::Pause) };
        let play = if self.keymap.binding(first).is_some() { first } else { other };
        let play_icon = if playing { "pause" } else { "play" };

        let mut transport = div().flex().items_center().gap_4();
        for (key, icon, size) in [
            (Key::Rewind, "rewind", 60.),
            (play, play_icon, 76.),
            (Key::FastForward, "forward", 60.),
        ] {
            if self.keymap.binding(key).is_some() {
                transport = transport.child(self.glass_key(key, icon, size, cx));
            }
        }
        let mut volume = div().flex().items_center().gap_3();
        for (key, icon) in
            [(Key::VolumeDown, "minus"), (Key::Mute, "mute"), (Key::VolumeUp, "plus")]
        {
            if self.keymap.binding(key).is_some() {
                volume = volume.child(self.glass_key(key, icon, 56., cx));
            }
        }
        let places = div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                glass_button("now-home", "home", "Home")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.close_now_playing(true, cx)
                    })),
            )
            .child(glass_button("now-remote", "remote", "Remote").on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| this.close_now_playing(false, cx),
            )))
            .child(glass_button("now-off", "power", "Turn off").on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    haptics::tap();
                    this.hide_now_playing();
                    this.home_open = true;
                    this.power_off(cx)
                },
            )));
        let row = if w >= ONE_ROW {
            div()
                .flex()
                .items_center()
                .child(div().flex_1().flex().child(places))
                .child(transport)
                .child(div().flex_1().flex().justify_end().child(volume))
        } else {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_5()
                .child(transport)
                .child(div().w_full().flex().justify_between().child(places).child(volume))
        };
        row.min_h(px(76.))
    }

    fn glass_key(
        &self,
        key: Key,
        icon: &'static str,
        size: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let el = div()
            .size(px(size))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(faint(0x1c))
            .child(ui::icon(icon, size * 0.42, gpui::white()));
        self.wire(el, key, |d| d.bg(faint(0x48)), cx)
    }
}

fn glass(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .children(control(label, Control::Button))
        .h(px(48.))
        .px_5()
        .flex()
        .items_center()
        .rounded_full()
        .bg(faint(0x1c))
        .text_size(px(17.))
        .font_weight(FontWeight::MEDIUM)
        .active(|s| s.bg(faint(0x48)))
        .child(label)
}

fn glass_button(id: &'static str, icon: &'static str, name: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .children(control(name, Control::Button))
        .size(px(56.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(faint(0x1c))
        .active(|s| s.bg(faint(0x48)))
        .child(ui::icon(icon, 24., gpui::white()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_lines() {
        assert_eq!(clock(245.9), "4:05");
        assert_eq!(clock(3729.), "1:02:09");
        assert_eq!(clock(-3.), "0:00");
        let n = NowPlaying {
            title: "Woe's Hollow".into(),
            artist: "Severance S2E4".into(),
            ..Default::default()
        };
        let (title, second, third) = lines(&n);
        assert_eq!((title.as_str(), second.as_str()), ("Severance", "Woe's Hollow"));
        assert_eq!(third, "Season 2, Episode 4");
        let plain = portrait_cover(1150., 680., "Severance", "Woe's Hollow", KEYS.1);
        assert!(plain > 480., "{plain}");
        let asking = portrait_cover(1150., 680., "Severance", "Woe's Hollow", KEYS.1 + QUESTION);
        assert!((300. ..plain).contains(&asking), "{asking}");
        let resting = portrait_cover(1150., 680., "Severance", "Woe's Hollow", 0.);
        assert!(resting > plain, "{resting}");
        assert!(title_size(500., "Dune") > title_size(500., "A much longer title than that one"));
    }

    #[test]
    fn wanders_everywhere_and_dims() {
        let places: Vec<_> = (0..34 * 21).map(wander).collect();
        for (x, y) in [(-0.6, -0.6), (-0.6, 0.6), (0.6, -0.6), (0.6, 0.6), (0., 0.)] {
            assert!(places.iter().any(|p| (p.0 - x).abs() < 0.2 && (p.1 - y).abs() < 0.2));
        }
        assert!(places.iter().all(|p| p.0.abs() <= 1. && p.1.abs() <= 1.));
        assert_eq!(wandering(119.), wander(1));
        assert_eq!(wandering(120.), wander(1));
        assert!(dimmed(0., 0.2) > dimmed(20., 0.2) && dimmed(20., 0.2) > dimmed(600., 0.2));
        assert!(dimmed(600., 0.9) > dimmed(600., 0.2) && dimmed(600., 0.2) > 0.4);
        assert_eq!(cover_level(0.05), 1.);
        assert!(cover_level(0.5) < cover_level(0.2));
        assert_eq!(veil(0.1, 1.), 1.);
    }

    #[test]
    fn rests_slowly_and_darkest_in_a_dark_room() {
        assert!(towards(0., true, 0.05) < towards(1., false, 0.05));
        assert_eq!(towards(0.99, true, 1.), 1.);
        assert_eq!(towards(0.01, false, 1.), 0.);
        assert_eq!(veil(1., 0.), 0.);
        assert!(veil(1., 1.) < veil(0.1, 1.));
        assert!(veil(0.1, 0.) < veil(0.1, 1.));
    }
}
