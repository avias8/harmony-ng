//! Draws `HNG_DEMO` states to PNG files with the real text and Metal renderer, and no window:
//! `HNG_SCREENS=handset-address,handset-conflict HNG_SCREENS_DIR=/tmp/screens \
//!  cargo test --bin harmony-ng-setup screens:: -- --ignored`
use super::*;
use gpui::HeadlessAppContext;
use std::sync::Arc;

#[test]
#[ignore = "writes pictures for a visual review"]
fn render() {
    let states = std::env::var("HNG_SCREENS").expect("HNG_SCREENS");
    let folder = std::path::PathBuf::from(std::env::var_os("HNG_SCREENS_DIR").expect("folder"));
    for state in states.split(',') {
        for (name, width, height) in [("window", 904.0, 768.0), ("smallest", 560.0, 520.0)] {
            let mut app = HeadlessAppContext::with_platform(
                Arc::new(gpui_platform_apple::AppleTextSystem::new()),
                Arc::new(()),
                gpui_platform::current_headless_renderer,
            );
            let window = app
                .open_window(size(px(width), px(height)), |window, cx| {
                    cx.new(|cx| {
                        let mut setup = Setup::with_backend(Backend::Simulated, window, cx);
                        setup.open_on(state, window, cx);
                        setup
                    })
                })
                .unwrap();
            app.run_until_parked();
            app.capture_screenshot(window.into())
                .unwrap()
                .save(folder.join(format!("{state}-{name}.png")))
                .unwrap();
        }
    }
}
