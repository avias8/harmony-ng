//! A part of a window that scrolls, with a slim bar that shows where in it one is.
use gpui::{
    canvas, div, fill, point, prelude::*, px, AnyElement, App, Bounds, Div, HitboxBehavior,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollHandle,
    SharedString, Window,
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
                div()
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

/// Where the bar is in a strip `view` high, over `more` pixels that are out of sight: its top and
/// its height.
fn place(view: f32, more: f32, scrolled: f32) -> Option<(f32, f32)> {
    if more < 1. || view < SHORTEST {
        return None;
    }
    let height = (view * view / (view + more)).max(SHORTEST).min(view);
    Some(((view - height) * (scrolled / more).clamp(0., 1.), height))
}

fn bar(scroll: ScrollHandle, held: Rc<Cell<Option<Pixels>>>) -> impl IntoElement {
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
            let color = crate::theme::alpha(
                crate::theme::text_variant(),
                if near { 0.6 } else { 0.28 },
            );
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
fn the_bar_shows_the_part_that_is_seen() {
    assert_eq!(place(400., 0., 0.), None);
    assert_eq!(place(400., 400., 0.), Some((0., 200.)));
    assert_eq!(place(400., 400., 400.), Some((200., 200.)));
    // a long list keeps a bar that can be held
    assert_eq!(place(400., 40_000., 40_000.), Some((400. - SHORTEST, SHORTEST)));
}
