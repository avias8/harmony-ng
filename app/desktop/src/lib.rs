//! UI shared by the two native desktop executables.
use gpui::{Image, ImageFormat};
use std::sync::Arc;

pub mod account_form;
pub mod equipment;
#[path = "companion/icons.rs"]
pub mod icons;
pub mod remote_art;
pub mod text_field;
pub mod theme;

// An inactive wizard window may not receive another frame after an async
// image load. Decode the small embedded assets once, before their first paint.
pub fn bundled_image(format: ImageFormat, bytes: &[u8]) -> Arc<gpui::RenderImage> {
    Image::from_bytes(format, bytes.to_vec())
        .to_image_data(gpui::SvgRenderer::new(Arc::new(())))
        .expect("invalid bundled artwork")
}
