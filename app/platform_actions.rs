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
