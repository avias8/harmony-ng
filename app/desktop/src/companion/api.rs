//! Single-origin REST and WebSocket sessions. A token lives in memory only.
//! Do not follow redirects, consult proxy settings, or log server bodies.
use crate::model::{Command, Hub, State};
use hng_core::net::{Host, API_PORT};
use serde_json::{json, Value};
use std::{
    io::ErrorKind,
    net::{TcpStream, ToSocketAddrs},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tungstenite::{client::IntoClientRequest, protocol::WebSocketConfig, Message};
use ureq::Agent;

const HTTP_LIMIT: u64 = 4 * 1024 * 1024;
const FRAME_LIMIT: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Address,
    Login,
    Http(u16),
    Invalid,
    Rejected,
    SaveUnconfirmed,
    Network,
    Validation(&'static str),
}

impl Error {
    pub fn message(self) -> String {
        match self {
            Self::Address => "Enter a Hub IP address or host name, optionally with a port.".into(),
            Self::Login => "Sign in with your Hub account.".into(),
            Self::Http(403) => "This action needs a Hub administrator account.".into(),
            Self::Http(409) => {
                "The Hub is busy or the command needs a specific transport. Refresh and try again."
                    .into()
            }
            Self::Http(429) => {
                "The Hub is limiting requests. Wait a minute before trying again.".into()
            }
            Self::Http(300..=399) => {
                "The Hub tried to redirect the connection. Enter its final address directly.".into()
            }
            Self::Http(code) => format!("The Hub returned HTTP {code}."),
            Self::Invalid => {
                "Unexpected response. Check the address and Harmony-NG version.".into()
            }
            Self::Rejected => {
                "The Hub declined that action. Refresh to check its current state.".into()
            }
            Self::SaveUnconfirmed => "The Hub may have saved your changes. Close this draft and check the refreshed list before trying again.".into(),
            Self::Network => {
                "Can’t reach the Hub. Check the network, address and any HTTPS certificate.".into()
            }
            Self::Validation(detail) => detail.into(),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    host: Host,
    port: u16,
    tls: bool,
}

impl Origin {
    pub fn parse(value: &str) -> Result<Self> {
        let input = value.trim();
        let (tls, address) = match input.split_once("://") {
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => (true, rest),
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") => (false, rest),
            None => (false, input),
            _ => return Err(Error::Address),
        };
        let address = address.strip_suffix('/').unwrap_or(address);
        if address.contains(char::is_whitespace) || address.contains(['@', '/', '?', '#', '\\']) {
            return Err(Error::Address);
        }
        let (name, port) = if let Some(literal) = address.strip_prefix('[') {
            let (name, suffix) = literal.split_once(']').ok_or(Error::Address)?;
            if name.parse::<std::net::Ipv6Addr>().is_err() {
                return Err(Error::Address);
            }
            (
                name,
                if suffix.is_empty() {
                    None
                } else {
                    Some(suffix.strip_prefix(':').ok_or(Error::Address)?)
                },
            )
        } else if address.matches(':').count() == 1 {
            let (name, port) = address.split_once(':').unwrap();
            (name, Some(port))
        } else {
            (address, None)
        };
        let host = Host::parse(name).map_err(|_| Error::Address)?;
        let port = match port {
            None if tls => 443,
            None => API_PORT,
            Some(s) => s
                .parse::<u16>()
                .ok()
                .filter(|&v| v > 0 && s.bytes().all(|b| b.is_ascii_digit()))
                .ok_or(Error::Address)?,
        };
        Ok(Self { host, port, tls })
    }
    fn url(&self, socket: bool) -> String {
        let scheme = match (self.tls, socket) {
            (true, true) => "wss",
            (true, false) => "https",
            (false, true) => "ws",
            (false, false) => "http",
        };
        format!("{scheme}://{}:{}", self.host.for_url(), self.port)
    }
    pub fn display(&self) -> String {
        self.url(false)
    }
    pub fn encrypted(&self) -> bool {
        self.tls
    }
}

#[derive(Clone)]
pub struct Client {
    pub origin: Origin,
    agent: Agent,
    token: Option<String>,
}

impl Client {
    pub fn new(origin: Origin) -> Self {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let agent = Agent::config_builder()
            .proxy(None)
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_connect(Some(Duration::from_secs(4)))
            .timeout_global(Some(Duration::from_secs(12)))
            .build()
            .into();
        Self {
            origin,
            agent,
            token: None,
        }
    }
    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }
    fn request(&self, path: &str, body: Option<Value>) -> Result<Value> {
        let url = format!("{}/api/{path}", self.origin.url(false));
        let reply = if let Some(body) = body {
            let mut req = self.agent.post(&url).content_type("application/json");
            if let Some(token) = &self.token {
                req = req.header("Authorization", format!("Bearer {token}"));
            }
            req.send(body.to_string())
        } else {
            let mut req = self.agent.get(&url);
            if let Some(token) = &self.token {
                req = req.header("Authorization", format!("Bearer {token}"));
            }
            req.call()
        };
        let mut reply = reply.map_err(|_| Error::Network)?;
        match reply.status().as_u16() {
            401 => return Err(Error::Login),
            200..=299 => (),
            code => return Err(Error::Http(code)),
        }
        let bytes = reply
            .body_mut()
            .with_config()
            .limit(HTTP_LIMIT)
            .read_to_vec()
            .map_err(|_| Error::Invalid)?;
        let v: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
        if !v.is_object() {
            return Err(Error::Invalid);
        }
        if v["ok"] == false || v["success"] == false {
            return Err(Error::Rejected);
        }
        Ok(v)
    }
    pub fn login(&mut self, username: String, password: String) -> Result<()> {
        let body = json!({"username":username,"password":password});
        let reply = self.request("auth/token", Some(body))?;
        let token = reply["access_token"]
            .as_str()
            .filter(|t| !t.is_empty() && t.len() <= 4096 && t.bytes().all(|b| b.is_ascii_graphic()))
            .ok_or(Error::Invalid)?;
        self.token = Some(token.into());
        Ok(())
    }
    pub fn logout(self) -> Result<()> {
        if self.signed_in() {
            self.request("auth/logout", Some(json!({})))?;
        }
        Ok(())
    }
    pub fn current(&self) -> Result<State> {
        State::read(&self.request("activity", None)?).ok_or(Error::Invalid)
    }
    fn optional(&self, path: &str) -> Result<Value> {
        match self.request(path, None) {
            Err(Error::Http(403 | 404 | 501)) => Ok(Value::Null),
            other => other,
        }
    }
    pub fn load(&self) -> Result<Hub> {
        let status = self.request("status", None)?;
        if !status["hub_name"].is_string() {
            return Err(Error::Invalid);
        }
        let acts = self.request("activities", None)?["activities"].take();
        let devices = self.request("inventory", None)?["devices"].take();
        let rf = self.optional("rf/status")?;
        let bt = self.optional("bt-status")?;
        let mapping = match preferred_slot(&rf) {
            Some(slot) => self.optional(&format!("rf-mapping?slot={slot}"))?,
            None => Value::Null,
        };
        let state = self.request("activity", None)?;
        let mut hub = Hub::from_json(status, acts, devices, state).ok_or(Error::Invalid)?;
        if rf.is_object() {
            hub.remotes.apply_rf_status(&rf);
        }
        if bt.is_object() {
            hub.remotes.apply_bt_status(&bt);
        }
        hub.mapping = mapping;
        Ok(hub)
    }
    pub fn send(&self, command: &Command) -> Result<()> {
        let mut body = command.body();
        body["live"] = json!(true);
        self.request("ir-send", Some(body)).map(|_| ())
    }
    pub fn switch(&self, activity: Option<&str>) -> Result<()> {
        match activity {
            None => self.request("poweroff", Some(json!({}))),
            Some(key) => self.request("activity", Some(json!({"activity":key}))),
        }
        .map(|_| ())
    }
    pub fn save(&self, draft: &crate::edit::Draft) -> Result<()> {
        let (route, field, save) = draft.routes();
        let fresh = self.request(route, None)?;
        if let Some(body) = draft.validate(&fresh[field]).map_err(Error::Validation)? {
            // A new activity has no ID. Retrying after a lost reply could
            // create a second activity. Only the write can be uncertain.
            match self.request(save, Some(body)) {
                Ok(reply) if reply["ok"] == true => {}
                Ok(_) | Err(Error::Network | Error::Invalid | Error::Http(500..=599)) => {
                    return Err(Error::SaveUnconfirmed);
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

fn preferred_slot(rf: &Value) -> Option<u8> {
    let valid = rf["slots"]
        .as_array()?
        .iter()
        .filter(|r| r["active"] == true)
        .filter_map(|r| {
            Some((
                r["has_screen"] == true,
                u8::try_from(r["slot"].as_u64()?).ok()?,
            ))
        });
    valid
        .min_by_key(|(screen, _)| !screen)
        .map(|(_, slot)| slot)
}

pub enum Event {
    Connected,
    Text(String),
    Lost,
}

pub struct Listener {
    pub events: mpsc::Receiver<Event>,
    // Dropping the view cancels the worker even when no events are arriving.
    _cancel: mpsc::Sender<()>,
}

impl Listener {
    pub fn start(client: Client) -> Self {
        let (tx, events) = mpsc::sync_channel(96);
        let (cancel, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut backoff = 1;
            loop {
                if rx.try_recv() != Err(mpsc::TryRecvError::Empty) {
                    return;
                }
                let since = Instant::now();
                let _ = client.read_events(&tx, &rx);
                if tx.send(Event::Lost).is_err() {
                    return;
                }
                if since.elapsed() > Duration::from_secs(20) {
                    backoff = 1;
                }
                if rx.recv_timeout(Duration::from_secs(backoff))
                    != Err(mpsc::RecvTimeoutError::Timeout)
                {
                    return;
                }
                backoff = (backoff * 2).min(25);
            }
        });
        Self {
            events,
            _cancel: cancel,
        }
    }
}

impl Client {
    fn read_events(&self, tx: &mpsc::SyncSender<Event>, cancel: &mpsc::Receiver<()>) -> Option<()> {
        let addrs = (self.origin.host.as_str(), self.origin.port)
            .to_socket_addrs()
            .ok()?;
        let socket = addrs.take(4).find_map(|address| {
            TcpStream::connect_timeout(&address, Duration::from_secs(4)).ok()
        })?;
        socket.set_read_timeout(Some(Duration::from_secs(6))).ok()?;
        socket
            .set_write_timeout(Some(Duration::from_secs(4)))
            .ok()?;
        let timeout = socket.try_clone().ok()?;
        let mut req = format!("{}/ws", self.origin.url(true))
            .into_client_request()
            .ok()?;
        if let Some(token) = &self.token {
            let mut value: tungstenite::http::HeaderValue =
                format!("Bearer {token}").parse().ok()?;
            value.set_sensitive(true);
            req.headers_mut().insert("authorization", value);
        }
        let config = WebSocketConfig::default()
            .max_frame_size(Some(FRAME_LIMIT))
            .max_message_size(Some(FRAME_LIMIT));
        let (mut ws, _) =
            tungstenite::client_tls_with_config(req, socket, Some(config), None).ok()?;
        timeout
            .set_read_timeout(Some(Duration::from_millis(450)))
            .ok()?;
        tx.send(Event::Connected).ok()?;
        let mut last = Instant::now();
        let mut ping = Instant::now();
        while cancel.try_recv() == Err(mpsc::TryRecvError::Empty) {
            match ws.read() {
                Ok(Message::Close(_)) => break,
                Ok(message) => {
                    last = Instant::now();
                    match message {
                        Message::Text(body) => tx.send(Event::Text(body.to_string())).ok()?,
                        Message::Ping(_) => ws.flush().ok()?,
                        _ => (),
                    }
                }
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => break,
            }
            if last.elapsed() > Duration::from_secs(38) {
                break;
            }
            if ping.elapsed() > Duration::from_secs(15) {
                ws.send(Message::Ping(Vec::new().into())).ok()?;
                ping = Instant::now();
            }
        }
        let _ = ws.close(None);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_an_origin_and_keeps_tls() {
        assert_eq!(
            Origin::parse(" Living-room.local/ ").unwrap().display(),
            "http://Living-room.local:8089"
        );
        assert_eq!(
            Origin::parse("https://[::1]/").unwrap().url(true),
            "wss://[::1]:443"
        );
        assert_eq!(
            Origin::parse("192.0.2.3:8090").unwrap().display(),
            "http://192.0.2.3:8090"
        );
        for bad in [
            "",
            "https://",
            "[bad]",
            "admin:key@abc",
            "abc?x",
            "https://hub:0",
            "host:65536",
            "host:",
            "hub://bad",
            "hub/api/status",
            "example//",
            "host\\a",
            "a#b",
            "host\nname",
        ] {
            assert_eq!(Origin::parse(bad), Err(Error::Address), "{bad}");
        }
    }
    // Exercise the actual HTTP stack. A redirect must reach neither
    // another origin nor a second endpoint on the authenticated Hub.
    fn respond_once(headers: String, body: &'static str) -> (Client, thread::JoinHandle<()>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = Origin::parse(&listener.local_addr().unwrap().to_string()).unwrap();
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let request: Vec<String> = BufReader::new(&stream)
                .lines()
                .map_while(|v| {
                    let line = v.unwrap();
                    (!line.is_empty()).then_some(line)
                })
                .collect();
            assert_eq!(request[0], "GET /api/status HTTP/1.1");
            assert!(request
                .iter()
                .any(|line| line.eq_ignore_ascii_case("authorization: Bearer fixture")));
            write!(
                stream,
                "HTTP/1.1 {headers}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        let mut client = Client::new(origin);
        client.token = Some("fixture".into());
        (client, worker)
    }

    #[test]
    fn refuses_auth_redirects() {
        let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        other.set_nonblocking(true).unwrap();
        let location = format!("http://{}/elsewhere", other.local_addr().unwrap());
        let (client, worker) = respond_once(format!("302 Found\r\nLocation: {location}"), "{}");
        assert_eq!(client.request("status", None), Err(Error::Http(302)));
        worker.join().unwrap();
        assert_eq!(other.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    }

    #[test]
    fn classifies_expired_sessions_and_invalid_responses() {
        for (status, body, error) in [
            ("401 Unauthorized", "private server text", Error::Login),
            ("403 Forbidden", "private server text", Error::Http(403)),
            ("200 OK", "[]", Error::Invalid),
            ("200 OK", "private server text", Error::Invalid),
            (
                "200 OK",
                r#"{"ok":false,"error":"private server text"}"#,
                Error::Rejected,
            ),
        ] {
            let (client, worker) = respond_once(status.into(), body);
            assert_eq!(client.request("status", None), Err(error));
            assert!(!error.message().contains("private"));
            worker.join().unwrap();
        }
    }

    #[test]
    fn prefers_touchscreen_mapping() {
        assert_eq!(
            preferred_slot(
                &json!({"slots":[{"active":true,"slot":1},{"active":false,"slot":2,"has_screen":true},{"active":true,"slot":3,"has_screen":true}]})
            ),
            Some(3)
        );
    }
}
