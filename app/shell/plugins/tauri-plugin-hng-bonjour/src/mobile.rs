use serde::de::DeserializeOwned;
use tauri::{
    plugin::{PluginApi, PluginHandle},
    AppHandle, Runtime,
};

use crate::models::*;

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_hng_bonjour);

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> crate::Result<HngBonjour<R>> {
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_hng_bonjour)?;
    #[cfg(not(target_os = "ios"))]
    let handle = {
        let _ = api;
        return Err(crate::Error::Unsupported("unsupported"));
    };
    #[allow(unreachable_code)]
    Ok(HngBonjour(handle))
}

/// The Swift `BonjourPlugin`.
pub struct HngBonjour<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> HngBonjour<R> {
    /// Browses `_harmony-ng._tcp` for about `timeout_ms` and resolves what answered. Blocks.
    pub fn browse(&self, timeout_ms: u64) -> crate::Result<Vec<BonjourHub>> {
        let response: BrowseResponse = self
            .0
            .run_mobile_plugin("browse", BrowseRequest { timeout_ms })?;
        Ok(response.hubs)
    }
}
