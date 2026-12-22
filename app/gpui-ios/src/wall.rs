//! What a screen left on the wall needs from the system: to stay lit, and the time as the person
//! has it set.

#[cfg(target_os = "ios")]
mod imp {
    use objc2::MainThreadMarker;
    use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle, NSString};
    use objc2_ui_kit::UIApplication;

    /// Keeps the iPad from locking while `on`. iOS forgets it when the app leaves the front.
    pub fn keep_awake(on: bool) {
        if let Some(mtm) = MainThreadMarker::new() {
            UIApplication::sharedApplication(mtm).setIdleTimerDisabled(on);
        }
    }

    pub fn time() -> String {
        NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(
            &NSDate::now(),
            NSDateFormatterStyle::NoStyle,
            NSDateFormatterStyle::ShortStyle,
        )
        .to_string()
    }

    /// `Tuesday, December 22`, in the person's own order and language.
    pub fn date() -> String {
        let formatter = NSDateFormatter::new();
        formatter.setLocalizedDateFormatFromTemplate(&NSString::from_str("EEEEMMMMd"));
        formatter.stringFromDate(&NSDate::now()).to_string()
    }
}

#[cfg(not(target_os = "ios"))]
mod imp {
    use std::ffi::CStr;

    pub fn keep_awake(_: bool) {}

    fn format(pattern: &CStr) -> String {
        let mut text = [0u8; 64];
        let written = unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut parts: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&now, &mut parts).is_null() {
                return String::new();
            }
            libc::strftime(text.as_mut_ptr().cast(), text.len(), pattern.as_ptr(), &parts)
        };
        String::from_utf8_lossy(&text[..written]).trim().to_owned()
    }

    pub fn time() -> String {
        format(c"%H:%M")
    }

    pub fn date() -> String {
        format(c"%A, %B %e")
    }
}

pub use imp::{date, keep_awake, time};
