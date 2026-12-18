//! Hub operations: discovery on the network, status, Wi-Fi, the SSH key and the root over USB; over SSH the
//! stock backup, the system switch and its update, the deploy, and the recovery
//! (a setup backup put back, back to the stock firmware, a stock backup put back).
//!
//! Port targets: `tools/root_hub_usb.py`, `tools/set_wifi_usb.py`,
//! `tools/backup_hub.py`, `tools/restore_stock.py`, `tools/install_kernel6.py`,
//! `tools/rollback_kernel6.py` and `build/deploy_hub.py`
//! (`docs/APP_TOOLS_DESIGN.md`, sections 3 and 4).
//!
//! Two discoveries: [`discover()`] browses like any mDNS client and returns every TXT
//! value (`hng hub discover`); [`find`] asks from an ordinary port and gets the answer
//! directly, which the apps use so nothing has to listen on 5353.

pub mod account;
pub mod backup;
pub mod bt_firmware;
pub mod config_backup;
pub mod deploy;
mod discover;
pub mod find;
pub mod lan_control;
pub mod lan_root;
pub mod live;
pub mod plugins;
pub mod preflight;
pub mod readiness;
pub mod remotes;
pub mod reset_auth;
pub mod restore_stock;
pub mod rollback;
pub mod root;
pub mod setup_restore;
pub mod ssh_key;
pub mod status;
pub mod stock_export;
pub mod stock_setup;
pub mod system;
pub mod unit_id;
pub mod update_icons;
pub mod update_plugins;
pub mod wifi;

pub use discover::{discover, DiscoveredHub, Discovery, SERVICE_TYPE};
