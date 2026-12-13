//! Harmony-NG DNS-SD wire format. The Hub answers questions sent to its own
//! address as well as multicast. See payload/source/hub_mdns.c.
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

/// The service the Hub advertises.
pub const SERVICE: &str = "_harmony-ng._tcp.local";

/// A Hub that answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundHub {
    /// Its factory unit id: the same Hub, whatever its name or address.
    pub id: String,
    /// Its name, as set on the Hub ("Living Room"); "Harmony Hub" when none is set.
    pub name: String,
    pub address: Ipv4Addr,
    /// Its Harmony-NG version.
    pub version: Option<String>,
    /// Sign-in is on.
    pub auth: bool,
}

/// The question: a PTR question for [`SERVICE`], asking for a unicast answer.
pub fn question() -> Vec<u8> {
    let mut packet = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in SERVICE.split('.') {
        packet.push(label.len() as u8);
        packet.extend_from_slice(label.as_bytes());
    }
    packet.push(0);
    packet.extend_from_slice(&12u16.to_be_bytes()); // PTR
    packet.extend_from_slice(&0x8001u16.to_be_bytes()); // IN, unicast answer wanted
    packet
}

/// The Hub an answer describes, if it is one: its TXT record holds an `id`. `from` is the
/// address the answer came from, used when it has no A record.
pub fn read_answer(packet: &[u8], from: Ipv4Addr) -> Option<FoundHub> {
    let count = |at: usize| -> Option<usize> {
        Some(usize::from(u16::from_be_bytes([
            *packet.get(at)?,
            *packet.get(at + 1)?,
        ])))
    };
    // a response (QR bit), not another computer's question
    if packet.get(2)? & 0x80 == 0 {
        return None;
    }
    let questions = count(4)?;
    let records = count(6)? + count(8)? + count(10)?;
    let mut at = 12;
    for _ in 0..questions {
        at = skip_name(packet, at)? + 4;
    }
    let mut txt: HashMap<String, String> = HashMap::new();
    let mut address = None;
    for _ in 0..records {
        at = skip_name(packet, at)?;
        let kind = count(at)?;
        let length = count(at + 8)?;
        let data = packet.get(at + 10..at + 10 + length)?;
        match kind {
            16 => {
                let mut rest = data;
                while let [len, tail @ ..] = rest {
                    let len = usize::from(*len);
                    let Some(item) = tail.get(..len) else { break };
                    if let Ok(item) = std::str::from_utf8(item) {
                        if let Some((key, value)) = item.split_once('=') {
                            txt.insert(key.to_owned(), value.to_owned());
                        }
                    }
                    rest = &tail[len..];
                }
            }
            1 if length == 4 => address = Some(Ipv4Addr::new(data[0], data[1], data[2], data[3])),
            _ => {}
        }
        at += 10 + length;
    }
    let id = txt.remove("id").filter(|id| !id.is_empty())?;
    Some(FoundHub {
        id,
        name: txt
            .remove("name")
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Harmony Hub".to_owned()),
        address: address.unwrap_or(from),
        version: txt.remove("ver").filter(|v| !v.is_empty()),
        auth: txt.get("auth").is_some_and(|a| a == "1"),
    })
}

/// Past a DNS name at `at`: labels, ending in a zero byte or a two-byte pointer.
fn skip_name(packet: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let len = *packet.get(at)?;
        match len {
            0 => return Some(at + 1),
            l if l & 0xC0 == 0xC0 => return Some(at + 2),
            l => at += 1 + usize::from(l),
        }
    }
}

fn checked_answer(buf: &[u8], peer: Ipv4Addr, query_id: [u8; 2]) -> Option<FoundHub> {
    if buf.get(..2)? != query_id {
        return None;
    }
    let hub = read_answer(buf, peer)?;
    (hub.address == peer && super::valid_id(&hub.id)).then_some(hub)
}

/// Verify just the selected peer. No shared browse cache, reverse DNS or
/// broadcasts. A connected UDP socket accepts only the requested IP and port.
/// This distinguishes replacement Hubs on a trusted LAN, not a malicious LAN.
pub(crate) fn identity(ip: IpAddr) -> Option<FoundHub> {
    let IpAddr::V4(ip) = ip else { return None };
    if !super::local(ip.into()) {
        return None;
    }
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(SocketAddrV4::new(ip, 5353)).ok()?;
    socket
        .set_read_timeout(Some(Duration::from_millis(300)))
        .ok()?;
    let id = socket.local_addr().ok()?.port().to_be_bytes();
    let mut packet = question();
    packet[..2].copy_from_slice(&id);
    let mut answer = [0; 2048];
    for _ in 0..2 {
        socket.send(&packet).ok()?;
        if let Ok(n) = socket.recv(&mut answer) {
            return checked_answer(&answer[..n], ip, id);
        }
    }
    None
}
