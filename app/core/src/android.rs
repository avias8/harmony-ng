//! Android app-private paths and key provider. No dependency on a UI runtime.
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};
use zeroize::Zeroizing;

pub type ReadKey = fn(&Path) -> Option<Zeroizing<Vec<u8>>>;
static APP: OnceLock<(PathBuf, ReadKey)> = OnceLock::new();

pub fn register(files: PathBuf, read: ReadKey) {
    if files.is_absolute() {
        let _ = APP.set((files, read));
    }
}

pub fn files() -> Option<&'static Path> {
    APP.get().map(|(files, _)| files.as_path())
}

pub(crate) fn load(path: &Path) -> Option<Zeroizing<Vec<u8>>> {
    (APP.get()?.1)(path)
}
