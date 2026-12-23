//! A remote key's touch, as docs/UI_DESIGN.md 10.1 wants it: told the moment the finger lands, and
//! again when it lifts, with whether it was still on the key.
//!
//! GPUI's own click turns a touch into a mouse press and release only once the finger lifts (until
//! then it might still become a scroll), so a held key cannot be seen with it. GPUI offers each new
//! touch as a touch drag first; this element claims that drag when the touch starts on it, which
//! keeps the touch from becoming a tap or a scroll and delivers its end. With a mouse (macOS) the
//! plain press and release are used.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, TouchDragEvent, TouchPhase, Window,
};

type Down = Rc<dyn Fn(&mut Window, &mut App)>;
type Up = Rc<dyn Fn(bool, &mut Window, &mut App)>;

pub struct Press {
    child: AnyElement,
    on_down: Down,
    on_up: Up,
}

/// Wraps `child`: `on_down` when a finger (or the mouse) goes down on it, `on_up(inside)` when any
/// finger or the mouse button lifts, `inside` being whether it lifted on this element. A lift is
/// reported to every key, so the listener checks it is the key that went down.
pub fn press(
    child: impl IntoElement,
    on_down: impl Fn(&mut Window, &mut App) + 'static,
    on_up: impl Fn(bool, &mut Window, &mut App) + 'static,
) -> Press {
    Press {
        child: child.into_any_element(),
        on_down: Rc::new(on_down),
        on_up: Rc::new(on_up),
    }
}

impl Element for Press {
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
        // The child's own layout: its size and position are the key's.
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
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);

        let (down, up, hit) = (self.on_down.clone(), self.on_up.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            match event.phase {
                // Offered once, at the start of every touch: claim it when it starts here.
                TouchPhase::Started if hit.is_hovered(window) && !window.default_prevented() => {
                    window.prevent_default();
                    down(window, cx);
                }
                TouchPhase::Ended => up(bounds.contains(&event.position), window, cx),
                TouchPhase::Cancelled => up(false, window, cx),
                _ => {}
            }
        });

        let (down, hit) = (self.on_down.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && hit.is_hovered(window)
            {
                down(window, cx);
            }
        });

        let (up, hit) = (self.on_up.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                up(hit.is_hovered(window), window, cx);
            }
        });
    }
}

/// Where the finger of a `pull` went down; kept by the app, as the element lives for one frame.
pub type Start = Rc<Cell<Option<Point<Pixels>>>>;
type Pulled = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;

/// Wraps `child`, a handle to drag: `on_move` and `on_end` get how far the finger (or the mouse)
/// has come from where it went down. A cancelled touch ends where it started.
pub struct Pull {
    child: AnyElement,
    from: Start,
    on_move: Pulled,
    on_end: Pulled,
}

pub fn pull(
    child: impl IntoElement,
    from: Start,
    on_move: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
    on_end: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
) -> Pull {
    Pull {
        child: child.into_any_element(),
        from,
        on_move: Rc::new(on_move),
        on_end: Rc::new(on_end),
    }
}

impl Element for Pull {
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

        let (from, hit) = (self.from.clone(), hitbox.clone());
        let (moved, ended) = (self.on_move.clone(), self.on_end.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            match event.phase {
                TouchPhase::Started if hit.is_hovered(window) && !window.default_prevented() => {
                    window.prevent_default();
                    from.set(Some(event.position));
                }
                TouchPhase::Moved => {
                    if let Some(start) = from.get() {
                        moved(event.position - start, window, cx);
                    }
                }
                TouchPhase::Ended => {
                    // Still known to `on_end`, unlike after a cancelled touch.
                    if let Some(start) = from.get() {
                        ended(event.position - start, window, cx);
                        from.set(None);
                    }
                }
                TouchPhase::Cancelled => {
                    if from.take().is_some() {
                        ended(Point::default(), window, cx);
                    }
                }
                _ => {}
            }
        });

        let (from, hit) = (self.from.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && hit.is_hovered(window)
            {
                from.set(Some(event.position));
            }
        });
        let (from, moved) = (self.from.clone(), self.on_move.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left)
                && let Some(start) = from.get()
            {
                moved(event.position - start, window, cx);
            }
        });
        let (from, ended) = (self.from.clone(), self.on_end.clone());
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && event.button == MouseButton::Left
                && let Some(start) = from.get()
            {
                ended(event.position - start, window, cx);
                from.set(None);
            }
        });
    }
}
