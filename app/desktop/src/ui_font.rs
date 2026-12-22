//! The font of the desktop apps' own text.
use gpui::{App, SharedString};

/// The interface fonts of the common Linux desktops, the most fitting first.
#[cfg(any(test, target_os = "linux"))]
const LINUX: [&str; 11] = [
    "Adwaita Sans",
    "Inter",
    "Ubuntu Sans",
    "Ubuntu",
    "Cantarell",
    "Noto Sans",
    "Open Sans",
    "Roboto",
    "DejaVu Sans",
    "Liberation Sans",
    "Arial",
];

/// GPUI's name for the system's font means a font on Linux that is rarely installed, and what it
/// then falls back to has one weight: titles come out as thin as the text below them. So an
/// installed family is named there. Windows and macOS know their own.
pub fn family(cx: &App) -> SharedString {
    static NAME: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
    #[cfg(target_os = "linux")]
    let find = || first(&cx.text_system().all_font_names());
    #[cfg(not(target_os = "linux"))]
    let find = || {
        let _ = cx;
        None
    };
    NAME.get_or_init(|| find().unwrap_or(".SystemUIFont"))
        .to_owned()
        .into()
}

#[cfg(any(test, target_os = "linux"))]
fn first(installed: &[String]) -> Option<&'static str> {
    LINUX
        .into_iter()
        .find(|name| installed.iter().any(|font| font == name))
}

#[test]
fn a_font_that_is_installed_is_chosen() {
    let fonts = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(
        first(&fonts(&["DejaVu Sans", "Noto Sans Mono"])),
        Some("DejaVu Sans")
    );
    assert_eq!(
        first(&fonts(&["Noto Sans", "Cantarell"])),
        Some("Cantarell")
    );
    assert_eq!(first(&fonts(&["Comic Neue"])), None);
}
