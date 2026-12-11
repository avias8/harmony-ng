//! The Touchpad tab: a surface that turns swipes into arrow presses and a tap into OK, the way a
//! Siri Remote's touch surface moves the focus on an Apple TV. Every `STEP` points of travel is
//! one arrow; a quick flick keeps going a few more (coasting); a short touch that barely moves is
//! OK. It sends the activity's own arrow and OK keys, so it works with an infrared Apple TV as
//! well as one the Hub reaches over Bluetooth.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, TouchDragEvent, TouchPhase, Window,
};

/// Points of travel per arrow press.
const STEP: f32 = 44.;
/// A touch that moves less than this and lifts within `TAP_SECS` is a tap.
const TAP_SLOP: f32 = 12.;
const TAP_SECS: f64 = 0.35;
/// A lift faster than this (points a second) coasts on.
const COAST_SPEED: f32 = 700.;
const MAX_COAST: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// One arrow press while the finger moves.
    Step(Dir),
    /// The finger lifted fast: `n` more presses, a little apart.
    Coast(Dir, u32),
    Tap,
}

/// One touch on the pad, in points and seconds.
#[derive(Debug, Clone)]
pub struct Tracker {
    start: (f32, f32),
    started: f64,
    anchor: (f32, f32),
    last: (f32, f32, f64),
    velocity: (f32, f32),
    steps: u32,
    travelled: f32,
}

impl Tracker {
    pub fn new(x: f32, y: f32, t: f64) -> Self {
        Tracker {
            start: (x, y),
            started: t,
            anchor: (x, y),
            last: (x, y, t),
            velocity: (0., 0.),
            steps: 0,
            travelled: 0.,
        }
    }

    /// The finger moved: the arrows it has travelled far enough for.
    pub fn moved(&mut self, x: f32, y: f32, t: f64) -> Vec<Dir> {
        let (lx, ly, lt) = self.last;
        let dt = (t - lt) as f32;
        if dt > 0. {
            // Smoothed, so one jittery sample does not decide the coast.
            let v = ((x - lx) / dt, (y - ly) / dt);
            self.velocity = (
                self.velocity.0 * 0.4 + v.0 * 0.6,
                self.velocity.1 * 0.4 + v.1 * 0.6,
            );
        }
        self.travelled = self
            .travelled
            .max(((x - self.start.0).powi(2) + (y - self.start.1).powi(2)).sqrt());
        self.last = (x, y, t);

        let mut out = Vec::new();
        loop {
            let dx = x - self.anchor.0;
            let dy = y - self.anchor.1;
            if dx.abs() < STEP && dy.abs() < STEP {
                break;
            }
            let dir = if dx.abs() >= dy.abs() {
                self.anchor.0 += STEP * dx.signum();
                if dx > 0. { Dir::Right } else { Dir::Left }
            } else {
                self.anchor.1 += STEP * dy.signum();
                if dy > 0. { Dir::Down } else { Dir::Up }
            };
            out.push(dir);
        }
        self.steps += out.len() as u32;
        out
    }

    /// The finger lifted: a tap, a coast, or nothing more.
    pub fn ended(&mut self, x: f32, y: f32, t: f64) -> (Vec<Dir>, Option<Gesture>) {
        let steps = self.moved(x, y, t);
        if self.steps == 0 && self.travelled < TAP_SLOP && t - self.started <= TAP_SECS {
            return (steps, Some(Gesture::Tap));
        }
        // A finger that stopped before lifting does not coast.
        if t - self.last_motion_time() > 0.08 {
            return (steps, None);
        }
        let (vx, vy) = self.velocity;
        let (speed, dir) = if vx.abs() >= vy.abs() {
            (vx.abs(), if vx > 0. { Dir::Right } else { Dir::Left })
        } else {
            (vy.abs(), if vy > 0. { Dir::Down } else { Dir::Up })
        };
        if speed < COAST_SPEED {
            return (steps, None);
        }
        let n = (((speed - COAST_SPEED) / 500.).floor() as u32 + 1).min(MAX_COAST);
        (steps, Some(Gesture::Coast(dir, n)))
    }

    fn last_motion_time(&self) -> f64 {
        self.last.2
    }
}

/// The pad's touch, kept by the view between frames.
pub type Touch = Rc<RefCell<Option<Tracker>>>;

type OnGesture = Rc<dyn Fn(Gesture, &mut Window, &mut App)>;

pub struct Pad {
    child: AnyElement,
    touch: Touch,
    epoch: Instant,
    on_gesture: OnGesture,
}

/// Makes `child` a touchpad. `touch` must live in the view (elements are made again each frame).
pub fn pad(
    child: impl IntoElement,
    touch: Touch,
    epoch: Instant,
    on_gesture: impl Fn(Gesture, &mut Window, &mut App) + 'static,
) -> Pad {
    Pad {
        child: child.into_any_element(),
        touch,
        epoch,
        on_gesture: Rc::new(on_gesture),
    }
}

fn xy(p: Point<Pixels>) -> (f32, f32) {
    (f32::from(p.x), f32::from(p.y))
}

/// Feeds one touch or mouse event to the tracker and hands out what it recognised.
fn feed(
    touch: &Touch,
    phase: TouchPhase,
    p: Point<Pixels>,
    t: f64,
    on: &OnGesture,
    window: &mut Window,
    cx: &mut App,
) {
    let (x, y) = xy(p);
    let mut gestures = Vec::new();
    {
        let mut slot = touch.borrow_mut();
        match phase {
            TouchPhase::Started => *slot = Some(Tracker::new(x, y, t)),
            TouchPhase::Moved => {
                if let Some(tr) = slot.as_mut() {
                    gestures.extend(tr.moved(x, y, t).into_iter().map(Gesture::Step));
                }
            }
            TouchPhase::Ended => {
                if let Some(mut tr) = slot.take() {
                    let (steps, end) = tr.ended(x, y, t);
                    gestures.extend(steps.into_iter().map(Gesture::Step));
                    gestures.extend(end);
                }
            }
            TouchPhase::Cancelled => *slot = None,
        }
    }
    for g in gestures {
        on(g, window, cx);
    }
}

impl Element for Pad {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.child.prepaint(window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
        let epoch = self.epoch;
        let now = move || epoch.elapsed().as_secs_f64();

        // Touch: claim the drag when it starts on the pad, then follow it wherever it goes.
        let (touch, on, hit) = (self.touch.clone(), self.on_gesture.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            match event.phase {
                TouchPhase::Started => {
                    if hit.is_hovered(window) && !window.default_prevented() {
                        window.prevent_default();
                        feed(
                            &touch,
                            TouchPhase::Started,
                            event.position,
                            now(),
                            &on,
                            window,
                            cx,
                        );
                    }
                }
                p if touch.borrow().is_some() => {
                    feed(&touch, p, event.position, now(), &on, window, cx)
                }
                _ => {}
            }
        });

        // Mouse (macOS): press, drag and release on the pad.
        let (touch, on, hit) = (self.touch.clone(), self.on_gesture.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && hit.is_hovered(window)
            {
                feed(
                    &touch,
                    TouchPhase::Started,
                    event.position,
                    now(),
                    &on,
                    window,
                    cx,
                );
            }
        });
        let (touch, on) = (self.touch.clone(), self.on_gesture.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.pressed_button == Some(MouseButton::Left)
                && touch.borrow().is_some()
            {
                feed(
                    &touch,
                    TouchPhase::Moved,
                    event.position,
                    now(),
                    &on,
                    window,
                    cx,
                );
            }
        });
        let (touch, on) = (self.touch.clone(), self.on_gesture.clone());
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && touch.borrow().is_some()
            {
                feed(
                    &touch,
                    TouchPhase::Ended,
                    event.position,
                    now(),
                    &on,
                    window,
                    cx,
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_touch_is_ok() {
        let mut t = Tracker::new(100., 100., 0.);
        assert!(t.moved(104., 102., 0.05).is_empty());
        assert_eq!(t.ended(104., 102., 0.12), (vec![], Some(Gesture::Tap)));
        // Held too long: nothing.
        let mut t = Tracker::new(100., 100., 0.);
        assert_eq!(t.ended(101., 100., 0.8), (vec![], None));
    }

    #[test]
    fn travel_is_arrows() {
        let mut t = Tracker::new(0., 0., 0.);
        assert_eq!(t.moved(30., 2., 0.1), vec![]);
        assert_eq!(t.moved(100., 5., 0.2), vec![Dir::Right, Dir::Right]);
        assert_eq!(t.moved(100., -50., 0.3), vec![Dir::Up]);
        // Slowly to a stop, then lifted: no coast, no tap.
        assert_eq!(t.ended(100., -50., 0.6), (vec![], None));
    }

    #[test]
    fn a_flick_coasts() {
        let mut t = Tracker::new(0., 200., 0.);
        let mut steps = Vec::new();
        for i in 1..=6 {
            steps.extend(t.moved(0., 200. - 40. * i as f32, 0.02 * i as f64));
        }
        assert_eq!(steps, vec![Dir::Up; 5]);
        let (_, end) = t.ended(0., -80., 0.14);
        match end {
            Some(Gesture::Coast(Dir::Up, n)) => assert!((2..=MAX_COAST).contains(&n), "{n}"),
            other => panic!("{other:?}"),
        }
    }
}
