//! The desktop apps' own title bar, in the colours of the app.
//!
//! Windows always gets it: the system's bar follows the system's theme, not the one chosen in the
//! app. Linux gets it where the desktop leaves the bar to the app, as GNOME does on Wayland;
//! without one the window could not be moved or closed. macOS keeps the system's bar.
use gpui::{prelude::*, AnyElement, Pixels, SharedString, Size, Window};

/// Whether the window should be opened without the system's title bar.
pub const OWN_BAR: bool = cfg!(target_os = "windows");

#[cfg(any(target_os = "windows", target_os = "linux"))]
const BAR: f32 = 36.;
/// The room around the window for its shadow and for resizing.
#[cfg(target_os = "linux")]
const SHADOW: f32 = 10.;

/// The room the frame leaves for the app.
pub fn content_size(window: &Window) -> Size<Pixels> {
    #[allow(unused_mut)]
    let mut size = window.viewport_size();
    #[cfg(target_os = "windows")]
    if !window.is_fullscreen() {
        size.height -= gpui::px(BAR);
    }
    #[cfg(target_os = "linux")]
    if let gpui::Decorations::Client { tiling } = window.window_decorations() {
        let side = |tiled: bool| gpui::px(if tiled { 0. } else { SHADOW });
        size.width -= side(tiling.left) + side(tiling.right);
        size.height -= gpui::px(BAR) + side(tiling.top) + side(tiling.bottom);
    }
    size
}

/// Puts `content` in a window with its own title bar, where the system draws none. Without
/// `can_close` the bar's close button on Linux does nothing; elsewhere the button asks the
/// window's `on_window_should_close` itself.
pub fn frame(
    title: impl Into<SharedString>,
    can_close: bool,
    content: impl IntoElement,
    window: &mut Window,
) -> AnyElement {
    let title = title.into();
    #[cfg(target_os = "windows")]
    if !window.is_fullscreen() {
        return own::column(title, can_close, content, window).into_any_element();
    }
    #[cfg(target_os = "linux")]
    if let gpui::Decorations::Client { tiling } = window.window_decorations() {
        return own::floating(title, can_close, content, tiling, window).into_any_element();
    }
    let _ = (title, can_close, window);
    gpui::div()
        .size_full()
        .bg(crate::theme::canvas())
        .child(content)
        .into_any_element()
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
mod own {
    use super::BAR;
    use crate::{icons::glyph, theme};
    #[cfg(target_os = "linux")]
    use gpui::MouseButton;
    use gpui::{
        div, prelude::*, px, rgb, Div, FontWeight, IntoElement, Role, SharedString, Stateful,
        Window, WindowControlArea,
    };

    pub fn column(
        title: SharedString,
        can_close: bool,
        content: impl IntoElement,
        window: &Window,
    ) -> Div {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::canvas())
            .child(bar(title, can_close, window))
            .child(div().flex_1().min_h_0().w_full().child(content))
    }

    fn bar(title: SharedString, can_close: bool, window: &Window) -> Stateful<Div> {
        let words = if window.is_window_active() {
            theme::text_variant()
        } else {
            theme::alpha(theme::text_variant(), 0.55)
        };
        div()
            .id("title-bar")
            .window_control_area(WindowControlArea::Drag)
            .flex_none()
            .h(px(BAR))
            .w_full()
            .flex()
            .items_center()
            .bg(theme::nav())
            .border_b_1()
            .border_color(theme::border_subtle())
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(words)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(glyph("remote", theme::hex(theme::primary()), 14.))
                    .child(div().truncate().child(title)),
            )
            .map(|v| {
                #[cfg(target_os = "linux")]
                let v = v
                    .on_mouse_down(MouseButton::Left, |event, window, _| {
                        if event.click_count == 2 {
                            window.zoom_window()
                        } else {
                            window.start_window_move()
                        }
                    })
                    .on_mouse_down(MouseButton::Right, |event, window, _| {
                        window.show_window_menu(event.position)
                    });
                v
            })
            .child(control("Minimize", WindowControlArea::Min, true))
            .child(if window.is_maximized() {
                control("Restore", WindowControlArea::Max, true)
            } else {
                control("Maximize", WindowControlArea::Max, true)
            })
            .child(control("Close", WindowControlArea::Close, can_close))
    }

    fn control(name: &'static str, area: WindowControlArea, enabled: bool) -> Stateful<Div> {
        let close = area == WindowControlArea::Close;
        let (hover, pressed) = if close {
            (rgb(0xc42b1c), rgb(0xa9281b))
        } else {
            (theme::key_raised(), theme::key())
        };
        let shape = match name {
            "Minimize" => "minus",
            "Close" => "close",
            _ => name,
        };
        let button = div()
            .id(name)
            .relative()
            .role(Role::Button)
            .aria_label(name)
            .window_control_area(area)
            .occlude()
            .flex_none()
            .w(px(46.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .when(enabled, |v| {
                v.hover(move |s| s.bg(hover)).active(move |s| s.bg(pressed))
            })
            .when(!enabled, |v| v.opacity(0.35))
            .group(name)
            .child(glyph(shape, theme::hex(theme::text_variant()), 13.))
            // White on the red of a close button that is pointed at.
            .when(close && enabled, |v| {
                v.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .invisible()
                        .group_hover(name, |s| s.visible())
                        .child(glyph(shape, 0xffffff, 13.)),
                )
            });
        // Windows acts on the area itself, and shows its window layouts over the middle one.
        #[cfg(target_os = "linux")]
        let button = button
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if !enabled {
                    return;
                }
                match area {
                    WindowControlArea::Min => window.minimize_window(),
                    WindowControlArea::Max => window.zoom_window(),
                    _ => window.remove_window(),
                }
            });
        button
    }

    #[cfg(target_os = "linux")]
    pub fn floating(
        title: SharedString,
        can_close: bool,
        content: impl IntoElement,
        tiling: gpui::Tiling,
        window: &mut Window,
    ) -> Div {
        use super::SHADOW;
        use gpui::{canvas, point, Bounds, BoxShadow, CursorStyle, HitboxBehavior, ResizeEdge};

        window.set_client_inset(px(SHADOW));
        let side = |tiled: bool| px(if tiled { 0. } else { SHADOW });
        div()
            .size_full()
            .pt(side(tiling.top))
            .pb(side(tiling.bottom))
            .pl(side(tiling.left))
            .pr(side(tiling.right))
            .on_mouse_move(|_, window, _| window.refresh())
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                if let Some(edge) = super::edge(event.position, window.viewport_size(), tiling) {
                    cx.stop_propagation();
                    window.start_window_resize(edge)
                }
            })
            .child(
                canvas(
                    |_, window, _| {
                        window.insert_hitbox(
                            Bounds::new(point(px(0.), px(0.)), window.viewport_size()),
                            HitboxBehavior::Normal,
                        )
                    },
                    move |_, hitbox, window, _| {
                        let at = window.mouse_position();
                        let Some(edge) = super::edge(at, window.viewport_size(), tiling) else {
                            return;
                        };
                        window.set_cursor_style(
                            match edge {
                                ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
                                ResizeEdge::Left | ResizeEdge::Right => {
                                    CursorStyle::ResizeLeftRight
                                }
                                ResizeEdge::TopLeft | ResizeEdge::BottomRight => {
                                    CursorStyle::ResizeUpLeftDownRight
                                }
                                ResizeEdge::TopRight | ResizeEdge::BottomLeft => {
                                    CursorStyle::ResizeUpRightDownLeft
                                }
                            },
                            &hitbox,
                        );
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(
                column(title, can_close, content, window)
                    .cursor(CursorStyle::Arrow)
                    .border_1()
                    .border_color(theme::border_subtle())
                    .when(!tiling.is_tiled(), |v| {
                        v.shadow(vec![BoxShadow::new(
                            px(0.),
                            px(2.),
                            gpui::hsla(0., 0., 0., 0.4),
                        )
                        .blur_radius(px(SHADOW / 2.))])
                    }),
            )
    }
}

/// The edge to resize by from `at`, in the room around the window.
#[cfg(target_os = "linux")]
fn edge(
    at: gpui::Point<Pixels>,
    size: Size<Pixels>,
    tiling: gpui::Tiling,
) -> Option<gpui::ResizeEdge> {
    use gpui::{px, ResizeEdge::*};
    // Corners reach a little further along the sides, or they are hard to hit.
    let corner = px(SHADOW * 2.);
    let top = !tiling.top && at.y < px(SHADOW);
    let bottom = !tiling.bottom && at.y > size.height - px(SHADOW);
    let left = !tiling.left && at.x < px(SHADOW);
    let right = !tiling.right && at.x > size.width - px(SHADOW);
    if !(top || bottom || left || right) {
        return None;
    }
    let near = (
        !tiling.top && at.y < corner,
        !tiling.bottom && at.y > size.height - corner,
        !tiling.left && at.x < corner,
        !tiling.right && at.x > size.width - corner,
    );
    Some(match near {
        (true, _, true, _) => TopLeft,
        (true, _, _, true) => TopRight,
        (_, true, true, _) => BottomLeft,
        (_, true, _, true) => BottomRight,
        _ if top => Top,
        _ if bottom => Bottom,
        _ if left => Left,
        _ => Right,
    })
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn the_room_around_the_window_resizes_it() {
    use gpui::{point, px, size, ResizeEdge, Tiling};
    let at = |x: f32, y: f32, tiling| edge(point(px(x), px(y)), size(px(400.), px(300.)), tiling);
    let free = Tiling::default();
    assert!(matches!(at(200., 4., free), Some(ResizeEdge::Top)));
    assert!(matches!(at(15., 4., free), Some(ResizeEdge::TopLeft)));
    assert!(matches!(
        at(396., 295., free),
        Some(ResizeEdge::BottomRight)
    ));
    assert!(matches!(at(396., 150., free), Some(ResizeEdge::Right)));
    assert!(at(200., 150., free).is_none());
    assert!(at(200., 4., Tiling::tiled()).is_none());
}
