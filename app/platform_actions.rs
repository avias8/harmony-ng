//! Desktop GPUI provides these services. The Android platform currently
//! leaves them unimplemented, so use the hosting activity on that target.
pub fn open(cx: &mut gpui::App, url: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = cx;
        hng_android_platform::open(url);
    }
    #[cfg(not(target_os = "android"))]
    cx.open_url(url);
}

pub fn copy(cx: &mut gpui::App, text: String) -> bool {
    #[cfg(target_os = "android")]
    {
        let _ = cx;
        hng_android_platform::copy(&text)
    }
    #[cfg(not(target_os = "android"))]
    {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        true
    }
}

/// GPUI Android doesn't forward AccessKit to the system. Supply a semantic
/// child only there. The desktop and Apple adapters keep their native paths.
#[allow(dead_code)]
#[repr(i32)]
pub enum Control {
    Text,
    Button,
    Disabled,
    Field,
    Heading,
    Selected,
    SwitchOff,
    SwitchOn,
}

/// Occluding sheets must not expose the screen behind them to TalkBack.
pub fn modal_start() -> Option<gpui::AnyElement> {
    #[cfg(target_os = "android")]
    {
        Some(hng_android_platform::semantics::modal_start())
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}

pub fn control(label: &str, kind: Control) -> Option<gpui::AnyElement> {
    #[cfg(target_os = "android")]
    {
        Some(hng_android_platform::semantics::node(label, kind as i32))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (label, kind);
        None
    }
}
