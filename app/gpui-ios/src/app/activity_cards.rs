//! The icon of an activity (assets/activities) as other pages use it, and its light behind them.

use super::{HngApp, ui};
use crate::hub::{Activity, activity_devices};
use gpui::{
    Animation, AnimationExt as _, Div, ObjectFit, SharedString, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, rgb,
};
use std::time::Duration;

/// A card's colours, light corner first. The text on them is white.
pub(super) fn poster(art: &str) -> (u32, u32) {
    match art {
        "stream" => (0x4a56ea, 0x15184f),
        "movie" => (0x9a45d6, 0x33104f),
        "game" => (0x0fa277, 0x053a33),
        "film" => (0xe0405f, 0x4f0f2c),
        "projector" => (0x2f78e8, 0x10235f),
        "disc" | "satellite" | "pc" => (0x1f8fd8, 0x0b3260),
        "bulb" | "sunrise" => (0xe39a2c, 0x6a3a10),
        "night" => (0x5a5ee6, 0x1a1c58),
        "fire" => (0xe8602c, 0x641c12),
        "fan" => (0x18a5a0, 0x07393f),
        "power" => (0xd94a5e, 0x541626),
        "vinyl" => (0xe9793a, 0x6d2013),
        "speaker" | "music" | "soundbar" => (0xe0457a, 0x5c1035),
        _ => (0x1a7fdc, 0x0b2a66),
    }
}

fn face(art: &str) -> gpui::Background {
    let (light, dark) = poster(art);
    linear_gradient(
        150.,
        linear_color_stop(rgb(light), 0.),
        linear_color_stop(rgb(dark), 1.),
    )
}

/// The artwork in a soft light of its own, `side` wide and high. The light ends inside that, as
/// GPUI does not clip to a card's round corners.
pub(super) fn artwork(art: &'static str, side: f32) -> Div {
    div()
        .relative()
        .flex_none()
        .size(px(side))
        .child(img(crate::assets::ACTIVITY_LIGHT).absolute().inset_0().size_full().opacity(0.5))
        .child(
            img(crate::assets::activity(art))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Contain),
        )
}

/// The artwork on a small tile of its card's colours, for a row of a list.
pub(super) fn small(art: &'static str, side: f32) -> Div {
    div()
        .flex_none()
        .size(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(side * 0.3))
        .bg(face(art))
        .child(artwork(art, side * 1.04))
}

/// How large the artwork of a starting activity is.
pub(super) const STARTING: f32 = 200.;

/// The artwork of what is starting, large, with its light going out from it.
pub(super) fn starting(art: &'static str) -> Div {
    let mut view = div().relative().flex_none().size(px(STARTING));
    for i in 0..2usize {
        view = view.child(
            div().absolute().rounded_full().bg(rgb(poster(art).0)).with_animation(
                ("starting", i),
                Animation::new(Duration::from_millis(2600)).repeat(),
                move |el, t| {
                    let t = (t + i as f32 / 2.) % 1.;
                    let side = STARTING * (0.7 + 0.8 * t);
                    el.left(px((STARTING - side) / 2.))
                        .top(px((STARTING - side) / 2.))
                        .size(px(side))
                        .opacity(0.34 * (1. - t) * (t * 6.).min(1.))
                },
            ),
        );
    }
    view.child(artwork(art, STARTING).absolute().inset_0())
}

impl HngApp {
    /// The names of what an activity uses.
    pub(super) fn used_devices(&self, a: &Activity) -> SharedString {
        // What tells it apart comes first: a TV and receiver are in almost every activity.
        let mut used = activity_devices(a, &self.devices);
        used.sort_by_key(|d| {
            self.activities.iter().filter(|a| a.device_ids.contains(&d.id)).count()
        });
        let names: Vec<_> = used.into_iter().map(|d| d.name).collect();
        if !names.is_empty() {
            names.join(", ").into()
        } else if a.device_ids.is_empty() {
            // Older configurations can have command sequences with devices but no deviceIds list.
            "Start activity".into()
        } else if a.device_ids.len() == 1 {
            "1 device".into()
        } else {
            format!("{} devices", a.device_ids.len()).into()
        }
    }

    /// The light behind a page, in the colours of what is on or on its way.
    pub(super) fn home_light(&mut self) -> Div {
        let going = self.target.as_deref().or(self.pending.as_deref());
        let art = match going {
            Some(id) => self.activities.iter().find(|a| a.id == id),
            None => self.running_activity(),
        }
        .map_or("tv", ui::activity_art);
        div().absolute().inset_0().overflow_hidden().children(self.light(art).map(|image| {
            img(image).size_full().object_fit(ObjectFit::Fill).opacity(0.8)
        }))
    }
}
