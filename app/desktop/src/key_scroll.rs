//! Reveal newly tabbed controls in the wizard's scrollable column. The footer
//! remains fixed and manually scrolling away from the current focus is allowed.
use gpui::{div, prelude::*, px, App, Div, ElementId, ScrollHandle, Stateful, Window};
use hng_desktop::scroll;
use std::{cell::Cell, rc::Rc};

#[derive(IntoElement)]
pub(super) struct StepBody(pub Div);

impl RenderOnce for StepBody {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_state(cx, |_, _| (ScrollHandle::new(), Rc::new(Cell::new(None))));
        let (scroll, held) = state.read(cx).clone();
        div()
            .relative()
            .flex_1()
            // a flex item is never narrower than its content unless told so:
            // without this the text does not wrap and the card overflows
            .min_w(px(0.))
            .max_w(px(520.))
            // a step taller than the window scrolls, the footer stays in view
            .max_h_full()
            .flex()
            .flex_col()
            .child(
                scroll::follow(self.0, &scroll)
                    .id("step-content")
                    .w_full()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll),
            )
            .when(!cfg!(target_os = "android"), |v| {
                // Beside the cards, not over them.
                v.child(scroll::bar(scroll, held).right(px(-16.)))
            })
    }
}

#[derive(IntoElement)]
pub(super) struct Action(pub ElementId, pub Stateful<Div>);

impl RenderOnce for Action {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.0, cx, |_, cx| {
            (cx.focus_handle().tab_stop(true), Cell::new(false))
        });
        let (focus, was_focused) = state.read(cx);
        let focused = focus.is_focused(window);
        let entered = !was_focused.replace(focused) && focused && window.last_input_was_keyboard();
        div()
            .when(entered, |row| {
                row.on_children_prepainted(|bounds, window, _| {
                    if let Some(button) = bounds.first() {
                        window.request_autoscroll(*button)
                    }
                })
            })
            .child(self.1.track_focus(focus))
    }
}
