//! Harmony-NG Hub discovery on iOS with `NWBrowser`, the Network framework's Bonjour browser.
//! The shell uses it on iOS only (`app/shell/src/lib.rs`); macOS uses DNS-SD directly.

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

pub use models::*;

#[cfg(mobile)]
mod mobile;

mod error;
mod models;

pub use error::{Error, Result};

#[cfg(mobile)]
pub use mobile::HngBonjour;

/// Access to the plugin from any `Manager` (app, handle, window).
#[cfg(mobile)]
pub trait HngBonjourExt<R: Runtime> {
    fn hng_bonjour(&self) -> Option<tauri::State<'_, HngBonjour<R>>>;
}

#[cfg(mobile)]
impl<R: Runtime, T: Manager<R>> HngBonjourExt<R> for T {
    fn hng_bonjour(&self) -> Option<tauri::State<'_, HngBonjour<R>>> {
        self.try_state::<HngBonjour<R>>()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("hng-bonjour")
        .setup(|_app, _api| {
            #[cfg(mobile)]
            {
                let plugin = mobile::init(_app, _api)?;
                _app.manage(plugin);
            }
            Ok(())
        })
        .build()
}
