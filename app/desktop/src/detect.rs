//! Watching for a Hub on USB: what the first screen shows, read once a second.
//!
//! Each look opens the Hub, reads its status (`hng_core::hub::status::over_usb`, the code of
//! `hng hub status --usb`) and lets it go again, so a Hub plugged in, unplugged or restarting
//! is seen within a second or two. Only reads: nothing is written to the Hub here.

use hng_core::hub::status::{self, HubStatus};
use hng_core::usb::UsbError;

/// What the last look found.
#[derive(Debug, Clone)]
pub enum Detection {
    /// No Hub on USB (yet).
    Looking,
    /// A Hub answered.
    Found(HubStatus),
    /// A Hub is there, but it cannot be used as things are.
    Problem {
        /// One short line.
        title: &'static str,
        /// What to do, in a sentence or two.
        detail: String,
    },
}

/// One look; blocking (a few USB reports), so it runs off the UI thread.
pub fn look() -> Detection {
    match status::over_usb() {
        Ok(found) => Detection::Found(found),
        // a Hub restarting, or unplugged half-way through a read, is "not there yet"
        Err(UsbError::NotFound | UsbError::Gone | UsbError::NoAnswer { .. }) => Detection::Looking,
        Err(UsbError::Busy { .. }) => Detection::Problem {
            title: "The Hub is in use by another program",
            detail: "Close the Logitech Harmony software, or any other Harmony tool, and this \
                     screen carries on by itself."
                .to_owned(),
        },
        Err(UsbError::PermissionDenied { detail }) => Detection::Problem {
            title: "This computer does not let the app use the Hub",
            detail,
        },
        Err(other) => Detection::Problem {
            title: "The Hub did not answer as expected",
            detail: format!("{other}. Unplug it, wait a few seconds and plug it in again."),
        },
    }
}
