//! USB HID transport and the stock Hub HID protocol.
//!
//! Port target: `tools/harmony_hid.py` and `tools/usb_state.py`
//! (`docs/APP_TOOLS_DESIGN.md`, sections 3, 4 and 5). Landed so far: the
//! reports of the protocol ([`frame`]) and reading files over any transport
//! ([`link`]). Finding and opening a device, and every request that writes to
//! one, come with the rest of milestones M1 and M2.

pub mod frame;
pub mod link;

use std::time::Duration;

use thiserror::Error;

/// A failure while talking to an opened device over USB.
#[derive(Debug, Error)]
pub enum UsbError {
    /// The device is open, but nothing came back.
    #[error("{request}: no answer from the device within {} s", waited.as_secs())]
    NoAnswer {
        /// The request, such as `open /sys/sysinfo for reading`.
        request: String,
        /// How long the request waited.
        waited: Duration,
    },

    /// The device left the bus during the request.
    #[error("the device left USB (cable out, or it restarted)")]
    Gone,

    /// The device answered with a refusal (`docs/APP_TOOLS_CONTRACTS.md`, 7.2.2).
    #[error("{request}: the device refused it ({}, code 0x{code:02X})", frame::refusal_reason(*code))]
    Refused {
        /// The request.
        request: String,
        /// The command refused ([`frame::cmd`]).
        cmd: u8,
        /// The refusal code.
        code: u8,
    },

    /// The device answered with something this client cannot use.
    #[error("{request}: unexpected answer from the device")]
    Unexpected {
        /// The request.
        request: String,
    },

    /// A file is larger than the caller allows.
    #[error("{request}: the device reports {size} bytes, more than the {limit} allowed")]
    TooLarge {
        /// The request.
        request: String,
        /// The size the device reports.
        size: u32,
        /// The caller's limit.
        limit: u32,
    },

    /// A read ended before the size the device reported.
    #[error("{request}: stopped after {got} of {size} bytes")]
    Incomplete {
        /// The request.
        request: String,
        /// Bytes received.
        got: usize,
        /// The size the device reported.
        size: u32,
    },

    /// A report could not be written.
    #[error("a USB report could not be written")]
    WriteFailed,

    /// The operating system's USB layer failed.
    #[error("USB error: {0}")]
    Io(#[from] std::io::Error),
}
