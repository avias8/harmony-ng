//! Android services shared by Setup and Companion.
use std::{path::PathBuf, sync::OnceLock};
static FILES: OnceLock<PathBuf> = OnceLock::new();

pub struct Switch;

pub fn initialize(dir: Option<PathBuf>) {
    if let Some(path) = dir.filter(|path| path.is_absolute()) {
        let _ = FILES.set(path);
    }
}
pub fn files() -> Option<PathBuf> {
    FILES.get().cloned()
}
