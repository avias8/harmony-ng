//! The colour and shape tokens of `docs/UI_DESIGN.md` (sections 3 to 5), dark and light.
//!
//! Surfaces are told apart by tone, not shadow; one radius per kind of surface.
//! The whole table is here, whether or not a screen uses each token yet.
#![allow(dead_code)]

use gpui::{linear_color_stop, linear_gradient, rgb, Background, Rgba};
use std::sync::atomic::{AtomicBool, Ordering};

static LIGHT: AtomicBool = AtomicBool::new(false);

/// Every app starts dark. The Companion turns this on to follow the system or the user's choice.
pub fn set_light(on: bool) {
    LIGHT.store(on, Ordering::Relaxed);
}
pub fn is_light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}
fn pick(dark: u32, light: u32) -> Rgba {
    rgb(if is_light() { light } else { dark })
}

/// The same colour, let through: for hover fills, rings and tints over any surface.
pub fn alpha(color: Rgba, a: f32) -> Rgba {
    Rgba { a, ..color }
}
/// `color` mixed over `base`, both opaque.
pub fn mix(base: Rgba, color: Rgba, amount: f32) -> Rgba {
    let part = |a: f32, b: f32| a + (b - a) * amount;
    Rgba {
        r: part(base.r, color.r),
        g: part(base.g, color.g),
        b: part(base.b, color.b),
        a: 1.,
    }
}
pub fn hex(color: Rgba) -> u32 {
    let part = |v: f32| (v.clamp(0., 1.) * 255.).round() as u32;
    part(color.r) << 16 | part(color.g) << 8 | part(color.b)
}

pub fn canvas() -> Rgba {
    pick(0x0a0e17, 0xf6f8fb)
}
pub fn nav() -> Rgba {
    pick(0x0f1522, 0xeaeff6)
}
/// The bar above a page that has no sidebar. Its buttons are keys, which `nav` hides in light.
pub fn bar() -> Rgba {
    pick(0x0f1522, 0xffffff)
}
pub fn card() -> Rgba {
    pick(0x161f2e, 0xffffff)
}
pub fn key() -> Rgba {
    pick(0x1c2739, 0xe9eef5)
}
pub fn key_raised() -> Rgba {
    pick(0x26344d, 0xdbe3ee)
}
pub fn divider() -> Rgba {
    pick(0x243045, 0xdde4ec)
}
pub fn text() -> Rgba {
    pick(0xf1f5f9, 0x0f172a)
}
pub fn text_variant() -> Rgba {
    pick(0x9ca3af, 0x475569)
}
pub fn primary() -> Rgba {
    pick(0x38bdf8, 0x0369a1)
}
pub fn on_primary() -> Rgba {
    pick(0x04263a, 0xffffff)
}
pub fn primary_container() -> Rgba {
    pick(0x0c4a6e, 0xd3ebfa)
}
pub fn on_primary_container() -> Rgba {
    pick(0xcfeafc, 0x0b4a6f)
}
pub fn running() -> Rgba {
    pick(0x10283d, 0xe0f2fe)
}
pub fn live() -> Rgba {
    pick(0x34d399, 0x047857)
}
pub fn warning() -> Rgba {
    pick(0xfbbf24, 0x8a6400)
}
pub fn error() -> Rgba {
    pick(0xfda4af, 0xbe123c)
}
pub fn power_container() -> Rgba {
    pick(0x4c1420, 0xffe4e6)
}

/// Subtle elevated surface for device stage backdrops and nested cards.
pub fn surface_elevated() -> Rgba {
    pick(0x121a28, 0xf1f5fa)
}

/// Crisp hairline border for cards and secondary buttons.
pub fn border_subtle() -> Rgba {
    pick(0x28354c, 0xd3dce8)
}

/// Highlighted border for hovered or active cards.
pub fn border_hover() -> Rgba {
    pick(0x3b4f70, 0xa9b8cb)
}

/// Bright hover state for primary cyan buttons.
pub fn primary_hover() -> Rgba {
    pick(0x5ccbfa, 0x0b7cba)
}

/// Soft emerald surface for positive status badges and live cards.
pub fn live_container() -> Rgba {
    pick(0x0d2b25, 0xd9f5ea)
}

/// Soft amber surface for warning callouts.
pub fn warning_container() -> Rgba {
    pick(0x2d210d, 0xfdf3d3)
}

/// The keys of the on-screen remote and the ring behind its arrows.
pub fn pad_key() -> Rgba {
    pick(0x1f2b3f, 0xe4eaf2)
}
pub fn pad_key_hover() -> Rgba {
    pick(0x2f4260, 0xd2dce9)
}
/// The face of a key, lit from above.
pub fn pad_face() -> Background {
    lit(pick(0x25334b, 0xedf2f8), pick(0x1a2436, 0xdfe6ef))
}
/// The face of OK, the key the hand looks for first.
pub fn ok_face() -> Background {
    lit(pick(0x5fcdfb, 0x0873b0), pick(0x2fb0ef, 0x025d92))
}
/// The edge of a key.
pub fn pad_edge() -> Rgba {
    pick(0x2b3a53, 0xd3dce7)
}
/// The page behind the cards, with a trace of `tint` at its top.
pub fn wash(tint: Rgba) -> Background {
    let top = mix(canvas(), tint, if is_light() { 0.09 } else { 0.13 });
    linear_gradient(
        180.,
        linear_color_stop(top, 0.),
        linear_color_stop(canvas(), 0.55),
    )
}
fn lit(top: Rgba, bottom: Rgba) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(top, 0.),
        linear_color_stop(bottom, 1.),
    )
}
pub fn pad_ring() -> Rgba {
    pick(0x18222f, 0xeef2f7)
}

/// The accent of one kind of activity or device, readable on a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Sky,
    Violet,
    Green,
    Coral,
    Slate,
}
pub fn tone(tone: Tone) -> Rgba {
    match tone {
        Tone::Sky => pick(0x5cc8fb, 0x0369a1),
        Tone::Violet => pick(0xb7a2fb, 0x6d3fd1),
        Tone::Green => pick(0x5edcae, 0x047857),
        Tone::Coral => pick(0xfda58c, 0xb83a16),
        Tone::Slate => pick(0xa9b9cf, 0x475569),
    }
}

/// A push button. On a phone it is a pill.
pub const RADIUS_BUTTON: f32 = if cfg!(target_os = "android") { 999. } else { 11. };

/// Radii (section 5).
pub const RADIUS_FIELD: f32 = 8.0;
pub const RADIUS_SMALL_CARD: f32 = 14.0;
pub const RADIUS_CARD: f32 = 20.0;
