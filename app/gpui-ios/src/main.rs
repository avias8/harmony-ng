//! Experiment: the Harmony-NG remote as a native Rust app drawn with GPUI, the same code on iOS and
//! macOS. See README.md.

#[cfg(target_os = "android")]
#[path = "../../gpui-android/companion/android.rs"]
mod android;
#[path = "../../platform_actions.rs"]
mod platform_actions;
mod app;
#[cfg(not(target_os = "android"))]
mod artwork;
mod assets;
mod discovery;
mod haptics;
mod hub;
mod keypad;
mod live;
mod plugins;
mod press;
mod problems;
mod profiles;
#[cfg(not(target_os = "android"))]
mod wall;
#[cfg(target_os = "android")]
mod wall {
    pub fn is_ipad() -> bool {
        false
    }
}
mod remote_art;
mod sender;
mod setup;
mod store;
mod text_input;
mod theme;
mod touchpad;
mod typing;
mod ui;

#[cfg(target_os = "android")]
pub use {app::HngApp, assets::Assets, text_input::bind_keys};

#[cfg(not(target_os = "android"))]
use gpui::{App, AppContext, KeyBinding, TaskExt, WindowOptions, actions};

#[cfg(not(target_os = "android"))]
actions!(hng, [Quit]);

/// For the UI tests: notes in `HNG_KEYS_FILE` the hardware keys the app saw, and those GPUI has
/// no name for, to tell a key that never came from one the Hub never got.
#[cfg(all(debug_assertions, target_os = "ios"))]
mod key_log {
    use std::{fs::File, io::Write as _};

    struct KeyLog(File);

    impl log::Log for KeyLog {
        fn enabled(&self, about: &log::Metadata) -> bool {
            let from = about.target();
            from.starts_with("gpui_platform_ios") || from.starts_with("hng_gpui")
        }

        fn log(&self, record: &log::Record) {
            if self.enabled(record.metadata()) {
                let _ = writeln!(&self.0, "{}", record.args());
            }
        }

        fn flush(&self) {}
    }

    pub fn start() {
        let Some(path) = std::env::var_os("HNG_KEYS_FILE") else {
            return;
        };
        if let Ok(file) = File::create(path)
            && log::set_boxed_logger(Box::new(KeyLog(file))).is_ok()
        {
            log::set_max_level(log::LevelFilter::Debug);
        }
    }
}

#[cfg(not(target_os = "android"))]
fn main() {
    #[cfg(all(debug_assertions, target_os = "ios"))]
    key_log::start();
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            text_input::bind_keys(cx);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);

            #[cfg(target_os = "ios")]
            gpui_platform_ios::ios::set_status_bar_style(
                gpui_platform_ios::StatusBarContentStyle::Light,
            );

            #[allow(unused_mut)]
            let mut options = WindowOptions::default();
            #[cfg(target_os = "macos")]
            {
                use gpui::{Bounds, WindowBounds, px, size};
                options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(420.), px(800.)),
                    cx,
                )));
            }
            cx.open_window(options, |window, cx| {
                cx.new(|cx| app::HngApp::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
