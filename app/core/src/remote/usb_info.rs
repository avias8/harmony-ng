//! Read-only USB identity checks, independent of remote provisioning.
use super::identity;
use crate::usb::client::Client;
use crate::usb::device::{self, RemoteUsbError};
use crate::usb::UsbError;

pub(crate) fn usb_code(error: &RemoteUsbError) -> &'static str {
    match error {
        RemoteUsbError::NotFound => "usb",
        RemoteUsbError::Multiple => "multiple",
        RemoteUsbError::PermissionDenied { .. } | RemoteUsbError::Busy { .. } => "access",
        RemoteUsbError::Usb(UsbError::PermissionDenied { .. } | UsbError::Busy { .. }) => "access",
        RemoteUsbError::Usb(_) => "usb",
    }
}

/// Reads the stock remote's model, factory token and firmware over USB HID, writing nothing.
pub fn stock_info() -> Result<identity::StockInfo, &'static str> {
    let opened = device::open_remote().map_err(|e| usb_code(&e))?;
    let mut client = Client::new(opened.transport);
    let raw = client
        .read_file_limited("/sys/sysinfo", 16 * 1024)
        .map_err(|_| "stock_identity")?;
    identity::parse_stock_sysinfo(&raw)
}
