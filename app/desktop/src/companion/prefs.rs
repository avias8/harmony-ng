//! The Companion's own choices on this computer. Nothing here is about a Hub.
use gpui::{Window, WindowAppearance};
use hng_desktop::theme;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    System,
    Dark,
    Light,
}

fn folder() -> Option<PathBuf> {
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(windows) {
        Some(var("APPDATA")?.join("Harmony-NG"))
    } else if cfg!(target_os = "macos") {
        Some(var("HOME")?.join("Library/Application Support/Harmony-NG"))
    } else {
        let base = var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?;
        Some(base.join("harmony-ng"))
    }
}
fn file() -> Option<PathBuf> {
    // Tests must not read or change the choices of whoever runs them.
    if cfg!(test) {
        return None;
    }
    Some(folder()?.join("companion.json"))
}

impl Look {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
    fn light(self, system: WindowAppearance) -> bool {
        match self {
            Self::System => matches!(
                system,
                WindowAppearance::Light | WindowAppearance::VibrantLight
            ),
            Self::Dark => false,
            Self::Light => true,
        }
    }
    pub fn apply(self, window: &Window) {
        theme::set_light(self.light(window.appearance()))
    }

    pub fn load() -> Self {
        file().map(|path| Self::read(&path)).unwrap_or_default()
    }
    fn read(path: &Path) -> Self {
        let saved = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .unwrap_or_default();
        [Self::Dark, Self::Light]
            .into_iter()
            .find(|look| saved["appearance"] == look.label())
            .unwrap_or_default()
    }
    pub fn save(self) {
        // The choice still holds until the app closes when it can't be saved.
        if let Some(path) = file() {
            let _ = self.write(&path);
        }
    }
    fn write(self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, json!({"appearance": self.label()}).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_kept_and_a_damaged_file_means_the_system() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/companion.json");
        assert_eq!(Look::read(&path), Look::System);
        for look in [Look::Light, Look::Dark, Look::System] {
            look.write(&path).unwrap();
            assert_eq!(Look::read(&path), look);
        }
        std::fs::write(&path, "{").unwrap();
        assert_eq!(Look::read(&path), Look::System);
    }

    #[test]
    fn the_system_decides_unless_one_was_chosen() {
        use WindowAppearance as W;
        assert!(Look::System.light(W::Light) && Look::System.light(W::VibrantLight));
        assert!(!Look::System.light(W::Dark) && !Look::Dark.light(W::Light));
        assert!(Look::Light.light(W::Dark));
    }
}
