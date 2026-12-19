//! Reads, from the I/O Registry, which network interfaces are a touchscreen remote's USB gadget.
//!
//! An address in 192.168.2.0/24 says nothing about the hardware: home networks, modems and
//! macOS Internet Sharing use the same range. The registry ties a BSD name to its USB device.
//! Nothing here opens a device, sends a packet or changes a setting.

use std::ffi::{c_char, CStr};

use core_foundation::base::{kCFAllocatorDefault, CFAllocatorRef, CFType, CFTypeRef, TCFType as _};
use core_foundation::dictionary::{CFDictionaryRef, CFMutableDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};

use super::usb_net::{NetInterface, RNDIS_VID_PIDS};
use crate::usb::device::VENDOR_ID;

type IoObject = u32;

const SEARCH_PARENTS: u32 = 0x1 | 0x2; // kIORegistryIterateRecursively | IterateParents
const SERVICE_PLANE: &CStr = c"IOService";

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
    fn IOBSDNameMatching(port: u32, options: u32, name: *const c_char) -> CFMutableDictionaryRef;
    // Both consume the matching dictionary.
    fn IOServiceGetMatchingService(port: u32, matching: CFDictionaryRef) -> IoObject;
    fn IOServiceGetMatchingServices(
        port: u32,
        matching: CFDictionaryRef,
        iterator: *mut IoObject,
    ) -> i32;
    fn IOIteratorNext(iterator: IoObject) -> IoObject;
    fn IOObjectRelease(object: IoObject) -> i32;
    fn IORegistryEntrySearchCFProperty(
        entry: IoObject,
        plane: *const c_char,
        key: CFStringRef,
        allocator: CFAllocatorRef,
        options: u32,
    ) -> CFTypeRef;
}

struct Object(IoObject);

impl Object {
    fn new(raw: IoObject) -> Option<Self> {
        (raw != 0).then_some(Self(raw))
    }

    /// The value on this entry, or with [`SEARCH_PARENTS`] on its nearest ancestor that has one.
    fn number(&self, key: &str, options: u32) -> Option<u16> {
        let key = CFString::new(key);
        let value = unsafe {
            IORegistryEntrySearchCFProperty(
                self.0,
                SERVICE_PLANE.as_ptr(),
                key.as_concrete_TypeRef(),
                kCFAllocatorDefault,
                options,
            )
        };
        if value.is_null() {
            return None;
        }
        let value = unsafe { CFType::wrap_under_create_rule(value) };
        u16::try_from(value.downcast::<CFNumber>()?.to_i64()?).ok()
    }

    fn usb_ids(&self, options: u32) -> Option<(u16, u16)> {
        Some((
            self.number("idVendor", options)?,
            self.number("idProduct", options)?,
        ))
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        unsafe { IOObjectRelease(self.0) };
    }
}

/// The USB device behind a BSD interface; `None` for built-in and virtual interfaces.
fn usb_device(name: &CStr) -> Option<Object> {
    let matching = unsafe { IOBSDNameMatching(0, 0, name.as_ptr()) };
    if matching.is_null() {
        return None;
    }
    Object::new(unsafe { IOServiceGetMatchingService(0, matching.cast_const()) })
}

fn usb_ids_of(name: &CStr) -> Option<(u16, u16)> {
    usb_device(name)?.usb_ids(SEARCH_PARENTS)
}

pub(super) fn hub_device(name: &CStr) -> bool {
    usb_device(name).is_some_and(|device| {
        device.usb_ids(SEARCH_PARENTS) == Some((VENDOR_ID, 0xc129))
            && device.number("bInterfaceNumber", SEARCH_PARENTS) == Some(1)
    })
}

/// How many USB network gadgets are attached, with or without a network interface. Logitech's
/// own identifiers are left to the HID count: a Hub can share one of them.
pub(super) fn gadget_devices() -> Option<usize> {
    let mut iterator = 0;
    let matching = unsafe { IOServiceMatching(c"IOUSBHostDevice".as_ptr()) };
    if matching.is_null()
        || unsafe { IOServiceGetMatchingServices(0, matching.cast_const(), &mut iterator) } != 0
    {
        return None;
    }
    let Some(iterator) = Object::new(iterator) else {
        return Some(0);
    };
    let mut count = 0;
    while let Some(device) = Object::new(unsafe { IOIteratorNext(iterator.0) }) {
        if device
            .usb_ids(0)
            .is_some_and(|ids| ids.0 != VENDOR_ID && RNDIS_VID_PIDS.contains(&ids))
        {
            count += 1;
        }
    }
    Some(count)
}

/// Every network interface with its IPv4 addresses and the USB device behind it.
pub(super) fn interfaces() -> Option<Vec<NetInterface>> {
    super::usb_net::unix::interfaces(|name| {
        usb_ids_of(name).is_some_and(|ids| RNDIS_VID_PIDS.contains(&ids))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_macs_interfaces_are_read_without_claiming_a_remote() {
        let all = interfaces().expect("interfaces");
        let loopback = all.iter().find(|i| i.name == "lo0").expect("lo0");
        assert!(loopback.up && loopback.index != 0 && !loopback.remote_usb);
        assert!(loopback
            .addresses
            .iter()
            .any(|(ip, prefix)| ip.is_loopback() && *prefix == 8));
        assert!(gadget_devices().is_some());
        assert_eq!(usb_ids_of(c"lo0"), None);
        assert_eq!(usb_ids_of(c"no-such-interface"), None);
    }
}
