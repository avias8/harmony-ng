//! Colours from the Svelte app's dark theme (`app/ui/src/lib/design/tokens.css`,
//! docs/UI_DESIGN.md 3.1), so the two apps look alike.

use gpui::{Hsla, rgb, rgba};

pub fn canvas() -> Hsla {
    rgb(0x0a0e17).into()
}
pub fn nav() -> Hsla {
    rgb(0x0f1522).into()
}
pub fn card() -> Hsla {
    rgb(0x161f2e).into()
}
pub fn key() -> Hsla {
    rgb(0x1c2739).into()
}
pub fn key_raised() -> Hsla {
    rgb(0x26344d).into()
}
pub fn border() -> Hsla {
    rgb(0x243045).into()
}
pub fn field() -> Hsla {
    rgb(0x0f1522).into()
}
pub fn text() -> Hsla {
    rgb(0xf1f5f9).into()
}
pub fn muted() -> Hsla {
    rgb(0x9ca3af).into()
}
pub fn accent() -> Hsla {
    rgb(0x38bdf8).into()
}
pub fn on_accent() -> Hsla {
    rgb(0x04263a).into()
}
pub fn accent_container() -> Hsla {
    rgb(0x0c4a6e).into()
}
pub fn on_accent_container() -> Hsla {
    rgb(0xcfeafc).into()
}
pub fn running() -> Hsla {
    rgb(0x10283d).into()
}
pub fn live() -> Hsla {
    rgb(0x34d399).into()
}
pub fn error() -> Hsla {
    rgb(0xfda4af).into()
}
pub fn power() -> Hsla {
    rgb(0x4c1420).into()
}
pub fn on_power() -> Hsla {
    rgb(0xfda4af).into()
}
pub fn selection() -> Hsla {
    rgba(0x38bdf855).into()
}
