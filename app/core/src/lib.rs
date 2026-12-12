//! Core library for the Harmony-NG device tools.
//!
//! `hng-core` is the single implementation that both the `hng` command-line
//! tool and the desktop app call. It is built in milestones: the foundations
//! (errors, output and version information), then the device modules in the
//! second group below as each is ported from its Python tool. Milestone M1:
//! [`usb`] reads a Hub over USB, and [`hub::status`] reports it, also over
//! the network ([`net`]); M2 has begun with [`hub::wifi`] and
//! [`hub::ssh_key`]. The other modules are still empty stubs.
//!
//! See `docs/APP_TOOLS_DESIGN.md` in the repository for the architecture and
//! the milestones.

pub mod error;
pub mod output;
pub mod version;

pub mod hub;
pub mod net;
pub mod owner_key;
pub mod release;
pub mod remote;
pub mod ssh;
pub mod steps;
pub mod stock_fw;
pub mod usb;
