//! Small building blocks shared by the screens, sized as docs/UI_DESIGN.md 4, 5 and 8 say.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, Div, ElementId, FontWeight, Hsla, SharedString, Stateful, Svg, div, ease_in_out, prelude::*, px, svg,
};

use crate::assets;
use crate::platform_actions::{control, Control};
use crate::hub::Activity;
use crate::theme::{self, size};

pub fn icon(name: &'static str, px_size: f32, color: Hsla) -> Svg {
    svg()
        .path(assets::icon(name))
        .size(px(px_size))
        .flex_none()
        .text_color(color)
}

pub fn screen_title(text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    div()
        .children(control(&text, Control::Heading))
        .text_size(px(size::SCREEN_TITLE))
        .line_height(px(36.))
        .font_weight(FontWeight::BOLD)
        .child(text)
}

pub fn subtitle(text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    div()
        .children(control(&text, Control::Text))
        .text_size(px(size::BODY))
        .text_color(theme::muted())
        .child(text)
}

/// 14 px, quiet, above a group.
pub fn section_label(text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    div()
        .children(control(&text, Control::Heading))
        .pt_2()
        .text_size(px(size::SECTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::muted())
        .child(text)
}

pub fn error_text(text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    div()
        .children(control(&text, Control::Text))
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(size::BODY))
        .text_color(theme::error())
        .child(icon("alert", 18., theme::error()).flex_none())
        .child(div().flex_1().min_w_0().child(text))
}

#[derive(Clone, Copy)]
pub enum Tone {
    /// Filled primary.
    Filled,
    /// On the key surface.
    Tonal,
    /// The power container.
    Power,
}

/// A pill button, 48 px high.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tone: Tone,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    named_button(id, label.clone(), tone, &label)
}

pub fn named_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    tone: Tone,
    name: &str,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let (bg, fg): (gpui::Background, Hsla) = match tone {
        Tone::Filled => (theme::action_face(), theme::on_accent()),
        Tone::Tonal => (theme::key().into(), theme::text()),
        Tone::Power => (theme::power().into(), theme::on_power()),
    };
    div()
        .id(id)
        .h(px(50.))
        .px_5()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_size(px(size::BODY + 1.))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|s| s.opacity(0.88))
        .active(|s| s.opacity(0.75))
        .children(control(name, Control::Button))
        .child(label)
}

/// A round icon button, 48 px.
pub fn round_button(
    id: impl Into<ElementId>,
    icon_name: &'static str,
    bg: Hsla,
    fg: Hsla,
) -> Stateful<Div> {
    div()
        .id(id)
        .children(control(match icon_name {
            "more" => "Hub details", "sliders" => "Edit", "power" => "Power",
            "chevron-left" => "Back", "close" => "Close", "fix" => "Help",
            value => value,
        }, Control::Button))
        .size(px(48.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(bg)
        .hover(|s| s.opacity(0.88))
        .active(|s| s.opacity(0.75))
        .child(icon(icon_name, 22., fg))
}

/// A 40 px rounded square with one outline icon; primary container for the running item.
pub fn icon_tile(icon_name: &'static str, running: bool) -> Div {
    let (bg, fg) = if running {
        (theme::accent_container(), theme::on_accent_container())
    } else {
        (theme::key(), theme::text())
    };
    div()
        .size(px(40.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(12.))
        .bg(bg)
        .child(icon(icon_name, 22., fg))
}

/// An activity's icon on its own colour.
pub fn activity_tile(icon_name: &'static str, side: f32) -> Div {
    let (tint, accent) = theme::activity_colours(icon_name);
    div()
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(side * 0.3))
        .bg(gpui::rgb(tint))
        .child(icon(icon_name, side * 0.52, gpui::rgb(accent).into()))
}

/// A segmented control's track; `segment` makes what goes in it.
pub fn segments() -> Div {
    div()
        .flex()
        .p_1()
        .gap_1()
        .rounded(px(16.))
        .bg(theme::card())
        .border_1()
        .border_color(theme::border())
}

/// One choice of a segmented control, the open one raised.
pub fn segment(id: impl Into<ElementId>, name: &str, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .children(control(name, if on { Control::Selected } else { Control::Button }))
        .flex_1()
        .h(px(40.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(12.))
        .text_size(px(size::BODY))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if on { theme::text() } else { theme::muted() })
        .when(on, |d| d.bg(theme::key_raised()))
        .active(|s| s.opacity(0.7))
}

/// Nothing here yet: an icon, what is missing and what to do about it, centred.
pub fn empty(
    icon_name: &'static str,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
) -> Div {
    let title: SharedString = title.into();
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .px_6()
        .py_12()
        .text_center()
        .child(
            div()
                .size(px(76.))
                .mb_3()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme::key_face())
                .border_1()
                .border_color(theme::border())
                .child(icon(icon_name, 32., theme::accent())),
        )
        .child(
            div()
                .children(control(&title, Control::Heading))
                .text_size(px(size::SHEET_TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(subtitle(detail).max_w(px(300.)))
}

/// An 8 px status dot, always next to a word.
/// A switch as the system draws it; its row has the tap. The knob slides to its new side.
pub fn switch(on: bool) -> impl IntoElement {
    let (from, to) = if on { (2., 22.) } else { (22., 2.) };
    div()
        .flex_none()
        .w(px(50.))
        .h(px(30.))
        .rounded_full()
        .bg(if on { theme::accent() } else { theme::key_raised() })
        .child(
            div().mt(px(2.)).size(px(26.)).rounded_full().bg(gpui::white()).with_animation(
                ("switch", on as usize),
                Animation::new(Duration::from_millis(180)).with_easing(ease_in_out),
                move |el, t| el.ml(px(from + (to - from) * t)),
            ),
        )
}

pub fn dot(color: Hsla) -> Div {
    div().size(px(8.)).flex_none().rounded_full().bg(color)
}

/// Which of the artworks in assets/activities an activity gets, from its icon and its words.
pub fn activity_art(activity: &Activity) -> &'static str {
    let words = format!("{} {}", activity.icon.as_deref().unwrap_or_default(), activity.name)
        .to_lowercase();
    let has = |list: &[&str]| list.iter().any(|w| words.contains(w));
    match activity_icon(activity) {
        "music" if has(&["vinyl", "record", "turntable", "phono", "cd"]) => "vinyl",
        "music" => "speaker",
        "tv" if has(&[
            "apple", "netflix", "roku", "shield", "fire", "chromecast", "google", "stream", "plex",
            "kodi", "youtube", "disney", "hulu", "prime",
        ]) => "stream",
        "tv" => "tv",
        art => art,
    }
}

/// The outline icon for an activity: its own icon name when it has one this set draws, else a
/// guess from its name, else a TV.
pub fn activity_icon(activity: &Activity) -> &'static str {
    let words = format!(
        "{} {}",
        activity.icon.as_deref().unwrap_or_default(),
        activity.name
    )
    .to_lowercase();
    let has = |list: &[&str]| list.iter().any(|w| words.contains(w));
    if has(&[
        "music", "listen", "radio", "spotify", "sonos", "audio", "vinyl", "cd",
    ]) {
        "music"
    } else if has(&[
        "game",
        "xbox",
        "playstation",
        "ps5",
        "ps4",
        "nintendo",
        "switch",
    ]) {
        "game"
    } else if has(&[
        "movie", "film", "cinema", "blu", "dvd", "theater", "theatre",
    ]) {
        "movie"
    } else {
        "tv"
    }
}

/// The same hardware silhouette at each step from selection to control.
/// The image is Logitech's 280 × 232 transparent product shot.
pub fn hub_photo(width: f32) -> impl IntoElement {
    gpui::img(assets::HUB_PHOTO)
        .flex_none()
        .w(px(width))
        .h(px(width * 232. / 280.))
}

/// Keep the radio rings behind the product so they never obscure the label.
pub fn hub_art(width: f32) -> Div {
    hub_art_with(width, None, [1.78, 1.45, 1.15])
}

/// For a card with round corners. GPUI clips to a rectangle, so a ring that
/// reaches a corner would show outside it.
pub fn hub_art_in_card(width: f32) -> Div {
    hub_art_with(width, None, [1.55, 1.34, 1.14])
}

/// The rings travel outwards while the app looks for Hubs.
pub fn hub_art_searching(width: f32) -> Div {
    hub_art_with(width, Some(Duration::from_millis(2600)), [1.78, 1.45, 1.15])
}

fn hub_art_with(width: f32, sweep: Option<Duration>, rings: [f32; 3]) -> Div {
    let mut art = div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(width * 232. / 280.));
    let ring = move |ring: Div, scale: f32| {
        let diameter = width * scale;
        ring.absolute()
            .left(px((width - diameter) / 2.))
            .top(px((width * 232. / 280. - diameter) / 2.))
            .size(px(diameter))
            .rounded_full()
            .border_1()
    };
    for (i, scale) in rings.into_iter().enumerate() {
        art = match sweep {
            Some(time) => art.child(
                div().border_color(gpui::rgba(0xbdeaff55)).with_animation(
                    ("hub-ring", i),
                    Animation::new(time).repeat(),
                    move |el, t| {
                        let t = (t + i as f32 / 3.) % 1.;
                        ring(el, 0.9 + 1.1 * t).opacity((1. - t) * (t * 6.).min(1.))
                    },
                ),
            ),
            None => art.child(
                ring(div(), scale)
                    .border_color(gpui::rgba(0xbdeaff16))
                    .bg(gpui::rgba(0x92dfff08)),
            ),
        };
    }
    art.child(hub_photo(width))
}

/// An icon on its colour with rings spreading from it: something is on its way.
pub fn pulse(icon_name: &'static str, side: f32, tint: u32, accent: u32) -> Div {
    let mut art = div().relative().flex_none().size(px(side));
    for i in 0..2usize {
        art = art.child(
            div()
                .absolute()
                .rounded_full()
                .bg(gpui::rgb(accent))
                .with_animation(
                    ("pulse", i),
                    Animation::new(Duration::from_millis(2400)).repeat(),
                    move |el, t| {
                        let t = (t + i as f32 / 2.) % 1.;
                        let grow = side * 0.38 * t;
                        el.left(px(-grow))
                            .top(px(-grow))
                            .size(px(side + 2. * grow))
                            .opacity(0.2 * (1. - t))
                    },
                ),
        );
    }
    art.child(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(gpui::rgb(tint))
            .border_1()
            .border_color(Hsla::from(gpui::rgb(accent)).opacity(0.35))
            .child(icon(icon_name, side * 0.42, gpui::rgb(accent).into())),
    )
}

pub fn hub_panel(tint: u32) -> Div {
    use gpui::{linear_color_stop, linear_gradient, rgb};
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_5()
        .py_5()
        .rounded(px(24.))
        .overflow_hidden()
        .bg(linear_gradient(
            110.,
            linear_color_stop(rgb(0x141d2d), 0.),
            linear_color_stop(rgb(tint), 1.),
        ))
        .border_1()
        .border_color(gpui::rgba(0xd3edff14))
}
