//! Where the Companion's window was when it quit, so that it opens there again.
//!
//! GPUI gives and takes a window's bounds from the corner of the display it is on, so the display
//! is saved with them.

use gpui::{point, px, size, App, Bounds, DisplayId, Pixels, Window};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    display: Option<String>,
    bounds: Bounds<Pixels>,
}

fn file() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|v| !v.is_empty())?;
    Some(
        PathBuf::from(home)
            .join("Library/Application Support/Harmony-NG")
            .join("companion-window.json"),
    )
}

impl Placement {
    /// The window's place now, or None in full screen, where the place before it still counts.
    ///
    /// GPUI opens a window with the size of its content but measures it with the title bar, which
    /// would make it that much taller each time.
    pub fn of(window: &Window, cx: &App) -> Option<Self> {
        if window.is_fullscreen() {
            return None;
        }
        Some(Self {
            display: window
                .display(cx)
                .and_then(|d| d.uuid().ok())
                .map(|id| id.to_string()),
            bounds: Bounds::new(window.bounds().origin, window.viewport_size()),
        })
    }

    pub fn save(&self) {
        // A window that opens at its first size again is no reason to stop anyone from quitting.
        if let Some(path) = file() {
            let _ = self.write(&path);
        }
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let b = self.bounds;
        let row = json!({
            "display": self.display,
            "x": f32::from(b.origin.x),
            "y": f32::from(b.origin.y),
            "width": f32::from(b.size.width),
            "height": f32::from(b.size.height),
        });
        std::fs::write(path, row.to_string())
    }

    fn read(path: &Path) -> Option<Self> {
        let row: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        let number = |key: &str| {
            let n = row.get(key)?.as_f64()? as f32;
            n.is_finite().then(|| px(n))
        };
        Some(Self {
            display: row["display"].as_str().map(str::to_owned),
            bounds: Bounds::new(
                point(number("x")?, number("y")?),
                size(number("width")?, number("height")?),
            ),
        })
    }

    /// The saved bounds, kept inside `area` and no smaller than the window may be.
    fn inside(&self, area: Bounds<Pixels>, least: gpui::Size<Pixels>) -> Bounds<Pixels> {
        let size = self.bounds.size.min(&area.size).max(&least);
        let last =
            area.origin + point(area.size.width - size.width, area.size.height - size.height);
        Bounds::new(self.bounds.origin.min(&last).max(&area.origin), size)
    }
}

/// The display and bounds to open the window with. The size alone is kept when the display it was
/// on is no longer connected.
pub fn restore(least: gpui::Size<Pixels>, cx: &App) -> Option<(Option<DisplayId>, Bounds<Pixels>)> {
    let saved = Placement::read(&file()?)?;
    let display = saved.display.as_ref().and_then(|id| {
        cx.displays()
            .into_iter()
            .find(|d| d.uuid().is_ok_and(|found| found.to_string() == *id))
    });
    if let Some(display) = display {
        let bounds = saved.inside(display.visible_bounds(), least);
        return Some((Some(display.id()), bounds));
    }
    let area = cx.primary_display()?.visible_bounds();
    let size = saved.inside(area, least).size;
    Some((None, Bounds::centered(None, size, cx)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }
    fn placed(b: Bounds<Pixels>) -> Placement {
        Placement {
            display: Some("37d8832a-2d66-02ca-b9f7-8f30a301b230".into()),
            bounds: b,
        }
    }

    #[test]
    fn placement_survives_a_restart_and_a_damaged_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Harmony-NG/companion-window.json");
        assert_eq!(Placement::read(&path), None);
        let saved = placed(bounds(120., 80., 900.5, 700.));
        saved.write(&path).unwrap();
        assert_eq!(Placement::read(&path), Some(saved));
        for text in ["", "{", "[]", r#"{"x":1,"y":2,"width":"wide","height":4}"#] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(Placement::read(&path), None, "{text}");
        }
    }

    #[test]
    fn placement_stays_on_the_display() {
        let area = bounds(0., 25., 1440., 800.);
        let least = size(px(386.), px(510.));
        let kept = bounds(200., 60., 900., 700.);
        assert_eq!(placed(kept).inside(area, least), kept);
        // Off the right and bottom edges, then above the menu bar.
        let low = placed(bounds(3000., 2000., 900., 700.));
        assert_eq!(low.inside(area, least), bounds(540., 125., 900., 700.));
        let high = placed(bounds(-50., -90., 900., 700.));
        assert_eq!(high.inside(area, least), bounds(0., 25., 900., 700.));
        // From a larger display, and smaller than the window may be.
        let large = placed(bounds(10., 30., 2500., 1400.));
        assert_eq!(large.inside(area, least), area);
        let tiny = placed(bounds(10., 30., 1., 1.));
        assert_eq!(tiny.inside(area, least), bounds(10., 30., 386., 510.));
    }
}
