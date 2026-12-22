//! The product artwork and icons, built into the binary: one outline set, drawn for this app on a 24 px grid
//! (docs/UI_DESIGN.md 14). GPUI paints an SVG in the element's text colour.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub const HUB_PHOTO: &str = "products/harmony-hub.png";
pub const APP_ICON: &str = "brand/harmony-ng.png";

macro_rules! product {
    ($file:literal) => {
        (
            concat!("products/", $file),
            include_bytes!(concat!("../assets/products/", $file)),
        )
    };
}

macro_rules! scene {
    ($name:literal) => {
        (
            concat!("scenes/", $name, ".webp"),
            include_bytes!(concat!("../assets/scenes/", $name, ".webp")),
        )
    };
}

/// The lit edge of a card, 0.7 times as wide as high (scripts/scenes/finish.py).
pub const CARD_EDGE: &str = "scenes/edge.webp";

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ASSETS: &[(&str, &[u8])] = &[
            (APP_ICON, include_bytes!("../../shell/icons/ios/AppIcon-40x40@2x.png")),
            product!("harmony-hub.png"),
            product!("harmony-elite.png"),
            product!("harmony-950.png"),
            product!("harmony-ultimate.png"),
            product!("harmony-ultimate-home.png"),
            product!("harmony-touch.png"),
            product!("harmony-companion.png"),
            product!("harmony-smart-control.png"),
            product!("ps3-bd.png"),
            scene!("edge"),
            scene!("cinema"),
            scene!("cinema-square"),
            scene!("cinema-tile"),
            scene!("living"),
            scene!("living-square"),
            scene!("living-tile"),
            scene!("evening"),
            scene!("evening-square"),
            scene!("evening-tile"),
            scene!("game"),
            scene!("game-square"),
            scene!("game-tile"),
            scene!("desk"),
            scene!("desk-square"),
            scene!("desk-tile"),
            scene!("record"),
            scene!("record-square"),
            scene!("record-tile"),
            scene!("speaker"),
            scene!("speaker-square"),
            scene!("speaker-tile"),
            scene!("lamp"),
            scene!("lamp-square"),
            scene!("lamp-tile"),
            scene!("morning"),
            scene!("morning-square"),
            scene!("morning-tile"),
            $((concat!("icons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg")))),*
        ];
    };
}

icons!(
    "devices",
    "dpad",
    "gesture",
    "keyboard",
    "star",
    "light",
    "shade",
    "touchpad",
    "lock",
    "unlock",
    "arrow-right",
    "signal",
    "subtitles",
    "sliders",
    "input",
    "eject",
    "skip-forward",
    "skip-back",
    "account",
    "alert",
    "back",
    "check",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "chevron-up",
    "close",
    "fix",
    "forward",
    "game",
    "home",
    "hub",
    "list",
    "menu",
    "minus",
    "more",
    "movie",
    "music",
    "mute",
    "pause",
    "play",
    "plus",
    "power",
    "record",
    "rewind",
    "search",
    "start",
    "stop",
    "tv",
    "volume",
    "remote",
    "download",
    "trash",
    "expand",
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ASSETS
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ASSETS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

/// `icon("power")` → the path GPUI loads it by.
pub fn icon(name: &'static str) -> SharedString {
    let found = ASSETS.iter().map(|(p, _)| *p).find(|p| {
        p.strip_prefix("icons/")
            .and_then(|p| p.strip_suffix(".svg"))
            == Some(name)
    });
    SharedString::new_static(found.unwrap_or("icons/alert.svg"))
}

/// A scene of an activity (`activity_cards`, scripts/scenes): "" for its card, "-square" for the page while it starts and "-tile" for a small tile.
pub fn scene(name: &str, part: &str) -> SharedString {
    let found = ASSETS.iter().map(|(p, _)| *p).find(|p| {
        p.strip_prefix("scenes/").and_then(|p| p.strip_suffix(".webp")).and_then(|p| p.strip_prefix(name))
            == Some(part)
    });
    SharedString::new_static(found.unwrap_or("scenes/living.webp"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn hub_photo_is_available_offline() {
        use gpui::AssetSource;
        let png = super::Assets.load(super::HUB_PHOTO).unwrap().unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(
            super::Assets
                .list("products/")
                .unwrap()
                .iter()
                .any(|path| path == super::HUB_PHOTO)
        );
    }

    #[test]
    fn icons_are_found() {
        assert_eq!(super::icon("power"), "icons/power.svg");
        assert_eq!(super::icon("nope"), "icons/alert.svg");
    }
}
