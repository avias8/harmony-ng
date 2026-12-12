//! The icons, built into the binary: one outline set, drawn for this app on a 24 px grid
//! (docs/UI_DESIGN.md 14). GPUI paints an SVG in the element's text colour.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[
            $((concat!("icons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg")))),*
        ];
    };
}

icons!(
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
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

/// `icon("power")` → the path GPUI loads it by.
pub fn icon(name: &'static str) -> SharedString {
    let found = ICONS.iter().map(|(p, _)| *p).find(|p| {
        p.strip_prefix("icons/")
            .and_then(|p| p.strip_suffix(".svg"))
            == Some(name)
    });
    SharedString::new_static(found.unwrap_or("icons/alert.svg"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn icons_are_found() {
        assert_eq!(super::icon("power"), "icons/power.svg");
        assert_eq!(super::icon("nope"), "icons/alert.svg");
    }
}
