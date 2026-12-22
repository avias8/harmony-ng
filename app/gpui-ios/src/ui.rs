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
            "chevron-left" => "Back", "close" => "Close", "fix" => "Fix a problem",
            "expand" => "Show full screen",
            "home" => "Home", "minus" => "Move earlier", "plus" => "Move later",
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

/// Words that name an activity's icon, and the icon (assets/activities), first match first. The
/// words and their order are the Hub's (`rf_activity_icon_match`), so that an activity has the same
/// icon here as in the web app and on the remotes. A word after `=` counts only as a whole word.
/// Brands get the icon of what they are, not their logo.
pub(crate) const ACTIVITY_ARTS: &[(&str, &[&str])] = &[
    ("soundbar", &["soundbar", "sound bar"]),
    ("vinyl", &["hifi", "hi-fi", "vinyl", "turntable", "record player"]),
    ("music", &["music", "audio", "radio", "spotify"]),
    ("film", &["netflix"]),
    ("stream", &["apple", "roku"]),
    ("fire", &["fireplace"]),
    ("stream", &["firetv", "amazon", "=fire", "shield"]),
    ("game", &["xbox"]),
    ("tv", &["smarttv", "smart tv"]),
    ("projector", &["projector", "beamer"]),
    ("satellite", &["satellite", "freesat", "=sat", "=dvb"]),
    ("tv", &["watchtv", "television", "=tv"]),
    ("movie", &["movie", "cinema", "stream", "plex"]),
    ("disc", &["dvd", "blu", "=disc"]),
    ("game", &["game", "console", "playstation", "=ps", "nintendo"]),
    ("pc", &["computer", "laptop", "=pc"]),
    ("speaker", &["sonos", "receiver", "heos", "denon", "=avr", "=amp"]),
    ("bulb", &["light", "lamp", "bulb"]),
    ("power", &["power", "=off"]),
    ("night", &["night", "sleep", "bedtime", "moon"]),
    ("sunrise", &["sunrise", "morning", "=wake"]),
    ("fan", &["=fan"]),
];

/// `word` in `text` with no letter right before or after it: "ps" in "ps5", not in "apps".
fn whole_word(text: &str, word: &str) -> bool {
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_ascii_lowercase());
    text.match_indices(word).any(|(at, _)| {
        !letter(text[..at].chars().next_back()) && !letter(text[at + word.len()..].chars().next())
    })
}

fn art_for(text: &str) -> Option<&'static str> {
    let text = text.rsplit('/').next()?.to_lowercase();
    // "Switch OLED" is the console, "HDMI Switch" is not.
    let console = text.starts_with("switch") && whole_word(&text[..text.len().min(7)], "switch");
    ACTIVITY_ARTS
        .iter()
        .find(|(art, words)| {
            words.iter().any(|w| match w.strip_prefix('=') {
                Some(w) => whole_word(&text, w),
                None => text.contains(w),
            }) || (console && *art == "game" && words.contains(&"nintendo"))
        })
        .map(|(art, _)| *art)
}

/// The Logitech images older web apps stored as an activity's icon (`rf_activity_icon_type`).
fn stock_art(icon: &str) -> Option<&'static str> {
    let guid = icon.rsplit('/').next()?.get(..8)?.to_lowercase();
    Some(match guid.as_str() {
        "3bf99e7b" => "tv",
        "bab09c4a" => "movie",
        "72d0aab4" => "music",
        "dec07396" | "9d24eb35" => "game",
        "0f40f257" | "6ebd03b8" | "5f5e0c9d" => "stream",
        "468668ab" => "pc",
        _ => return None,
    })
}

/// Which icon of assets/activities an activity gets: from its own icon, else from its name,
/// else from its type.
pub fn activity_art(activity: &Activity) -> &'static str {
    let icon = activity.icon.as_deref().unwrap_or_default();
    stock_art(icon)
        .or_else(|| art_for(icon))
        .or_else(|| art_for(&activity.name))
        .or_else(|| art_for(activity.kind.as_deref()?))
        .unwrap_or("tv")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activities_have_the_hubs_icons() {
        for (icon, name, art) in [
            ("", "Watch TV", "tv"),
            ("", "Watch Apple TV", "stream"),
            ("", "Movie Night", "movie"),
            ("", "Play PS5", "game"),
            ("", "Switch OLED", "game"),
            ("", "HDMI Switch", "tv"),
            ("", "Apps", "tv"),
            ("", "Listen to vinyl", "vinyl"),
            ("", "Lamps", "bulb"),
            ("", "Good night", "night"),
            ("movie", "Watch TV", "movie"),
            ("assets/icons/music_small.png", "Watch TV", "music"),
            ("DEC07396-B858-47E8-AE50-4AB346AF1D98_small.png", "Watch TV", "game"),
            ("0123.png", "Sonos", "speaker"),
        ] {
            let a: Activity = serde_json::from_value(
                serde_json::json!({ "id": "1", "name": name, "icon": icon }),
            )
            .unwrap();
            assert_eq!(activity_art(&a), art, "{icon} {name}");
        }
        let kind = serde_json::json!({ "id": "1", "name": "Relax", "type": "ListenToMusic" });
        assert_eq!(activity_art(&serde_json::from_value(kind).unwrap()), "music");
    }
}
