//! Core library for the Harmony-NG device tools.
//!
//! `hng-core` is the single implementation that both the `hng` command-line
//! tool and the desktop app call. It is built in milestones: the first group
//! below holds the foundations (errors, output, version information, secrets
//! and the step engine); the second holds the SSH client (`ssh`) and the
//! device modules (`usb`, `hub`, `hub_ssh`, `net`, `owner_key`, `release`,
//! `remote`, `squashfs`, `stock_fw`).
//!
//! See `docs/APP_TOOLS_DESIGN.md` in the repository for the architecture and
//! the milestones.

#[cfg(target_os = "android")]
pub mod android;
pub mod error;
pub mod output;
pub mod secret;
pub mod steps;
pub mod version;

pub mod fastboot;
pub mod hub;
pub mod hub_ssh;
pub mod net;
pub mod owner_key;
pub mod release;
pub mod remote;
pub mod squashfs;
pub mod ssh;
pub mod stock_fw;
pub mod usb;
