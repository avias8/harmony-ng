//! What a screen left on the wall needs from the system: to stay lit, and the time as the person
//! has it set.

#[cfg(target_os = "ios")]
mod imp {
    use objc2::MainThreadMarker;
    use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle, NSString};
    use objc2_ui_kit::{UIApplication, UIDevice, UIScreen, UIUserInterfaceIdiom};

    pub fn is_ipad() -> bool {
        MainThreadMarker::new().is_some_and(|mtm| {
            UIDevice::currentDevice(mtm).userInterfaceIdiom() == UIUserInterfaceIdiom::Pad
        })
    }

    /// Keeps the iPad from locking while `on`. iOS forgets it when the app leaves the front.
    pub fn keep_awake(on: bool) {
        if let Some(mtm) = MainThreadMarker::new() {
            UIApplication::sharedApplication(mtm).setIdleTimerDisabled(on);
            // For the UI tests, which cannot see an app's idle timer.
            #[cfg(debug_assertions)]
            if let Some(path) = std::env::var_os("HNG_AWAKE_FILE") {
                let _ = std::fs::write(path, if on { "awake" } else { "may lock" });
            }
        }
    }

    /// Hides the status bar, and lets the home indicator fade, while `on`.
    pub fn whole_screen(on: bool) {
        gpui_platform_ios::ios::set_system_bars_hidden(on);
    }

    /// The screen's brightness, 0 to 1. With Auto-Brightness it follows the room's light.
    #[allow(deprecated)] // An app with one window has one screen.
    pub fn brightness() -> f32 {
        MainThreadMarker::new().map_or(1., |mtm| UIScreen::mainScreen(mtm).brightness() as f32)
    }

    pub fn time_in(seconds: f64) -> String {
        NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(
            &NSDate::dateWithTimeIntervalSinceNow(seconds),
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

#[cfg(target_os = "android")]
mod imp {
    pub use hng_android_platform::{keep_awake, whole_screen};
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    pub fn is_ipad() -> bool {
        false
    }

    /// The screen's brightness, 0 to 1, as the eye sees it. Android's is a share of the light.
    /// Asked once a second, not for each frame.
    pub fn brightness() -> f32 {
        thread_local!(static LAST: Cell<Option<(Instant, f32)>> = const { Cell::new(None) });
        if let Some((at, value)) = LAST.get()
            && at.elapsed() < Duration::from_secs(1)
        {
            return value;
        }
        let value = hng_android_platform::brightness().map_or(1., |light| light.clamp(0., 1.).sqrt());
        LAST.set(Some((Instant::now(), value)));
        value
    }

    pub fn time_in(seconds: f64) -> String {
        hng_android_platform::time_in(seconds).unwrap_or_default()
    }

    /// `Tuesday, December 22`, in the person's own order and language.
    pub fn date() -> String {
        hng_android_platform::date().unwrap_or_default()
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod imp {
    use std::ffi::CStr;

    pub fn is_ipad() -> bool {
        false
    }

    pub fn keep_awake(_: bool) {}

    pub fn whole_screen(_: bool) {}

    pub fn brightness() -> f32 {
        1.
    }

    fn format(pattern: &CStr, seconds: f64) -> String {
        let mut text = [0u8; 64];
        let written = unsafe {
            let now = libc::time(std::ptr::null_mut()) + seconds as libc::time_t;
            let mut parts: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&now, &mut parts).is_null() {
                return String::new();
            }
            libc::strftime(text.as_mut_ptr().cast(), text.len(), pattern.as_ptr(), &parts)
        };
        String::from_utf8_lossy(&text[..written]).trim().to_owned()
    }

    pub fn time_in(seconds: f64) -> String {
        format(c"%H:%M", seconds)
    }

    pub fn date() -> String {
        format(c"%A, %B %e", 0.)
    }
}

pub use imp::{brightness, date, is_ipad, keep_awake, time_in, whole_screen};

pub fn time() -> String {
    time_in(0.)
}

/// A time's digits apart from the AM or PM before or after them: `("", "12:32", "AM")`.
pub fn time_parts(time: &str) -> (&str, &str, &str) {
    let digit = |c: char| c.is_numeric();
    let (Some(start), Some(end)) = (time.find(digit), time.rfind(digit)) else {
        return ("", time, "");
    };
    let end = end + time[end..].chars().next().map_or(0, char::len_utf8);
    (time[..start].trim(), &time[start..end], time[end..].trim())
}

#[cfg(test)]
mod tests {
    use super::time_parts;

    #[test]
    fn am_and_pm_stand_apart() {
        assert_eq!(time_parts("12:32\u{202f}AM"), ("", "12:32", "AM"));
        assert_eq!(time_parts("22:45"), ("", "22:45", ""));
        assert_eq!(time_parts("下午10:45"), ("下午", "10:45", ""));
    }
}
