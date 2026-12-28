//! UI shared by the two native desktop executables.
use gpui::{Image, ImageFormat};
use std::sync::Arc;

#[path = "../../platform_actions.rs"]
pub mod platform_actions;
pub mod account_form;
#[cfg(target_os = "android")]
#[path = "../../gpui-android/desktop/vault.rs"]
mod android_vault;
#[cfg(target_os = "linux")]
mod linux_vault;
#[cfg(target_os = "macos")]
mod mac_vault;
pub mod equipment;
pub mod inputs;
#[path = "companion/icons.rs"]
pub mod icons;
pub mod motion;
pub mod remote_art;
pub mod scroll;
pub mod text_field;
pub mod theme;
#[cfg(not(target_os = "android"))]
pub mod theme_studio;
pub mod ui_font;
pub mod window_frame;

// An inactive wizard window may not receive another frame after an async
// image load. Decode the small embedded assets once, before their first paint.
pub fn bundled_image(format: ImageFormat, bytes: &[u8]) -> Arc<gpui::RenderImage> {
    #[cfg(not(target_os = "android"))]
    let renderer = gpui::SvgRenderer::new(Arc::new(()));
    // The Android build's newer GPUI renders SVG text with the app's fonts, so
    // its renderer comes from the running app: see `use_app_svg_renderer`.
    #[cfg(target_os = "android")]
    let renderer = APP_SVG_RENDERER
        .get()
        .expect("call use_app_svg_renderer before drawing bundled artwork")
        .clone();
    Image::from_bytes(format, bytes.to_vec())
        .to_image_data(renderer)
        .expect("invalid bundled artwork")
}

#[cfg(target_os = "android")]
static APP_SVG_RENDERER: std::sync::OnceLock<gpui::SvgRenderer> = std::sync::OnceLock::new();

/// Keeps the app's SVG renderer for [`bundled_image`]. Call once when the app starts.
#[cfg(target_os = "android")]
pub fn use_app_svg_renderer(cx: &gpui::App) {
    APP_SVG_RENDERER.get_or_init(|| cx.svg_renderer());
}

pub mod input_art {
    include!(concat!(env!("OUT_DIR"), "/input_art.rs"));
    pub fn thumbnail(height: f32) -> gpui::Div {
        use gpui::{div, img, prelude::*, px};
        div()
            .flex_none()
            .w(px(height * SIZE.0 as f32 / SIZE.1 as f32))
            .h(px(height))
            .child(img(image()).size_full())
    }
    pub fn image() -> std::sync::Arc<gpui::RenderImage> {
        static PHOTO: std::sync::LazyLock<std::sync::Arc<gpui::RenderImage>> =
            std::sync::LazyLock::new(|| {
                crate::bundled_image(
                    gpui::ImageFormat::Png,
                    include_bytes!(env!("PS3_INPUT_IMAGE")),
                )
            });
        PHOTO.clone()
    }
}
pub mod demo_home;
pub mod map_error;
#[path = "companion/mapper.rs"]
pub mod mapper;
#[path = "companion/model.rs"]
pub mod model;
