//! `cargo run --example probe -- 10.0.0.5:8089`: one `GET /health` over plain TCP, no Origin.
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

fn main() {
    let target = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:8089".into());
    let addr = match target.to_socket_addrs().ok().and_then(|mut a| a.next()) {
        Some(a) => a,
        None => return eprintln!("cannot resolve {target}"),
    };
    let mut s = match TcpStream::connect_timeout(&addr, Duration::from_secs(4)) {
        Ok(s) => s,
        Err(e) => return eprintln!("connect {addr}: {e}"),
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = write!(s, "GET /health HTTP/1.0\r\nHost: {target}\r\n\r\n");
    let mut buf = String::new();
    let _ = s.read_to_string(&mut buf);
    println!("{}", buf.lines().next().unwrap_or("(no answer)"));
}
