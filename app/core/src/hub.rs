//! Hub operations: status and Wi-Fi over USB now; root, backup, system and
//! deploy later.
//!
//! Port targets: `tools/root_hub_usb.py`, `tools/set_wifi_usb.py`,
//! `tools/backup_hub.py`, `tools/restore_stock.py`, `tools/install_kernel6.py`,
//! `tools/rollback_kernel6.py` and `build/deploy_hub.py`
//! (`docs/APP_TOOLS_DESIGN.md`, sections 3 and 4).

pub mod status;
pub mod wifi;
