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

#[cfg(not(target_os = "android"))]
fn main() {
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
