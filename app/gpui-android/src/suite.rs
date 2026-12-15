//! One window. Switch only from a home screen so in-flight workflows keep their owner.
use gpui::{App, Context, Entity, Window, WindowOptions, prelude::*};
use hng_android_platform::Switch;
use hng_companion::HngApp;
use hng_setup::Setup;

enum Suite {
    Companion(Entity<HngApp>),
    Setup(Entity<Setup>),
}

impl Suite {
    fn companion(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = cx.new(|cx| HngApp::new(window, cx));
        cx.subscribe_in(&view, window, |this, _, _: &Switch, window, cx| {
            *this = Self::setup(window, cx);
            cx.notify();
        })
        .detach();
        Self::Companion(view)
    }

    fn setup(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let view = cx.new(|cx| Setup::new(window, cx));
        cx.subscribe_in(&view, window, |this, _, _: &Switch, window, cx| {
            *this = Self::companion(window, cx);
            cx.notify();
        })
        .detach();
        Self::Setup(view)
    }
}

impl Render for Suite {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match self {
            Self::Companion(view) => view.clone().into_any_element(),
            Self::Setup(view) => view.clone().into_any_element(),
        }
    }
}

#[unsafe(no_mangle)]
pub fn android_main(app: gpui_platform_android::AndroidApp) {
    // SAFETY: these pointers belong to android-activity for this invocation.
    let _ = unsafe {
        hng_android_platform::initialize(
            app.internal_data_path(),
            app.vm_as_ptr(),
            app.activity_as_ptr(),
        )
    };
    hng_android_platform::usb::register();
    hng_android_platform::owner::register();
    gpui_platform_android::run_android_app(app, || {
        gpui_platform::application()
            .with_assets(hng_companion::Assets)
            .run(|cx: &mut App| {
                hng_companion::bind_keys(cx);
                hng_setup::bind_keys(cx);
                cx.open_window(WindowOptions::default(), |window, cx| {
                    cx.new(|cx| Suite::companion(window, cx))
                })
                .detach_and_log_err(cx);
                cx.activate(true);
            })
    });
    hng_android_platform::shutdown();
}
