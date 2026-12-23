//! The scene of an activity (assets/scenes) as the pages use it, and its light behind them.

use super::{HngApp, ui};
use crate::{
    artwork, assets,
    hub::{Activity, activity_devices},
};
use gpui::{
    Animation, AnimationExt as _, Div, AssetSource as _, Hsla, ObjectFit, RenderImage, SharedString, div, img, prelude::*, px,
    rgb,
};
use std::{cell::RefCell, collections::HashMap, sync::Arc, time::Duration};

/// The scenes that fit a kind of activity (`ui::activity_kind`), the best one first.
fn scenes_for(kind: &str) -> &'static [&'static str] {
    match kind {
        "stream" => &["living", "evening"],
        "movie" | "film" | "disc" | "projector" => &["cinema", "evening"],
        "game" => &["game", "desk"],
        "pc" => &["desk"],
        "music" | "speaker" | "soundbar" => &["speaker", "record"],
        "vinyl" => &["record", "speaker"],
        "bulb" | "night" | "fire" | "fan" | "power" => &["lamp"],
        "sunrise" => &["morning"],
        _ => &["evening", "living"],
    }
}

/// What the scene shows. A TV or music icon says little, so there the name may tell more.
fn scene_kind(a: &Activity) -> &'static str {
    let kind = ui::activity_kind(a);
    let named = ui::kind_for(&a.name).unwrap_or(kind);
    match (kind, named) {
        ("tv", "stream" | "projector" | "satellite") | ("music", "vinyl") => named,
        _ => kind,
    }
}

/// Each activity's scene. A second one of a kind gets another scene that fits, if one is free.
fn scenes(kinds: &[&str]) -> Vec<&'static str> {
    let first = |i: usize| scenes_for(kinds[i])[0];
    let mut taken: Vec<_> = (0..kinds.len()).map(first).collect();
    (0..kinds.len())
        .map(|i| {
            if (0..i).all(|before| first(before) != first(i)) {
                return first(i);
            }
            let free = scenes_for(kinds[i]).iter().find(|s| !taken.contains(s));
            taken.extend(free);
            free.copied().unwrap_or(first(i))
        })
        .collect()
}

/// The colour of a scene's light.
fn colour(scene: &str) -> u32 {
    match scene {
        "cinema" => 0xe08a3c,
        "evening" => 0x4f9a8c,
        "game" => 0xc93a9a,
        "desk" => 0x3f7cf0,
        "record" => 0xe0622c,
        "speaker" => 0xe0506a,
        "lamp" => 0xd9935a,
        "morning" => 0xe8a87a,
        _ => 0x7a62f0,
    }
}

/// The dark colour of a scene, for text to stand on beside or over its picture.
pub(super) fn panel(scene: &str) -> Hsla {
    let mix = |shift: u32| {
        let part = |c: u32| ((c >> shift) & 0xff) as f32 / 255.;
        part(0x07080d) * 0.84 + part(colour(scene)) * 0.16
    };
    gpui::Rgba { r: mix(16), g: mix(8), b: mix(0), a: 1. }.into()
}

/// Where the square of a scene lies in its card: left, top and side, of a card one wide. The same
/// numbers as SQUARES in scripts/scenes/finish.py.
pub(super) fn square_in_card(scene: &str) -> (f32, f32, f32) {
    let (x, y, side): (f32, f32, f32) = match scene {
        "cinema" => (0.5, 0.30, 0.88),
        "evening" => (0.52, 0.36, 0.96),
        "record" => (0.60, 0.36, 0.8),
        "game" => (0.5, 0.36, 0.96),
        "speaker" => (0.47, 0.40, 0.9),
        "lamp" => (0.5, 0.38, 0.98),
        "desk" => (0.52, 0.36, 0.98),
        "morning" => (0.52, 0.38, 0.96),
        _ => (0.5, 0.31, 0.84),
    };
    ((x - side / 2.).clamp(0., 1. - side), (y / 0.7 - side / 2.).max(0.), side)
}

/// The light behind a page with this scene, drawn once.
pub(super) fn light(scene: &'static str) -> Option<Arc<RenderImage>> {
    thread_local! {
        static LIGHTS: RefCell<HashMap<&'static str, Option<Arc<RenderImage>>>> = RefCell::default();
    }
    LIGHTS.with_borrow_mut(|lights| {
        let draw = || {
            let tile = assets::Assets.load(&assets::scene(scene, "-tile")).ok()??;
            artwork::scene_light(&tile)
        };
        lights.entry(scene).or_insert_with(draw).clone()
    })
}

/// The scene as a small tile.
pub(super) fn small(scene: &str, side: f32) -> Div {
    div().flex_none().size(px(side)).child(
        img(assets::scene(scene, "-tile"))
            .size_full()
            .rounded(px(side * 0.3))
            .object_fit(ObjectFit::Cover),
    )
}

/// How large the scene of a starting activity is, and how round.
pub(super) const STARTING: f32 = 232.;
pub(super) const STARTING_ROUND: f32 = 52.;

/// The scene of what is starting, with its light going out from it.
pub(super) fn starting(scene: &'static str) -> Div {
    let mut view = div().relative().flex_none().size(px(STARTING));
    for i in 0..2usize {
        view = view.child(
            div().absolute().bg(rgb(colour(scene))).with_animation(
                ("starting", i),
                Animation::new(Duration::from_millis(2600)).repeat(),
                move |el, t| {
                    let t = (t + i as f32 / 2.) % 1.;
                    let out = STARTING * 0.2 * t;
                    el.left(px(-out))
                        .top(px(-out))
                        .size(px(STARTING + 2. * out))
                        .rounded(px(STARTING_ROUND + out))
                        .opacity(0.3 * (1. - t) * (t * 6.).min(1.))
                },
            ),
        );
    }
    view.child(
        img(assets::scene(scene, "-square"))
            .absolute()
            .inset_0()
            .size_full()
            .rounded(px(STARTING_ROUND))
            .object_fit(ObjectFit::Cover),
    )
}

impl HngApp {
    /// Each activity's scene, in the order of the activities.
    pub(super) fn scenes(&self) -> Vec<&'static str> {
        scenes(&self.activities.iter().map(scene_kind).collect::<Vec<_>>())
    }

    pub(super) fn scene_of(&self, id: &str) -> Option<&'static str> {
        let i = self.activities.iter().position(|a| a.id == id)?;
        self.scenes().get(i).copied()
    }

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

    /// The light behind a page, from the scene of what is on or on its way, else of the activity
    /// last looked at.
    pub(super) fn home_light(&self) -> Div {
        let going = self.target.as_deref().or(self.pending.as_deref());
        let scene = match going {
            Some(id) => self.scene_of(id),
            None => match self.running_activity() {
                Some(a) => self.scene_of(&a.id),
                None => self.scenes().get(self.carousel_card()).copied(),
            },
        };
        div().absolute().inset_0().overflow_hidden().children(
            light(scene.unwrap_or("living"))
                .map(|light| img(light).size_full().object_fit(ObjectFit::Fill).opacity(0.75)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activities_look_different_while_scenes_last() {
        assert_eq!(scenes(&["tv", "tv", "tv"]), ["evening", "living", "evening"]);
        // The second TV leaves the living room to the streaming box.
        assert_eq!(scenes(&["tv", "tv", "stream"]), ["evening", "evening", "living"]);
        assert_eq!(scenes(&["music", "vinyl", "game", "game"]), ["speaker", "record", "game", "desk"]);
        assert!(scenes(&[]).is_empty());
    }

    #[test]
    fn every_kind_has_its_pictures() {
        for (kind, _) in ui::ACTIVITY_KINDS {
            for scene in scenes_for(kind) {
                for part in ["", "-square", "-tile"] {
                    assert_eq!(assets::scene(scene, part), format!("scenes/{scene}{part}.webp"));
                }
            }
        }
    }
}
