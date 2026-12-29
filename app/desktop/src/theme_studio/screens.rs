// Headless Metal screenshot renderer for visual verification of the GPUI Theme Studio:
// HNG_TS_DIR=/path/to/out cargo test --manifest-path app/desktop/Cargo.toml --lib theme_studio::screens:: -- --ignored

use super::view::ThemeStudioView;
use gpui::{size, AppContext, HeadlessAppContext, px};
use std::sync::Arc;

#[test]
#[ignore = "writes PNG screenshots for visual review"]
fn render_studio_shots() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("HNG_TS_DIR").expect("set HNG_TS_DIR to output directory"),
    );
    std::fs::create_dir_all(&dir).unwrap();

    for (name, state) in [
        ("01-gpui-studio-presets.png", "presets"),
        ("02-gpui-studio-colors.png", "colors"),
        ("03-gpui-studio-layout-grid.png", "layout"),
        ("04-gpui-studio-export.png", "export"),
    ] {
        let mut app = HeadlessAppContext::with_platform(
            Arc::new(gpui_platform_apple::AppleTextSystem::new()),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        let window = app
            .open_window(size(px(1160.0), px(820.0)), |window, cx| {
                cx.new(|cx| {
                    let mut view =
                        ThemeStudioView::new(window, cx, 1, Vec::new(), Vec::new(), None, None);
                    view.set_demo_state(state, cx);
                    view
                })
            })
            .unwrap();
        app.run_until_parked();
        app.capture_screenshot(window.into())
            .unwrap()
            .save(dir.join(name))
            .unwrap();
    }
}
