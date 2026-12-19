//! Ties Windows network adapters to the USB device behind them.
//!
//! Windows records the device instance of every network connection under the `Network` control
//! key. For a USB adapter it starts with the vendor and product ID, so neither the adapter's name
//! nor its address has to be trusted.

use std::net::Ipv4Addr;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW, CM_GETIDLIST_FILTER_ENUMERATOR,
    CM_GETIDLIST_FILTER_PRESENT, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

use super::usb_net::{is_gadget_instance, is_remote_instance, NetInterface};

/// The network adapters' class in the `Network` control key.
const NETWORK_KEY: &str =
    r"SYSTEM\CurrentControlSet\Control\Network\{4D36E972-E325-11CE-BFC1-08002BE10318}";

/// The computer's enabled network adapters, also those without IPv4. `None`: Windows didn't say.
pub fn interfaces() -> Option<Vec<NetInterface>> {
    adapters().map(|rows| rows.into_iter().map(|(net, _)| net).collect())
}

/// Match the actual composite NCM function, never a friendly name or IP alone.
pub(super) fn hub_link() -> Option<(u32, [u8; 6])> {
    let rows = adapters()?;
    let mut hubs = rows.iter().filter(|(_, mac)| mac.is_some());
    let (link, mac) = hubs.next()?;
    let local = super::usb_net::HUB_PC;
    if hubs.next().is_some()
        || !link.up
        || !link.addresses.contains(&(local, 24))
        || rows.iter().any(|(other, _)| {
            other.up
                && other.index != link.index
                && other
                    .addresses
                    .iter()
                    .any(|(addr, _)| addr.octets()[..3] == local.octets()[..3])
        })
    {
        return None;
    }
    Some((link.index, (*mac)?))
}

fn adapters() -> Option<Vec<(NetInterface, Option<[u8; 6]>)>> {
    // u64 for the structures' alignment.
    let mut buf = vec![0u64; 4096];
    let mut filled = false;
    for _ in 0..4 {
        let mut size = u32::try_from(buf.len() * 8).ok()?;
        // SAFETY: `buf` is writable for `size` bytes and aligned for the structures written to it.
        let rc = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_UNSPEC),
                GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER,
                std::ptr::null(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        match rc {
            NO_ERROR => {
                filled = true;
                break;
            }
            ERROR_NO_DATA => return Some(Vec::new()),
            ERROR_BUFFER_OVERFLOW => buf.resize(size as usize / 8 + 512, 0),
            _ => return None,
        }
    }
    if !filled {
        return None;
    }
    let mut found = Vec::new();
    let mut next = buf.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    while !next.is_null() {
        // SAFETY: Windows filled `buf` with a null-terminated list whose pointers stay inside it,
        // and `buf` is neither changed nor dropped while the list is read.
        let adapter = unsafe { &*next };
        next = adapter.Next;
        // SAFETY: both names are null-terminated strings in `buf`.
        let (guid, name) = unsafe { (ansi(adapter.AdapterName), wide(adapter.FriendlyName)) };
        let id = instance_id(&guid).unwrap_or_default().to_ascii_uppercase();
        let mac = if id.starts_with(r"USB\VID_046D&PID_C129&MI_01\")
            && adapter.PhysicalAddressLength == 6
        {
            Some(adapter.PhysicalAddress[..6].try_into().ok()?)
        } else {
            None
        };
        found.push((
            NetInterface {
                name,
                // SAFETY: both sides of this union are plain integers.
                index: unsafe { adapter.Anonymous1.Anonymous.IfIndex },
                up: adapter.OperStatus == IfOperStatusUp,
                addresses: ipv4_addresses(adapter),
                remote_usb: is_remote_instance(&id),
            },
            mac,
        ));
    }
    Some(found)
}

fn ipv4_addresses(adapter: &IP_ADAPTER_ADDRESSES_LH) -> Vec<(Ipv4Addr, u8)> {
    let mut addresses = Vec::new();
    let mut next = adapter.FirstUnicastAddress;
    while !next.is_null() {
        // SAFETY: an entry of the adapter's own list, see `interfaces`.
        let entry = unsafe { &*next };
        next = entry.Next;
        let socket = entry.Address.lpSockaddr;
        // SAFETY: the family says which structure the pointer leads to.
        if !socket.is_null() && unsafe { (*socket).sa_family } == AF_INET {
            let ip = unsafe { (*socket.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr };
            addresses.push((Ipv4Addr::from(ip.to_ne_bytes()), entry.OnLinkPrefixLength));
        }
    }
    addresses
}

/// The device instance behind a network connection, such as `USB\VID_0525&PID_A4A2\...`.
fn instance_id(guid: &str) -> Option<String> {
    let key = to_wide(&format!(r"{NETWORK_KEY}\{guid}\Connection"));
    let value = to_wide("PnPInstanceID");
    // Longer than the longest device instance ID (200 characters).
    let mut text = [0u16; 512];
    let mut size = u32::try_from(std::mem::size_of_val(&text)).ok()?;
    // SAFETY: the strings are null-terminated and `text` is writable for `size` bytes.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (rc == NO_ERROR).then(|| until_null(&text))
}

/// How many remotes are on USB as a network gadget, also while Windows has no network driver for
/// them (it can take one for a serial port). Logitech's own vendor ID is left to the HID count
/// (matching `usb_macos::gadget_devices`). `None`: Windows didn't say.
pub fn gadget_devices() -> Option<usize> {
    const PRESENT_USB: u32 = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let filter = to_wide("USB");
    for _ in 0..4 {
        let mut len = 0;
        // SAFETY: `filter` is null-terminated and `len` is writable.
        if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, filter.as_ptr(), PRESENT_USB) }
            != CR_SUCCESS
        {
            return None;
        }
        let mut ids = vec![0u16; len as usize + 1];
        // SAFETY: `ids` is writable for `len` characters.
        match unsafe { CM_Get_Device_ID_ListW(filter.as_ptr(), ids.as_mut_ptr(), len, PRESENT_USB) }
        {
            CR_SUCCESS => {
                return Some(
                    ids.split(|c| *c == 0)
                        .map(String::from_utf16_lossy)
                        // A device with several functions lists each of them as `&MI_nn` too.
                        .filter(|id| {
                            is_gadget_instance(id) && !id.to_ascii_uppercase().contains("&MI_")
                        })
                        .count(),
                );
            }
            // Something was plugged in between the two calls.
            CR_BUFFER_SMALL => {}
            _ => return None,
        }
    }
    None
}

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn until_null(text: &[u16]) -> String {
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// # Safety
/// `text` is null or a null-terminated string.
unsafe fn wide(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }
    let mut len = 0;
    while *text.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(text, len))
}

/// # Safety
/// `text` is null or a null-terminated string.
unsafe fn ansi(text: *const u8) -> String {
    if text.is_null() {
        return String::new();
    }
    std::ffi::CStr::from_ptr(text.cast())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads this computer's real adapters. Connects to nothing.
    #[test]
    fn windows_lists_adapters_with_their_hardware() {
        let found = interfaces().expect("adapter list");
        let loopback = found
            .iter()
            .find(|i| i.addresses.iter().any(|(ip, _)| ip.is_loopback()))
            .expect("loopback adapter");
        assert!(loopback.up && !loopback.remote_usb && !loopback.name.is_empty());
        assert!(loopback.addresses.contains(&(Ipv4Addr::LOCALHOST, 8)));
        assert!(gadget_devices().is_some());
    }

    #[test]
    fn an_unknown_connection_has_no_hardware() {
        assert_eq!(instance_id("{00000000-0000-0000-0000-000000000000}"), None);
    }
}
