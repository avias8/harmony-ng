// GPUI Remote Theme Studio — built on demrios-de/harmony-ng-theme-studio (MIT, Discussion #970).
// Shares the exact theme.json schema, RGB565 math, validation, and .tar.gz packaging as Fork PR #93.

pub mod archive;
pub mod color;
pub mod model;
pub mod preview;
#[cfg(all(test, target_os = "macos"))]
mod screens;
pub mod view;

pub use preview::{PreviewItem, PreviewScreen};
pub use view::{ApplySlot, InstallCallback, StudioTab, ThemeStudioView};
