//! Whether the person asked the system for less movement.
use gpui::App;

/// Shows animations at their end state when the system is set to do without them. Call once when
/// the app starts.
pub fn follow_system(cx: &mut App) {
    #[cfg(windows)]
    if !client_area_animation() {
        cx.set_reduce_motion(true)
    }
    // GNOME keeps the setting here, and KDE copies its own to it.
    #[cfg(target_os = "linux")]
    cx.spawn(async move |cx| {
        let still = cx
            .background_executor()
            .spawn(async {
                std::process::Command::new("gsettings")
                    .args(["get", "org.gnome.desktop.interface", "enable-animations"])
                    .output()
                    .is_ok_and(|out| out.stdout.trim_ascii() == b"false")
            })
            .await;
        if still {
            cx.update(|cx| cx.set_reduce_motion(true));
        }
    })
    .detach();
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = cx;
}

/// "Animation effects" in Windows Settings, Accessibility, Visual effects.
#[cfg(windows)]
fn client_area_animation() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut on: i32 = 1;
    // SAFETY: this action writes one BOOL, and `on` is one.
    let read =
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    read == 0 || on != 0
}
