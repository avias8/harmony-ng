//! Follows the Hub's event stream (docs/API.md 10) on a thread of its own, so the remote shows what
//! the Hub does as it happens instead of polling. Reconnects by itself, with the first frame of
//! every connection a full snapshot (10.14), so nothing missed while away stays wrong.

use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::client::IntoClientRequest;
use tungstenite::http::HeaderValue;
use tungstenite::{Message, WebSocket};

use crate::hub::{CurrentActivity, DeviceState, Hub, Progress};

#[derive(Debug, Clone)]
pub enum Event {
    /// Connected (or connected again): what follows is current.
    Connected,
    /// The connection dropped; it is being made again.
    Disconnected,
    /// The token was refused.
    Unauthorized,
    Activity(CurrentActivity),
    Progress(Progress),
    /// Device state entries, each whole; the snapshot sends all of them with `full` true.
    Devices {
        states: Vec<DeviceState>,
        full: bool,
    },
    /// A configuration file changed: reload the inventory.
    ConfigChanged,
}

/// Stops the thread when dropped.
pub struct Live {
    stop: Arc<AtomicBool>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn follow(hub: &Hub) -> (Live, async_channel::Receiver<Event>) {
    let (tx, rx) = async_channel::unbounded();
    let stop = Arc::new(AtomicBool::new(false));
    let url = ws_url(&hub.origin);
    let token = hub.token().map(str::to_string);
    let stopped = stop.clone();
    thread::Builder::new()
        .name("hub-events".into())
        .spawn(move || run(&url, token.as_deref(), &stopped, &tx))
        .expect("thread");
    (Live { stop }, rx)
}

/// `http://10.0.0.5:8089` → `ws://10.0.0.5:8089/ws`.
pub fn ws_url(origin: &str) -> String {
    let rest = origin
        .trim_end_matches('/')
        .trim_start_matches("http://")
        .trim_start_matches("https://");
    format!("ws://{rest}/ws")
}

fn run(url: &str, token: Option<&str>, stop: &AtomicBool, tx: &async_channel::Sender<Event>) {
    let mut wait = Duration::from_millis(500);
    let mut connected = false;
    while !stop.load(Ordering::Relaxed) {
        match connect(url, token) {
            Ok(mut ws) => {
                wait = Duration::from_millis(500);
                connected = true;
                if tx.send_blocking(Event::Connected).is_err() {
                    return;
                }
                read(&mut ws, stop, tx);
                let _ = ws.close(None);
                if stop.load(Ordering::Relaxed) || tx.send_blocking(Event::Disconnected).is_err() {
                    return;
                }
            }
            Err(Failure::Unauthorized) => {
                let _ = tx.send_blocking(Event::Unauthorized);
                return;
            }
            Err(Failure::Other(e)) => {
                log::info!("hub events: {e}");
                if connected {
                    connected = false;
                    if tx.send_blocking(Event::Disconnected).is_err() {
                        return;
                    }
                }
            }
        }
        // Wait in small steps so a stop is seen quickly.
        let until = Instant::now() + wait;
        while Instant::now() < until && !stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(100));
        }
        wait = (wait * 2).min(Duration::from_secs(8));
    }
}

enum Failure {
    Unauthorized,
    Other(String),
}

fn connect(url: &str, token: Option<&str>) -> Result<WebSocket<TcpStream>, Failure> {
    let other = |e: &dyn std::fmt::Display| Failure::Other(e.to_string());
    let mut request = url.into_client_request().map_err(|e| other(&e))?;
    if let Some(t) = token {
        let value = HeaderValue::from_str(&format!("Bearer {t}")).map_err(|e| other(&e))?;
        request.headers_mut().insert("Authorization", value);
    }
    let host = request.uri().host().unwrap_or_default().to_string();
    let port = request.uri().port_u16().unwrap_or(80);
    let addr = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|e| other(&e))?
        .next()
        .ok_or_else(|| Failure::Other(format!("no address for {host}")))?;
    let stream =
        TcpStream::connect_timeout(&addr, Duration::from_secs(4)).map_err(|e| other(&e))?;
    stream.set_nodelay(true).ok();
    stream
        .set_read_timeout(Some(Duration::from_millis(250)))
        .map_err(|e| other(&e))?;
    match tungstenite::client(request, stream) {
        Ok((ws, _)) => Ok(ws),
        Err(tungstenite::HandshakeError::Failure(tungstenite::Error::Http(r)))
            if r.status() == 401 =>
        {
            Err(Failure::Unauthorized)
        }
        Err(e) => Err(other(&e)),
    }
}

fn read(ws: &mut WebSocket<TcpStream>, stop: &AtomicBool, tx: &async_channel::Sender<Event>) {
    let mut last_seen = Instant::now();
    let mut pinged = false;
    while !stop.load(Ordering::Relaxed) {
        match ws.read() {
            Ok(Message::Text(text)) => {
                last_seen = Instant::now();
                pinged = false;
                if let Ok(value) = serde_json::from_str::<Value>(text.as_str()) {
                    for event in parse(&value) {
                        if tx.send_blocking(event).is_err() {
                            return;
                        }
                    }
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(_) => {
                last_seen = Instant::now();
                pinged = false;
            }
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => {
                log::info!("hub events: {e}");
                return;
            }
        }
        // A quiet Hub is asked once after 20 s; no answer within 8 s means the link is gone (an
        // iPhone that slept, a Hub that rebooted), which a blocked read would not notice.
        let quiet = last_seen.elapsed();
        if quiet > Duration::from_secs(28) {
            return;
        }
        if quiet > Duration::from_secs(20) && !pinged {
            pinged = true;
            let ping = json!({"action": "ping"}).to_string();
            if ws.send(Message::text(ping)).is_err() {
                return;
            }
        }
    }
}

/// The events of one frame the remote cares about.
pub fn parse(v: &Value) -> Vec<Event> {
    let kind = v.get("type").and_then(Value::as_str).unwrap_or_default();
    let from = |v: &Value| serde_json::from_value::<CurrentActivity>(v.clone()).ok();
    let states = |v: Option<&Value>| -> Vec<DeviceState> {
        v.and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|i| serde_json::from_value(i.clone()).ok())
                    .collect()
            })
            .unwrap_or_default()
    };
    match kind {
        "activity_state" | "pong" => from(v).map(Event::Activity).into_iter().collect(),
        "activity_progress" => serde_json::from_value(v.clone())
            .ok()
            .map(Event::Progress)
            .into_iter()
            .collect(),
        "device_state" => vec![Event::Devices {
            states: states(v.get("devices")),
            full: false,
        }],
        "config_changed" => {
            let files = v.get("files").and_then(Value::as_array);
            let matters = files.is_none_or(|f| {
                f.iter()
                    .any(|x| matches!(x.as_str(), Some("devices" | "activities" | "remote_map")))
            });
            if matters {
                vec![Event::ConfigChanged]
            } else {
                Vec::new()
            }
        }
        "snapshot" => {
            let mut out = Vec::new();
            if let Some(state) = v.get("activity_state").and_then(from) {
                out.push(Event::Activity(state));
            }
            out.push(Event::Devices {
                states: states(v.get("device_state")),
                full: true,
            });
            out
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(ws_url("http://10.0.0.5:8089"), "ws://10.0.0.5:8089/ws");
        assert_eq!(ws_url("http://hub.local:8089/"), "ws://hub.local:8089/ws");
    }

    #[test]
    fn frames() {
        let snap = json!({"type": "snapshot",
            "activity_state": {"type": "activity_state", "activity": "12", "state": 2, "queued": null},
            "device_state": [{"device": "5", "available": true, "power": "on"}]});
        let events = parse(&snap);
        assert!(matches!(&events[0], Event::Activity(a) if a.activity == "12" && a.state == 2));
        assert!(
            matches!(&events[1], Event::Devices { states, full: true } if states[0].device == "5")
        );

        let only_settings = json!({"type": "config_changed", "files": ["settings"]});
        assert!(parse(&only_settings).is_empty());
        let devices = json!({"type": "config_changed", "files": ["settings", "devices"]});
        assert!(matches!(parse(&devices)[0], Event::ConfigChanged));
        let keys = json!({"type": "config_changed", "files": ["remote_map"]});
        assert!(matches!(parse(&keys)[0], Event::ConfigChanged));
        assert!(parse(&json!({"type": "bt_status"})).is_empty());
    }
}
