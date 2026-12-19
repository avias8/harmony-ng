//! Cross-platform USB network and HID link verification for Harmony touchscreen remotes.
//!
//! Uses OS kernel APIs (`libc`, `/sys`, `/proc/net/route` on Linux; the I/O Registry and
//! `getifaddrs` on macOS; IP Helper and the device
//! instance of each adapter on Windows) — no external `ip` or `powershell`
//! subprocesses.
//!
//! 192.168.2.0/24 is an ordinary private range, so an answer at [`REMOTE_IP`] proves nothing.
//! [`connect_remote`] is the only way to a remote's SSH server: it finds the USB interface again
//! each time and binds the socket to it before connecting, so neither a route change nor another
//! device with the same address can receive the connection. How each system ties the interface to
//! the hardware: `docs/RNDIS_AND_NETWORK_SETUP.md`.

use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::Path;
use std::time::Duration;

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
use crate::usb::device::remote_hid_count;
use crate::usb::device::VENDOR_ID;
#[cfg(target_os = "linux")]
use crate::usb::UsbError;

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) mod unix;

pub const HUB_IP: Ipv4Addr = Ipv4Addr::new(192, 168, 7, 1);
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub(super) const HUB_PC: Ipv4Addr = Ipv4Addr::new(192, 168, 7, 2);

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub fn hub_adapter() -> Option<(u32, [u8; 6])> {
    #[cfg(windows)]
    let link = super::usb_windows::hub_link()?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let link = unix::hub_link()?;
    (udp_route_local_ip(HUB_IP, 22) == Some(HUB_PC)).then_some(link)
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub(crate) fn hub_socket() -> Result<(TcpStream, [u8; 6]), &'static str> {
    hub_port(22)
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub(crate) fn hub_port(port: u16) -> Result<(TcpStream, [u8; 6]), &'static str> {
    let (index, mac) =
        hub_adapter().ok_or("Connect one Harmony Hub by USB and check its USB network adapter.")?;
    let stream = connect_from(
        index,
        HUB_PC,
        SocketAddr::from((HUB_IP, port)),
        Duration::from_secs(5),
    )?;
    if hub_adapter() != Some((index, mac)) {
        return Err("USB adapter changed");
    }
    Ok((stream, mac))
}

pub const REMOTE_IP: Ipv4Addr = Ipv4Addr::new(192, 168, 2, 1);
pub const REMOTE_SSH_PORT: u16 = 22;

/// USB Vendor/Product IDs associated with the remote's RNDIS / CDC Ethernet gadget.
pub const RNDIS_VID_PIDS: &[(u16, u16)] = &[
    (0x0525, 0xA4A2), // Linux USB Ethernet / RNDIS Gadget
    (0x050D, 0x010D), // Belkin USB Ethernet Gadget
    (VENDOR_ID, 0xC12B),
    (VENDOR_ID, 0xC132),
];

/// Detected USB link state for a touchscreen remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsbLinkState {
    Ethernet {
        adapter: String,
        /// The system's interface index.
        index: u32,
        local_ip: Ipv4Addr,
    },
    Hid,
    Disconnected,
}

pub fn is_usb_network_ip(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    o[0] == 192 && o[1] == 168 && o[2] == 2
}

/// Asks the kernel routing table which local IPv4 address would source traffic to `REMOTE_IP:22`.
pub fn udp_route_local_ip(target: Ipv4Addr, port: u16) -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], 0))).ok()?;
    sock.connect(SocketAddr::from((target, port))).ok()?;
    match sock.local_addr().ok()? {
        SocketAddr::V4(v4) => Some(*v4.ip()),
        SocketAddr::V6(_) => None,
    }
}

/// A network interface as the link check needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetInterface {
    pub name: String,
    pub index: u32,
    pub up: bool,
    /// IPv4 addresses with their prefix length.
    pub addresses: Vec<(Ipv4Addr, u8)>,
    /// The hardware behind it is a USB device with a touchscreen remote's identifiers.
    pub remote_usb: bool,
}

impl NetInterface {
    /// Shares the remote's range. A wider network that merely contains it (a /16) is left to the
    /// route check: the remote's own /24 is more specific and wins.
    pub fn overlaps_remote(&self) -> bool {
        self.up
            && self
                .addresses
                .iter()
                .any(|(ip, prefix)| *prefix >= 24 && is_usb_network_ip(*ip))
    }
}

/// Chooses the remote's interface by its hardware, never by its address, and refuses anything
/// ambiguous. `route_source` is the address the system would send from to [`REMOTE_IP`].
/// `Ok(None)`: no remote has a network interface.
pub fn choose_interface(
    interfaces: &[NetInterface],
    route_source: Option<Ipv4Addr>,
) -> Result<Option<UsbLinkState>, &'static str> {
    let mut remotes = interfaces.iter().filter(|i| i.remote_usb);
    let Some(remote) = remotes.next() else {
        return Ok(None);
    };
    if remotes.next().is_some() {
        return Err("multiple");
    }
    if interfaces
        .iter()
        .any(|i| !i.remote_usb && i.overlaps_remote())
    {
        return Err("conflict");
    }
    let Some((local_ip, _)) = remote
        .addresses
        .iter()
        .find(|(ip, _)| is_usb_network_ip(*ip) && *ip != REMOTE_IP)
        .filter(|_| remote.up)
    else {
        return Err("address");
    };
    // A static or VPN route can still send the address elsewhere.
    if route_source != Some(*local_ip) {
        return Err("conflict");
    }
    Ok(Some(UsbLinkState::Ethernet {
        adapter: remote.name.clone(),
        index: remote.index,
        local_ip: *local_ip,
    }))
}

/// Connects to the remote's SSH port over its USB interface only, after finding that interface
/// again. Sends nothing but the TCP handshake.
pub fn connect_remote(timeout: Duration) -> Result<TcpStream, &'static str> {
    match detect_usb_state()? {
        UsbLinkState::Ethernet {
            index, local_ip, ..
        } => connect_from(
            index,
            local_ip,
            SocketAddr::from((REMOTE_IP, REMOTE_SSH_PORT)),
            timeout,
        ),
        UsbLinkState::Hid => Err("stock"),
        UsbLinkState::Disconnected => Err("usb"),
    }
}

/// A TCP connection that can only leave through `index` (macOS) with `local_ip` as its source
/// (everywhere; Linux and Windows have just checked that this address owns the direct route).
fn connect_from(
    index: u32,
    local_ip: Ipv4Addr,
    target: SocketAddr,
    timeout: Duration,
) -> Result<TcpStream, &'static str> {
    use socket2::{Domain, Protocol, Socket, Type};

    let socket =
        Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP)).map_err(|_| "unreachable")?;
    let index = std::num::NonZeroU32::new(index).ok_or("driver")?;
    #[cfg(target_os = "macos")]
    socket
        .bind_device_by_index_v4(Some(index))
        .map_err(|_| "driver")?;
    #[cfg(not(target_os = "macos"))]
    let _ = index;
    socket
        .bind(&SocketAddr::from((local_ip, 0)).into())
        .map_err(|_| "address")?;
    socket
        .connect_timeout(&target.into(), timeout)
        .map_err(|_| "unreachable")?;
    Ok(socket.into())
}

/// Before a conversion, when the remote has no network interface yet: `Err("conflict")` when this
/// computer is already on 192.168.2.0/24 through something else (a modem, a VPN, Internet
/// Sharing), since the remote would then appear on an address that is taken.
pub fn check_range_is_free() -> Result<(), &'static str> {
    #[cfg(target_os = "macos")]
    let interfaces = super::usb_macos::interfaces();
    #[cfg(windows)]
    let interfaces = super::usb_windows::interfaces();
    #[cfg(any(windows, target_os = "macos"))]
    if interfaces
        .ok_or("driver")?
        .iter()
        .any(|i| !i.remote_usb && i.overlaps_remote())
    {
        return Err("conflict");
    }
    match udp_route_local_ip(REMOTE_IP, REMOTE_SSH_PORT) {
        Some(source) if is_usb_network_ip(source) => Err("conflict"),
        _ => Ok(()),
    }
}

/// Whether some other device answers at the remote's address while the remote is still in
/// Logitech mode, for example a modem behind the router. Not a local conflict: the USB network is
/// more specific once it is up. Opens and closes TCP connections, and sends nothing on them.
pub fn address_used_elsewhere() -> bool {
    let probes: Vec<_> = [80, 443, REMOTE_SSH_PORT]
        .into_iter()
        .map(|port| {
            std::thread::spawn(move || {
                let target = SocketAddr::from((REMOTE_IP, port));
                match TcpStream::connect_timeout(&target, Duration::from_millis(700)) {
                    Ok(_) => true,
                    Err(e) => e.kind() == std::io::ErrorKind::ConnectionRefused,
                }
            })
        })
        .collect();
    probes
        .into_iter()
        .map(|probe| probe.join().unwrap_or(false))
        .fold(false, |found, answered| found | answered)
}

/// Checks USB link readiness for SSH/deploy/backup (`Err("stock" | "driver" | "usb" | "route" | ...)`).
pub fn verify_usb_ethernet() -> Result<Ipv4Addr, &'static str> {
    match detect_usb_state()? {
        UsbLinkState::Ethernet { local_ip, .. } => Ok(local_ip),
        UsbLinkState::Hid => Err("stock"),
        UsbLinkState::Disconnected => Err("usb"),
    }
}

/// Detects the current USB connection state (Ethernet, stock HID, or Disconnected).
pub fn detect_usb_state() -> Result<UsbLinkState, &'static str> {
    #[cfg(target_os = "linux")]
    {
        linux_detect_usb_state()
    }
    #[cfg(windows)]
    {
        windows_detect_usb_state()
    }
    #[cfg(target_os = "macos")]
    {
        macos_detect_usb_state()
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        Err("usb")
    }
}

/// Parses Linux `/sys/bus/usb/devices` to ensure at most one remote HID/gadget USB device is plugged in.
pub fn linux_single_remote_at(bus_dir: &Path) -> Result<(), &'static str> {
    let entries = match std::fs::read_dir(bus_dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };
    let mut count = 0usize;
    for entry in entries.flatten() {
        let p = entry.path();
        let Some(ids) = read_sysfs_vid_pid(&p) else {
            continue;
        };
        if RNDIS_VID_PIDS.contains(&ids) {
            count += 1;
        }
    }
    if count > 1 {
        return Err("multiple");
    }
    Ok(())
}

/// Finds all Linux network interfaces under `net_dir` whose backing USB device matches `RNDIS_VID_PIDS`.
pub fn linux_gadget_interfaces_at(net_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(net_dir) else {
        return Vec::new();
    };
    let mut matches = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let dev = path.join("device");
        let ids = read_sysfs_vid_pid(&dev).or_else(|| {
            dev.parent()
                .and_then(Path::parent)
                .and_then(read_sysfs_vid_pid)
        });
        let ids = ids.or_else(|| read_sysfs_vid_pid(&dev.join("..")));
        if let Some(pair) = ids {
            if RNDIS_VID_PIDS.contains(&pair) {
                if let Some(name) = entry.file_name().to_str() {
                    matches.push(name.to_owned());
                }
            }
        }
    }
    matches.sort();
    matches
}

fn read_sysfs_vid_pid(dir: &Path) -> Option<(u16, u16)> {
    let vid = std::fs::read_to_string(dir.join("idVendor")).ok()?;
    let pid = std::fs::read_to_string(dir.join("idProduct")).ok()?;
    let v = u16::from_str_radix(vid.trim(), 16).ok()?;
    let p = u16::from_str_radix(pid.trim(), 16).ok()?;
    Some((v, p))
}

/// Parses Linux `/proc/net/route` and confirms that the longest-prefix active route to `target`
/// uses `expected_iface` with zero gateway (`RTF_GATEWAY == 0`).
pub fn linux_direct_route(proc_route: &str, target: Ipv4Addr, expected_iface: &str) -> bool {
    let target_be = u32::from(target);
    let mut best: Option<(u32, &str, u32, u32)> = None; // (mask_bits, iface, gateway, flags)

    for (idx, line) in proc_route.lines().enumerate() {
        if idx == 0 {
            continue; // header
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 8 {
            continue;
        }
        let iface = cols[0];
        let Ok(dest_raw) = u32::from_str_radix(cols[1], 16) else {
            continue;
        };
        let Ok(gw_raw) = u32::from_str_radix(cols[2], 16) else {
            continue;
        };
        let Ok(flags) = u32::from_str_radix(cols[3], 16) else {
            continue;
        };
        let Ok(mask_raw) = u32::from_str_radix(cols[7], 16) else {
            continue;
        };
        // /proc/net/route prints hex values in host byte order representing IPv4 in_addr::s_addr.
        let dest = u32::from_be(dest_raw.to_le());
        let gw = u32::from_be(gw_raw.to_le());
        let mask = u32::from_be(mask_raw.to_le());
        if (flags & 0x1) == 0 {
            continue; // route not up
        }
        if (target_be & mask) != (dest & mask) {
            continue;
        }
        let prefix_len = mask.count_ones();
        if best.is_none_or(|b| prefix_len > b.0) {
            best = Some((prefix_len, iface, gw, flags));
        }
    }

    match best {
        Some((_, iface, gw, flags)) => {
            // RTF_GATEWAY = 0x2
            iface == expected_iface && gw == 0 && (flags & 0x2) == 0
        }
        None => false,
    }
}

#[cfg(target_os = "linux")]
fn unix_ipv4_for_iface(target_iface: Option<&str>) -> Option<(String, Ipv4Addr)> {
    use std::ffi::CStr;

    let mut addrs: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut addrs) } != 0 {
        return None;
    }
    struct Guard(*mut libc::ifaddrs);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe { libc::freeifaddrs(self.0) };
        }
    }
    let _guard = Guard(addrs);

    let mut cur = addrs;
    while !cur.is_null() {
        let ifa = unsafe { &*cur };
        cur = ifa.ifa_next;
        if ifa.ifa_name.is_null() || ifa.ifa_addr.is_null() {
            continue;
        }
        let name = unsafe { CStr::from_ptr(ifa.ifa_name) }
            .to_string_lossy()
            .into_owned();
        if let Some(wanted) = target_iface {
            if name != wanted {
                continue;
            }
        }
        let sa = unsafe { &*ifa.ifa_addr };
        if i32::from(sa.sa_family) != libc::AF_INET {
            continue;
        }
        let sin = unsafe { &*(ifa.ifa_addr as *const libc::sockaddr_in) };
        let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
        if is_usb_network_ip(ip) && ip != REMOTE_IP {
            // Require interface to be UP if target_iface is not explicitly specified
            let up = (ifa.ifa_flags as i32 & libc::IFF_UP) != 0;
            if up || target_iface.is_some() {
                return Some((name, ip));
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn linux_detect_usb_state() -> Result<UsbLinkState, &'static str> {
    linux_single_remote_at(Path::new("/sys/bus/usb/devices"))?;

    let matches = linux_gadget_interfaces_at(Path::new("/sys/class/net"));
    if matches.len() > 1 {
        return Err("identity");
    }
    if let [iface] = matches.as_slice() {
        let Some((_, local_ip)) = unix_ipv4_for_iface(Some(iface)) else {
            return Err("driver");
        };
        let proc_route = std::fs::read_to_string("/proc/net/route").map_err(|_| "route")?;
        if !linux_direct_route(&proc_route, REMOTE_IP, iface) {
            return Err("route");
        }
        if udp_route_local_ip(REMOTE_IP, REMOTE_SSH_PORT) != Some(local_ip) {
            return Err("route");
        }
        let index = std::ffi::CString::new(iface.as_str())
            .map(|name| unsafe { libc::if_nametoindex(name.as_ptr()) })
            .unwrap_or(0);
        return Ok(UsbLinkState::Ethernet {
            adapter: iface.clone(),
            index,
            local_ip,
        });
    }

    match crate::usb::device::open_remote() {
        Ok(_) => Ok(UsbLinkState::Hid),
        Err(crate::usb::device::RemoteUsbError::NotFound) => Ok(UsbLinkState::Disconnected),
        Err(crate::usb::device::RemoteUsbError::Multiple) => Err("multiple"),
        Err(
            crate::usb::device::RemoteUsbError::PermissionDenied { .. }
            | crate::usb::device::RemoteUsbError::Busy { .. },
        ) => Err("access"),
        Err(crate::usb::device::RemoteUsbError::Usb(UsbError::PermissionDenied { .. })) => {
            Err("access")
        }
        Err(crate::usb::device::RemoteUsbError::Usb(UsbError::Busy { .. })) => Err("access"),
        Err(crate::usb::device::RemoteUsbError::Usb(_)) => {
            if remote_hid_count().unwrap_or(0) > 0 {
                Err("access")
            } else {
                Ok(UsbLinkState::Disconnected)
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_detect_usb_state() -> Result<UsbLinkState, &'static str> {
    use super::usb_macos;

    let gadgets = usb_macos::gadget_devices().ok_or("driver")?;
    let hid = remote_hid_count().unwrap_or(0);
    if gadgets + hid > 1 {
        return Err("multiple");
    }
    let interfaces = usb_macos::interfaces().ok_or("driver")?;
    let source = udp_route_local_ip(REMOTE_IP, REMOTE_SSH_PORT);
    if let Some(link) = choose_interface(&interfaces, source)? {
        return Ok(link);
    }
    match (gadgets, hid) {
        // On USB as a network gadget, but macOS gave it no interface.
        (1, _) => Err("driver"),
        (_, 1) => Ok(UsbLinkState::Hid),
        _ => Ok(UsbLinkState::Disconnected),
    }
}

#[cfg(windows)]
fn windows_detect_usb_state() -> Result<UsbLinkState, &'static str> {
    use super::usb_windows;

    let gadgets = usb_windows::gadget_devices().ok_or("driver")?;
    let hid = remote_hid_count();
    if gadgets + hid.as_ref().copied().unwrap_or(0) > 1 {
        return Err("multiple");
    }
    let interfaces = usb_windows::interfaces().ok_or("driver")?;
    let source = udp_route_local_ip(REMOTE_IP, REMOTE_SSH_PORT);
    if let Some(link) = choose_interface(&interfaces, source)? {
        return Ok(link);
    }
    match (gadgets, hid) {
        // On USB as a network gadget, but Windows has no network driver for it.
        (1, _) => Err("driver"),
        (_, Ok(1)) => Ok(UsbLinkState::Hid),
        (_, Ok(_)) => Ok(UsbLinkState::Disconnected),
        (_, Err(_)) => Err("access"),
    }
}

/// The USB vendor and product IDs of a Windows device instance (`USB\VID_0525&PID_A4A2\...`).
/// Serial numbers and other buses never match.
#[cfg(any(windows, test))]
fn windows_usb_ids(id: &str) -> Option<(u16, u16)> {
    let id = id.to_ascii_uppercase();
    let ids = id.strip_prefix(r"USB\VID_")?;
    let hex = |text: Option<&str>| text.and_then(|t| u16::from_str_radix(t, 16).ok());
    let end = ids.as_bytes().get(13);
    if ids.get(4..9) != Some("&PID_") || !matches!(end, None | Some(b'\\' | b'&')) {
        return None;
    }
    Some((hex(ids.get(..4))?, hex(ids.get(9..13))?))
}

/// Whether a Windows device instance (`USB\VID_0525&PID_A4A2\...`) is a remote's USB network
/// device. Serial numbers and other buses never match.
#[cfg(any(windows, test))]
pub(super) fn is_remote_instance(id: &str) -> bool {
    windows_usb_ids(id).is_some_and(|pair| RNDIS_VID_PIDS.contains(&pair))
}

/// Whether a Windows device instance is a non-Logitech USB network gadget.
/// Logitech's own vendor ID (`046D:C12B`, `046D:C132`) is left to the HID count so a stock remote
/// is not counted twice (matching `usb_macos::gadget_devices`).
#[cfg(any(windows, test))]
pub(super) fn is_gadget_instance(id: &str) -> bool {
    windows_usb_ids(id).is_some_and(|pair| pair.0 != VENDOR_ID && RNDIS_VID_PIDS.contains(&pair))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn interface(name: &str, remote_usb: bool, addresses: &[([u8; 4], u8)]) -> NetInterface {
        NetInterface {
            name: name.into(),
            index: 7,
            up: true,
            addresses: addresses
                .iter()
                .map(|(ip, prefix)| (Ipv4Addr::from(*ip), *prefix))
                .collect(),
            remote_usb,
        }
    }

    const LAN: ([u8; 4], u8) = ([10, 0, 0, 5], 24);
    const USB: ([u8; 4], u8) = ([192, 168, 2, 10], 24);
    const USB_SOURCE: Option<Ipv4Addr> = Some(Ipv4Addr::new(192, 168, 2, 10));
    const LAN_SOURCE: Option<Ipv4Addr> = Some(Ipv4Addr::new(10, 0, 0, 5));

    #[test]
    fn only_usb_hardware_makes_an_interface_the_remote() {
        // A home network on 192.168.2.0/24 was taken for the remote before build 13.
        let home = interface("en0", false, &[USB]);
        assert_eq!(choose_interface(&[home], USB_SOURCE), Ok(None));
        let lan = interface("en6", false, &[LAN]);
        let remote = interface("en11", true, &[USB]);
        assert_eq!(
            choose_interface(&[lan, remote], USB_SOURCE),
            Ok(Some(UsbLinkState::Ethernet {
                adapter: "en11".into(),
                index: 7,
                local_ip: Ipv4Addr::new(192, 168, 2, 10),
            }))
        );
    }

    #[test]
    fn windows_device_instances_name_the_remote_only_by_usb_ids() {
        for id in [
            r"USB\VID_0525&PID_A4A2\8&384b90af&0&2",
            r"usb\vid_050d&pid_010d\0",
            r"USB\VID_046D&PID_C12B&MI_00\7&1",
            r"USB\VID_0525&PID_A4A2",
        ] {
            assert!(is_remote_instance(id), "{id}");
        }
        for id in [
            // The Hub, a USB network card, built-in cards and virtual adapters.
            r"USB\VID_046D&PID_C129&MI_01\9&1eb78c80&0&0001",
            r"USB\VID_0BDA&PID_8156\401000001",
            r"PCI\VEN_8086&DEV_2723&SUBSYS_00848086&REV_1A\6&741f672&0&0030000A",
            r"ROOT\NET\0000",
            r"BTH\MS_BTHPAN\9&2c6d7227&0&2",
            // The remote's IDs anywhere but in their place.
            r"USB\VID_0BDA&PID_8156\VID_0525&PID_A4A2",
            r"USB\VID_0525&PID_A4A21\0",
            r"ROOT\USB\VID_0525&PID_A4A2",
            r"USB\VID_0525",
            "USB\\VID_05é5&PID_A4A2",
            "",
        ] {
            assert!(!is_remote_instance(id), "{id}");
        }
    }

    #[test]
    fn windows_gadget_instances_exclude_logitech_hid_ids() {
        for id in [
            r"USB\VID_0525&PID_A4A2\8&384b90af&0&2",
            r"usb\vid_050d&pid_010d\0",
            r"USB\VID_0525&PID_A4A2",
        ] {
            assert!(is_gadget_instance(id), "{id}");
            assert!(is_remote_instance(id), "{id}");
        }
        for id in [
            r"USB\VID_046D&PID_C12B\7&1",
            r"USB\VID_046D&PID_C12B&MI_00\7&1",
            r"USB\VID_046D&PID_C132\7&1",
            r"USB\VID_046D&PID_C129\7&1",
        ] {
            assert!(!is_gadget_instance(id), "{id}");
        }
        assert!(is_remote_instance(r"USB\VID_046D&PID_C12B&MI_00\7&1"));
        assert!(is_remote_instance(r"USB\VID_046D&PID_C132\7&1"));
        for id in [
            r"USB\VID_0BDA&PID_8156\401000001",
            r"USB\VID_0BDA&PID_8156\VID_0525&PID_A4A2",
            r"USB\VID_0525&PID_A4A21\0",
            r"ROOT\USB\VID_0525&PID_A4A2",
            "",
        ] {
            assert!(!is_gadget_instance(id), "{id}");
        }
    }

    #[test]
    fn a_remote_without_a_usable_address_is_not_reached_through_the_router() {
        let lan = interface("en6", false, &[LAN]);
        // macOS assigns a link-local address to a gadget that offers no DHCP.
        for addresses in [
            &[][..],
            &[([169, 254, 10, 20], 16)],
            // the remote's own address, set on the Mac by mistake
            &[([192, 168, 2, 1], 24)],
        ] {
            let remote = interface("en11", true, addresses);
            assert_eq!(
                choose_interface(&[lan.clone(), remote], LAN_SOURCE),
                Err("address")
            );
        }
        let mut down = interface("en11", true, &[USB]);
        down.up = false;
        assert_eq!(choose_interface(&[lan, down], LAN_SOURCE), Err("address"));
    }

    #[test]
    fn overlapping_networks_and_foreign_routes_stop_before_any_connection() {
        let remote = interface("en11", true, &[USB]);
        for other in [
            interface("en0", false, &[([192, 168, 2, 40], 24)]),
            // macOS Internet Sharing owns the remote's address on this Mac
            interface("bridge100", false, &[([192, 168, 2, 1], 24)]),
            interface("utun4", false, &[([192, 168, 2, 77], 32)]),
        ] {
            assert_eq!(
                choose_interface(&[remote.clone(), other], USB_SOURCE),
                Err("conflict")
            );
        }
        // A static or VPN route to the address, with no overlapping interface address.
        assert_eq!(
            choose_interface(std::slice::from_ref(&remote), LAN_SOURCE),
            Err("conflict")
        );
        assert_eq!(
            choose_interface(std::slice::from_ref(&remote), None),
            Err("conflict")
        );
        // A /16 that contains the range loses to the remote's /24; an inactive one is no conflict.
        let wide = interface("en0", false, &[([192, 168, 7, 7], 16)]);
        let mut off = interface("en8", false, &[([192, 168, 2, 40], 24)]);
        off.up = false;
        assert!(choose_interface(&[remote, wide, off], USB_SOURCE).is_ok_and(|l| l.is_some()));
    }

    #[test]
    fn two_remotes_are_never_guessed_between() {
        let one = interface("en11", true, &[USB]);
        let two = interface("en12", true, &[]);
        assert_eq!(choose_interface(&[one, two], USB_SOURCE), Err("multiple"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_socket_bound_to_one_interface_cannot_leave_through_another() {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let target = listener.local_addr().unwrap();
        let index = |name: &str| {
            super::super::usb_macos::interfaces()
                .unwrap()
                .into_iter()
                .find(|i| i.name == name)
                .map_or(0, |i| i.index)
        };
        let wait = Duration::from_secs(2);
        let connect = |index| connect_from(index, Ipv4Addr::LOCALHOST, target, wait);
        assert!(connect(index("lo0")).is_ok());
        assert_eq!(connect(0).map(|_| ()), Err("driver"));
        // The same address is listening, but not on this interface.
        let other = index("en0");
        if other != 0 {
            assert!(connect(other).is_err());
        }
    }

    #[test]
    fn linux_multiple_handsets_block_detection_but_hub_is_ignored() {
        let tmp = TempDir::new().unwrap();
        let bus = tmp.path();
        for (name, vid, pid, expect_err) in [
            ("hub", "046d", "c129", false),
            ("touch", "046d", "c12b", false),
            ("gadget", "0525", "a4a2", true),
        ] {
            let dev = bus.join(name);
            fs::create_dir(&dev).unwrap();
            fs::write(dev.join("idVendor"), vid).unwrap();
            fs::write(dev.join("idProduct"), pid).unwrap();
            let res = linux_single_remote_at(bus);
            if expect_err {
                assert_eq!(res, Err("multiple"));
            } else {
                assert_eq!(res, Ok(()));
            }
        }
    }

    #[test]
    fn linux_gadget_interfaces_and_proc_route_validation() {
        let tmp = TempDir::new().unwrap();
        let net = tmp.path();
        let add = |name: &str, vid: &str, pid: &str| {
            let dev = net.join(name).join("device");
            fs::create_dir_all(&dev).unwrap();
            fs::write(dev.join("idVendor"), vid).unwrap();
            fs::write(dev.join("idProduct"), pid).unwrap();
        };
        add("enx123", "0001", "0002");
        assert!(linux_gadget_interfaces_at(net).is_empty());

        add("usb0", "0525", "a4a2");
        assert_eq!(linux_gadget_interfaces_at(net), vec!["usb0".to_owned()]);

        let hdr =
            "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n";
        // No route
        assert!(!linux_direct_route(hdr, REMOTE_IP, "usb0"));
        // Default route on eth0
        let eth0 = format!("{hdr}eth0\t00000000\t0100000A\t0003\t0\t0\t100\t00000000\t0\t0\t0\n");
        assert!(!linux_direct_route(&eth0, REMOTE_IP, "usb0"));
        // Direct route to 192.168.2.0/24 (in little-endian hex on x86/arm LE: 0002A8C0, mask 00FFFFFF) via usb0
        let direct = format!("{eth0}usb0\t0002A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0\n");
        assert!(linux_direct_route(&direct, REMOTE_IP, "usb0"));
        assert!(!linux_direct_route(&direct, REMOTE_IP, "usb1"));
        // Gateway route (Flags 0x0003 with gateway 0302A8C0) must be rejected
        let gw = format!("{eth0}usb0\t0002A8C0\t0302A8C0\t0003\t0\t0\t0\t00FFFFFF\t0\t0\t0\n");
        assert!(!linux_direct_route(&gw, REMOTE_IP, "usb0"));

        add("usb1", "046d", "c12b");
        assert_eq!(
            linux_gadget_interfaces_at(net),
            vec!["usb0".to_owned(), "usb1".to_owned()]
        );
    }
}
