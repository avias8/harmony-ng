//! Which Hub answers at an address, asked over the Hub's own HTTP port.
//!
//! Every client needs this port anyway, so the check works wherever the Hub can be used, also
//! from another subnet or VLAN. A directed mDNS query does not: the Hub answers it only on its
//! own link. A Hub with sign-in on answers 401 here, and the caller falls back to mDNS.
use super::mdns::FoundHub;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const CONNECT: Duration = Duration::from_millis(1500);
const TOTAL: Duration = Duration::from_secs(4);
const LIMIT: usize = 64 * 1024;

/// Like the mDNS check, this tells Hubs apart on a trusted LAN. It is not proof against a
/// malicious one. It sends no credentials and follows no redirect.
pub(crate) fn identity(ip: IpAddr) -> Option<FoundHub> {
    ask(ip, super::PORT)
}

fn ask(ip: IpAddr, port: u16) -> Option<FoundHub> {
    let IpAddr::V4(address) = ip else { return None };
    if !super::local(ip) {
        return None;
    }
    let deadline = Instant::now() + TOTAL;
    let peer = SocketAddr::new(ip, port);
    let mut stream = TcpStream::connect_timeout(&peer, CONNECT).ok()?;
    stream.set_write_timeout(Some(CONNECT)).ok()?;
    let request = format!(
        "GET /api/status HTTP/1.1\r\nHost: {peer}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut reply = Vec::new();
    let mut part = [0; 4096];
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        stream
            .set_read_timeout(Some(left.max(Duration::from_millis(1))))
            .ok()?;
        match stream.read(&mut part) {
            Ok(0) => break,
            Ok(n) if reply.len() + n <= LIMIT => reply.extend_from_slice(&part[..n]),
            Ok(_) => return None,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    read_status(&reply, address)
}

fn read_status(reply: &[u8], address: Ipv4Addr) -> Option<FoundHub> {
    let end = reply.windows(4).position(|w| w == b"\r\n\r\n")?;
    let mut line = reply[..end].split(|b| *b == b' ');
    if !line.next()?.starts_with(b"HTTP/1.") || !line.next()?.starts_with(b"200") {
        return None;
    }
    let status: serde_json::Value = serde_json::from_slice(&reply[end + 4..]).ok()?;
    let id = status["hub_id"].as_str().filter(|id| super::valid_id(id))?;
    let name = status["hub_name"].as_str()?;
    Some(FoundHub {
        id: id.to_owned(),
        name: name.to_owned(),
        address,
        version: status["version"].as_str().map(str::to_owned),
        auth: status["auth_enabled"].as_bool()?,
        ram: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const HUB: Ipv4Addr = Ipv4Addr::new(192, 168, 7, 25);
    const OK: &str =
        r#"{"ok":true,"hub_name":"Room","hub_id":"unit-a","version":"4.0.5","auth_enabled":false}"#;

    fn reply(code: &str, body: &str) -> Vec<u8> {
        format!(
            "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}"
        )
        .into_bytes()
    }

    #[test]
    fn a_hub_is_identified_over_its_http_port() {
        let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = server.local_addr().unwrap().port();
        let serve = std::thread::spawn(move || {
            let (mut peer, _) = server.accept().unwrap();
            let mut request = Vec::new();
            let mut part = [0; 512];
            while !request.ends_with(b"\r\n\r\n") {
                let n = peer.read(&mut part).unwrap();
                assert!(n > 0);
                request.extend_from_slice(&part[..n]);
            }
            // In two parts, as a slow Hub may send it.
            let answer = reply("200 OK", OK);
            peer.write_all(&answer[..60]).unwrap();
            std::thread::sleep(Duration::from_millis(30));
            peer.write_all(&answer[60..]).unwrap();
            String::from_utf8(request).unwrap()
        });
        let hub = ask(Ipv4Addr::LOCALHOST.into(), port).unwrap();
        assert_eq!((hub.id.as_str(), hub.name.as_str()), ("unit-a", "Room"));
        assert_eq!(hub.address, Ipv4Addr::LOCALHOST);
        assert!(!hub.auth);
        let request = serve.join().unwrap();
        assert!(request.starts_with("GET /api/status HTTP/1.1\r\n"));
        assert!(!request.to_ascii_lowercase().contains("authorization"));
    }

    #[test]
    fn only_a_complete_answer_of_a_hub_counts() {
        assert_eq!(read_status(&reply("200 OK", OK), HUB).unwrap().address, HUB);
        // Sign-in is on: the Hub does not say who it is.
        assert!(read_status(&reply("401 Unauthorized", OK), HUB).is_none());
        assert!(read_status(&reply("302 Found", OK), HUB).is_none());
        for body in [
            "",
            "<html></html>",
            &OK[..OK.len() - 1],
            r#"{"hub_name":"Room","auth_enabled":false}"#,
            r#"{"hub_name":"Room","hub_id":"unknown","auth_enabled":false}"#,
            r#"{"hub_name":"Room","hub_id":"a/b","auth_enabled":false}"#,
            r#"{"hub_name":"Room","hub_id":"unit-a"}"#,
        ] {
            assert!(read_status(&reply("200 OK", body), HUB).is_none(), "{body}");
        }
    }

    #[test]
    fn a_public_address_is_never_asked() {
        assert!(ask(Ipv4Addr::new(8, 8, 8, 8).into(), super::super::PORT).is_none());
    }
}
