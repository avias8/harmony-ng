//! Read the network interfaces in one snapshot. A USB address alone does
//! not identify a Hub, even when it answers on the expected port.
#[cfg(target_os = "macos")]
use super::NetInterface;
use super::HUB_PC;
#[cfg(target_os = "linux")]
use super::VENDOR_ID;
use std::collections::BTreeMap;
use std::ffi::CStr;
use std::net::Ipv4Addr;

#[derive(Default)]
struct Adapter {
    index: u32,
    up: bool,
    addresses: Vec<(Ipv4Addr, u8)>,
    mac: Option<[u8; 6]>,
}

fn snapshot() -> Option<BTreeMap<String, Adapter>> {
    struct Guard(*mut libc::ifaddrs);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe { libc::freeifaddrs(self.0) };
        }
    }
    let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut head) } != 0 {
        return None;
    }
    let _guard = Guard(head);

    let mut found: BTreeMap<String, Adapter> = BTreeMap::new();
    let mut next = head;
    while !next.is_null() {
        let entry = unsafe { &*next };
        next = entry.ifa_next;
        if entry.ifa_name.is_null() {
            continue;
        }
        let raw_name = unsafe { CStr::from_ptr(entry.ifa_name) };
        let Ok(name) = raw_name.to_str() else {
            continue;
        };
        let interface = found.entry(name.to_owned()).or_insert_with(|| Adapter {
            index: unsafe { libc::if_nametoindex(entry.ifa_name) },
            up: entry.ifa_flags & (libc::IFF_UP as u32) != 0,
            addresses: Vec::new(),
            mac: None,
        });
        if entry.ifa_addr.is_null() {
            continue;
        }
        // SAFETY: the list and its addresses are live until Guard drops.
        let family = i32::from(unsafe { (*entry.ifa_addr).sa_family });
        #[cfg(target_os = "linux")]
        if family == libc::AF_PACKET {
            // SAFETY: AF_PACKET entries are sockaddr_ll.
            let link = unsafe { &*entry.ifa_addr.cast::<libc::sockaddr_ll>() };
            if link.sll_halen == 6 {
                interface.mac = link.sll_addr[..6].try_into().ok();
            }
        }
        #[cfg(target_os = "macos")]
        if family == libc::AF_LINK {
            // SAFETY: AF_LINK entries have the sockaddr_dl header.
            interface.mac = unsafe { link_mac(entry.ifa_addr) };
        }
        if let Some(address) = ipv4(entry.ifa_addr) {
            let mask = ipv4(entry.ifa_netmask).map_or(u32::MAX, u32::from);
            interface
                .addresses
                .push((address, mask.leading_ones() as u8));
        }
    }
    Some(found)
}

fn ipv4(address: *const libc::sockaddr) -> Option<Ipv4Addr> {
    if address.is_null() || i32::from(unsafe { (*address).sa_family }) != libc::AF_INET {
        return None;
    }
    let address = unsafe { &*address.cast::<libc::sockaddr_in>() };
    Some(Ipv4Addr::from(u32::from_be(address.sin_addr.s_addr)))
}

#[cfg(target_os = "macos")]
pub(in crate::remote) fn interfaces(
    is_remote: impl Fn(&CStr) -> bool,
) -> Option<Vec<NetInterface>> {
    snapshot()?
        .into_iter()
        .map(|(name, row)| {
            let raw = std::ffi::CString::new(name.as_str()).ok()?;
            Some(NetInterface {
                name,
                index: row.index,
                up: row.up,
                addresses: row.addresses,
                remote_usb: is_remote(&raw),
            })
        })
        .collect()
}

// SAFETY: callers pass an AF_LINK address from a live getifaddrs list.
// The link address follows the variable-length BSD interface name.
#[cfg(target_os = "macos")]
unsafe fn link_mac(address: *const libc::sockaddr) -> Option<[u8; 6]> {
    let link = address.cast::<libc::sockaddr_dl>();
    let start = std::mem::offset_of!(libc::sockaddr_dl, sdl_data);
    if usize::from((*link).sdl_len) < start || (*link).sdl_alen != 6 {
        return None;
    }
    let offset = start + usize::from((*link).sdl_nlen);
    if offset + 6 > usize::from((*link).sdl_len) {
        return None;
    }
    Some(
        address
            .cast::<u8>()
            .add(offset)
            .cast::<[u8; 6]>()
            .read_unaligned(),
    )
}

#[cfg(target_os = "linux")]
fn hub_device(dir: &std::path::Path) -> bool {
    let Ok(interface) = dir.join("device").canonicalize() else {
        return false;
    };
    interface.parent().and_then(super::read_sysfs_vid_pid) == Some((VENDOR_ID, 0xc129))
        && std::fs::read_to_string(interface.join("bInterfaceNumber"))
            .is_ok_and(|n| n.trim() == "01")
}

fn select(
    rows: &BTreeMap<String, Adapter>,
    is_hub: impl Fn(&str) -> bool,
) -> Option<(&str, u32, [u8; 6])> {
    let mut hubs = rows.iter().filter(|(name, _)| is_hub(name));
    let (name, row) = hubs.next()?;
    let mac = row.mac?;
    if hubs.next().is_some()
        || !row.up
        || row.index == 0
        || mac[0] != 6
        || !row.addresses.contains(&(HUB_PC, 24))
        || rows.iter().any(|(other, a)| {
            other != name
                && a.up
                && a.addresses
                    .iter()
                    .any(|(ip, _)| ip.octets()[..3] == HUB_PC.octets()[..3])
        })
    {
        return None;
    }
    Some((name, row.index, mac))
}

pub(super) fn hub_link() -> Option<(u32, [u8; 6])> {
    let rows = snapshot()?;
    #[cfg(target_os = "linux")]
    let (_, index, mac) = {
        let link = select(&rows, |name| {
            hub_device(&std::path::Path::new("/sys/class/net").join(name))
        })?;
        let routes = std::fs::read_to_string("/proc/net/route").ok()?;
        super::linux_direct_route(&routes, super::HUB_IP, link.0).then_some(link)?
    };
    #[cfg(target_os = "macos")]
    let (_, index, mac) = select(&rows, |name| {
        std::ffi::CString::new(name).is_ok_and(|n| super::super::usb_macos::hub_device(&n))
    })?;
    Some((index, mac))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_one_real_hub_and_no_overlapping_lan() {
        let mut rows = BTreeMap::new();
        let mac = [6, 1, 2, 3, 4, 5];
        rows.insert(
            "usb".to_string(),
            Adapter {
                index: 3,
                up: true,
                addresses: vec![(HUB_PC, 24)],
                mac: Some(mac),
            },
        );
        let usb = |name: &str| name == "usb";
        assert_eq!(select(&rows, usb), Some(("usb", 3, mac)));
        assert!(select(&rows, |_| false).is_none());
        rows.insert("lan".to_string(), Adapter::default());
        assert!(select(&rows, |_| true).is_none());
        let lan = rows.get_mut("lan").unwrap();
        lan.up = true;
        lan.addresses.push((Ipv4Addr::new(192, 168, 7, 23), 24));
        assert!(select(&rows, usb).is_none());
        rows.remove("lan");
        rows.get_mut("usb").unwrap().addresses[0].1 = 16;
        assert!(select(&rows, usb).is_none());
        rows.get_mut("usb").unwrap().addresses[0].1 = 24;
        rows.get_mut("usb").unwrap().mac = None;
        assert!(select(&rows, usb).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn require_the_hub_network_function_in_sysfs() {
        let dir = tempfile::tempdir().unwrap();
        let net = dir.path().join("net");
        let device = dir.path().join("usb");
        let interface = device.join("interface");
        std::fs::create_dir_all(&interface).unwrap();
        std::fs::create_dir(&net).unwrap();
        std::os::unix::fs::symlink(&interface, net.join("device")).unwrap();
        std::fs::write(device.join("idVendor"), "046d\n").unwrap();
        std::fs::write(device.join("idProduct"), "c129\n").unwrap();
        std::fs::write(interface.join("bInterfaceNumber"), "01\n").unwrap();
        assert!(hub_device(&net));
        std::fs::write(interface.join("bInterfaceNumber"), "00").unwrap();
        assert!(!hub_device(&net));
        std::fs::write(interface.join("bInterfaceNumber"), "01").unwrap();
        std::fs::write(device.join("idProduct"), "c132").unwrap();
        assert!(!hub_device(&net));
    }
}
