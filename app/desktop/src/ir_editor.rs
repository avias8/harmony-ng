//! Thin host for the same panel used in Setup. No USB watcher or Hub runtime.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use gpui::{actions, prelude::*, *};
use gpui_platform::application;
use hng_desktop::{equipment::Standalone, text_field};

actions!(ir_editor, [NextField, PreviousField]);

fn main() {
    if std::env::args_os().any(|arg| arg == "--version") {
        println!("Harmony-NG IR Editor 0.1.0");
        return;
    }
    application().run(|cx| {
        text_field::bind_keys(cx);
        cx.bind_keys([
            KeyBinding::new("tab", NextField, None),
            KeyBinding::new("shift-tab", PreviousField, None),
        ]);
        cx.on_action(|_: &NextField, cx| {
            if let Some(window) = cx.active_window() {
                let _ = window.update(cx, |_, w, cx| w.focus_next(cx));
            }
        });
        cx.on_action(|_: &PreviousField, cx| {
            if let Some(window) = cx.active_window() {
                let _ = window.update(cx, |_, w, cx| w.focus_prev(cx));
            }
        });
        let bounds = Bounds::centered(None, size(px(904.), px(670.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(560.), px(420.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Harmony-NG IR Editor 0.1.0 · Experimental".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(Standalone::editor),
        )
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.activate(true);
    });
}
