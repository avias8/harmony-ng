//! A part of a window that scrolls, with a slim bar that shows where in it one is. It follows the
//! Tab key: a [`Control`] that takes the focus is brought into view.
use gpui::{
    canvas, div, fill, point, prelude::*, px, AnyElement, App, Bounds, Canvas, Div, ElementId,
    Hitbox, HitboxBehavior, Interactivity, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, ScrollHandle, SharedString, Stateful, StyleRefinement, Window,
};
use std::{cell::Cell, rc::Rc};

/// The strip at the right edge that takes the mouse, and the bar drawn in it.
const STRIP: f32 = 12.;
const BAR: f32 = 6.;
const SHORTEST: f32 = 32.;

/// Scrolls `content` in `layout`, which says how large the part is.
pub fn area(id: impl Into<SharedString>, layout: Div, content: impl IntoElement) -> Area {
    Area {
        id: id.into(),
        layout,
        content: content.into_any_element(),
    }
}

#[derive(IntoElement)]
pub struct Area {
    id: SharedString,
    layout: Div,
    content: AnyElement,
}

impl RenderOnce for Area {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            (ScrollHandle::new(), Rc::new(Cell::new(None)))
        });
        let (scroll, held) = state.read(cx).clone();
        self.layout
            .relative()
            .flex()
            .flex_col()
            .child(
                follow(div(), &scroll)
                    .id(self.id)
                    .w_full()
                    .flex_auto()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(self.content),
            )
            .when(!cfg!(target_os = "android"), |v| v.child(bar(scroll, held)))
    }
}

/// Lets `layout`, which `scroll` moves, show whatever asks to be seen.
pub fn follow(layout: Div, scroll: &ScrollHandle) -> Div {
    let scroll = scroll.clone();
    layout.on_children_prepainted(move |_, window, _| {
        let Some(wanted) = window.take_autoscroll() else {
            return;
        };
        let view = scroll.bounds();
        let by = reveal(view.top(), view.bottom(), wanted.top(), wanted.bottom());
        if by != px(0.) {
            let mut offset = scroll.offset();
            offset.y += by;
            scroll.set_offset(offset);
            window.on_next_frame(|window, _| window.refresh());
        }
    })
}

/// How far a view must move to show `start` to `end` whole.
pub fn reveal(top: Pixels, bottom: Pixels, start: Pixels, end: Pixels) -> Pixels {
    let margin = px(8.);
    if start < top + margin {
        top + margin - start
    } else if end > bottom - margin {
        bottom - margin - end
    } else {
        px(0.)
    }
}

/// Something to press that Tab can reach, and that comes into view when it does.
#[derive(IntoElement)]
pub struct Control {
    id: ElementId,
    inner: Stateful<Div>,
    show: Rc<Cell<bool>>,
    tab: bool,
}

impl Control {
    pub fn new(id: impl Into<ElementId>, layout: Div) -> Self {
        let id = id.into();
        let show = Rc::new(Cell::new(false));
        let asked = show.clone();
        let inner = layout
            .on_children_prepainted(move |bounds, window, _| {
                let whole = bounds.into_iter().reduce(|all, one| all.union(&one));
                if let Some(whole) = whole.filter(|_| asked.take()) {
                    // The words, and the button's edge around them.
                    window.request_autoscroll(whole.dilate(px(10.)))
                }
            })
            .id(id.clone());
        Self {
            id,
            inner,
            show,
            tab: false,
        }
    }
    /// Lets the Tab key reach it.
    pub fn tab(mut self) -> Self {
        self.tab = true;
        self
    }
}

impl Styled for Control {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}
impl InteractiveElement for Control {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.inner.interactivity()
    }
}
impl StatefulInteractiveElement for Control {}
impl ParentElement for Control {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.inner.extend(elements)
    }
}

impl RenderOnce for Control {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if !self.tab {
            return self.inner;
        }
        let state = window.use_keyed_state(self.id, cx, |_, cx| {
            (cx.focus_handle().tab_stop(true), Cell::new(false))
        });
        let (focus, had) = state.read(cx);
        let has = focus.is_focused(window);
        if !had.replace(has) && has && window.last_input_was_keyboard() {
            self.show.set(true);
        }
        self.inner.track_focus(focus)
    }
}

/// Where the bar is in a strip `view` high, over `more` pixels that are out of sight: its top and
/// its height.
fn place(view: f32, more: f32, scrolled: f32) -> Option<(f32, f32)> {
    if more < 1. || view < SHORTEST {
        return None;
    }
    let height = (view * view / (view + more)).max(SHORTEST).min(view);
    Some(((view - height) * (scrolled / more).clamp(0., 1.), height))
}

/// The bar for a part that `scroll` moves. `held` keeps where the mouse has hold of it.
pub fn bar(scroll: ScrollHandle, held: Rc<Cell<Option<Pixels>>>) -> Canvas<Hitbox> {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |strip, hitbox, window, _| {
            let more = scroll.max_offset().y;
            let Some((top, height)) = place(
                strip.size.height.into(),
                more.into(),
                (-scroll.offset().y).into(),
            ) else {
                return;
            };
            let near = held.get().is_some() || hitbox.is_hovered(window);
            let wide = px(if near { BAR + 2. } else { BAR - 2. });
            let thumb = Bounds::new(
                point(strip.right() - wide - px(2.), strip.top() + px(top)),
                gpui::size(wide, px(height)),
            );
            let color =
                crate::theme::alpha(crate::theme::text_variant(), if near { 0.6 } else { 0.28 });
            window.paint_quad(fill(thumb, color).corner_radii(wide / 2.));

            let room = strip.size.height - px(height);
            let to = {
                let scroll = scroll.clone();
                move |y: Pixels, window: &mut Window| {
                    let part = ((y - strip.top()) / room.max(px(1.))).clamp(0., 1.);
                    scroll.set_offset(point(scroll.offset().x, -more * part));
                    window.refresh();
                }
            };
            window.on_mouse_event({
                let (held, to) = (held.clone(), to.clone());
                move |event: &MouseDownEvent, phase, window, cx| {
                    if !phase.bubble()
                        || event.button != MouseButton::Left
                        || !hitbox.is_hovered(window)
                    {
                        return;
                    }
                    cx.stop_propagation();
                    // Beside the bar, it jumps to the pointer first.
                    let grip = event.position.y - thumb.top();
                    let grip = if grip < px(0.) || grip > px(height) {
                        px(height / 2.)
                    } else {
                        grip
                    };
                    held.set(Some(grip));
                    to(event.position.y - grip, window);
                }
            });
            window.on_mouse_event({
                let (held, near) = (held.clone(), near);
                move |event: &MouseMoveEvent, phase, window, _| {
                    if !phase.bubble() {
                        return;
                    }
                    if let Some(grip) = held.get() {
                        if event.pressed_button == Some(MouseButton::Left) {
                            to(event.position.y - grip, window)
                        } else {
                            held.set(None);
                            window.refresh()
                        }
                    } else if strip.contains(&event.position) != near {
                        window.refresh()
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, _, window, _| {
                if held.take().is_some() {
                    window.refresh()
                }
            });
        },
    )
    .absolute()
    .top_0()
    .right_0()
    .bottom_0()
    .w(px(STRIP))
}

#[test]
fn only_what_is_cut_off_moves_the_view() {
    let by = |start, end| reveal(px(100.), px(438.), px(start), px(end));
    assert_eq!(by(108., 430.), px(0.));
    assert_eq!(by(131., 174.), px(0.));
    assert_eq!(by(585., 625.), px(-195.));
    assert_eq!(by(66., 109.), px(42.));
}

#[test]
fn the_bar_shows_the_part_that_is_seen() {
    assert_eq!(place(400., 0., 0.), None);
    assert_eq!(place(400., 400., 0.), Some((0., 200.)));
    assert_eq!(place(400., 400., 400.), Some((200., 200.)));
    // a long list keeps a bar that can be held
    assert_eq!(
        place(400., 40_000., 40_000.),
        Some((400. - SHORTEST, SHORTEST))
    );
}
