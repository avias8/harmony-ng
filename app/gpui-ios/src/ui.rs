//! Small building blocks shared by the screens, sized as docs/UI_DESIGN.md 4, 5 and 8 say.

use gpui::{
    Div, ElementId, FontWeight, Hsla, SharedString, Stateful, Svg, div, prelude::*, px, svg,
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
        .line_height(px(34.))
        .font_weight(FontWeight::MEDIUM)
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

/// 14 px, primary, above a group.
pub fn section_label(text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    div()
        .children(control(&text, Control::Heading))
        .pt_2()
        .text_size(px(size::SECTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::accent())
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
    let (bg, fg) = match tone {
        Tone::Filled => (theme::accent(), theme::on_accent()),
        Tone::Tonal => (theme::key(), theme::text()),
        Tone::Power => (theme::power(), theme::on_power()),
    };
    div()
        .id(id)
        .h(px(48.))
        .px_5()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_size(px(size::BODY + 1.))
        .font_weight(FontWeight::MEDIUM)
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

/// An 8 px status dot, always next to a word.
pub fn dot(color: Hsla) -> Div {
    div().size(px(8.)).flex_none().rounded_full().bg(color)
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
    let mut art = div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(width * 232. / 280.));
    for scale in [1.78, 1.45, 1.15] {
        let diameter = width * scale;
        art = art.child(
            div()
                .absolute()
                .left(px((width - diameter) / 2.))
                .top(px((width * 232. / 280. - diameter) / 2.))
                .size(px(diameter))
                .rounded_full()
                .border_1()
                .border_color(gpui::rgba(0xbdeaff16))
                .bg(gpui::rgba(0x92dfff08)),
        );
    }
    art.child(hub_photo(width))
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
            linear_color_stop(rgb(0x152135), 0.),
            linear_color_stop(rgb(tint), 1.),
        ))
        .border_1()
        .border_color(gpui::rgba(0xd3edff14))
}
