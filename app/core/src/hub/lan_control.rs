//! Stock Harmony control service transports.
use crate::net::{self, Host};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Network(#[from] net::NetError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Protocol(String),
}
#[derive(Debug, Clone, Default)]
pub struct Response {
    pub raw: String,
    pub code: String,
    pub error: String,
    pub payload: String,
}
pub trait Transport {
    fn call(&mut self, cmd: &str, body: Value, timeout: Duration) -> Result<Response, Error>;
}

/// The log service writes locally only in provisioning mode 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WritePath {
    Log,
    PackageCommand,
}

pub fn provisioning_write_path(transport: &mut dyn Transport) -> Result<WritePath, Error> {
    let response = transport.call("setup.account", Value::Null, Duration::from_secs(15))?;
    if response.code != "200" {
        return Err(Error::Protocol(
            "Could not determine provisioning mode".into(),
        ));
    }
    let account: Value = serde_json::from_str(&response.payload)?;
    let mode = account.get("mode");
    Ok(
        if mode.and_then(Value::as_i64) == Some(3) || mode.and_then(Value::as_str) == Some("3") {
            WritePath::Log
        } else {
            WritePath::PackageCommand
        },
    )
}

/// Verified stock identity and model metadata from `connect.sysinfo?get`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockProbe {
    pub unit: crate::hub::unit_id::UnitId,
    pub skin: String,
    pub model: &'static str,
    pub firmware: Option<String>,
}

/// Query the stock service without changing the Hub. A missing factory serial is
/// deliberately an error: the install backup must be bound to a physical unit.
pub fn probe_identity(
    transport: &mut dyn Transport,
) -> Result<(crate::hub::unit_id::UnitId, String), Error> {
    let info = probe_stock_info(transport)?;
    Ok((info.unit, info.skin))
}

/// Query the stock service for its factory identity, confirmed model, and firmware version.
pub fn probe_stock_info(transport: &mut dyn Transport) -> Result<StockProbe, Error> {
    let response = transport.call("connect.sysinfo?get", Value::Null, Duration::from_secs(15))?;
    if response.code != "200" {
        return Err(Error::Protocol(
            "Stock system information was not available".into(),
        ));
    }
    let value: Value = serde_json::from_str(&response.payload)?;
    let serial = value
        .get("serial_number")
        .and_then(Value::as_str)
        .and_then(crate::hub::unit_id::UnitId::from_serial)
        .ok_or_else(|| {
            Error::Protocol("Stock service did not provide a valid factory identity".into())
        })?;
    let skin = value
        .get("skin")
        .or_else(|| value.get("hwSkin"))
        .map(txt)
        .unwrap_or_default();
    let model = crate::hub::lan_root::model_for_skin(&skin)
        .ok_or_else(|| Error::Protocol("Unrecognized Hub model".into()))?;
    let firmware = ["fw_ver", "version", "hubFirmwareVersion"]
        .into_iter()
        .find_map(|k| {
            value
                .get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        });
    Ok(StockProbe {
        unit: serial,
        skin,
        model,
        firmware,
    })
}

/// Read-only LAN probe for a stock Hub. Refuses if SSH is already open or if the
/// control service does not return a valid factory serial and supported skin.
pub fn probe_stock_over_lan(host: &Host) -> Result<StockProbe, Error> {
    if net::port_open(
        host,
        crate::hub::lan_root::SSH_PORT,
        Duration::from_millis(1500),
    )
    .unwrap_or(false)
    {
        return Err(Error::Protocol(
            "The Hub at this address already has SSH open".into(),
        ));
    }
    if net::port_open(
        host,
        crate::hub::lan_root::XMPP_PORT,
        Duration::from_millis(2000),
    )
    .unwrap_or(false)
    {
        let mut xmpp = Xmpp::connect(host, crate::hub::lan_root::XMPP_PORT)?;
        return probe_stock_info(&mut xmpp);
    }
    if net::port_open(
        host,
        crate::hub::lan_root::HBUS_PORT,
        Duration::from_millis(2000),
    )
    .unwrap_or(false)
    {
        let mut http = HttpPost::new(host.clone(), crate::hub::lan_root::HBUS_PORT);
        return probe_stock_info(&mut http);
    }
    Err(Error::Protocol(
        "Neither the stock control service nor SSH answered on this address".into(),
    ))
}

const XMPP_AUTOMATION_CONFIG_URI: &str = "dynamite://HomeAutomationService/Config/";

pub fn extract_numeric_ids(text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut add = |val: &str| {
        let t = val.trim();
        if t.len() >= 4 && t.bytes().all(|b| b.is_ascii_digit()) && !ids.iter().any(|x| x == t) {
            ids.push(t.to_owned());
        }
    };
    for key in ["activeRemoteId", "remoteId", "hubId", "globalRemoteId"] {
        let mut rest = text;
        while let Some(idx) = rest.find(key) {
            rest = &rest[idx + key.len()..];
            let trimmed = rest.trim_start_matches(|c: char| {
                c == '"' || c == '\'' || c == ':' || c == '=' || c == ',' || c.is_ascii_whitespace()
            });
            let digits: String = trimmed.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty() {
                add(&digits);
            }
        }
    }
    ids
}

pub fn discover_hub_ids_http(host: &Host, port: u16) -> Vec<String> {
    let probes = [
        "setup.account?getProvisionInfo",
        "vnd.logitech.setup/vnd.logitech.account?getProvisionInfo",
        "connect.sysinfo?get",
        "setup.account?getGlobalRemote",
    ];
    let mut ids = Vec::new();
    let mut http = HttpPost::new(host.clone(), port);
    for cmd in probes {
        if let Ok(resp) = http.call(cmd, Value::Null, Duration::from_secs(6)) {
            for id in extract_numeric_ids(&resp.raw) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    ids
}

pub fn provision_mode2_http(host: &Host, port: u16, hub_id: &str) -> Vec<String> {
    let mut http = HttpPost::new(host.clone(), port);
    let body = json!({
        "provisionInfo": {
            "mode": 2,
            "authToken": "local-root",
            "accountId": "1",
            "activeRemoteId": hub_id,
            "name": "root-tool",
            "susChannel": "0",
            "language": "en"
        }
    });
    let Ok(resp) = http.call("setup.account?provision", body, Duration::from_secs(10)) else {
        return Vec::new();
    };
    let ids = discover_hub_ids_http(host, port);
    if !ids.is_empty() {
        return ids;
    }
    if resp.code == "200" || resp.raw.contains(":200") || resp.raw.contains("\"200\"") {
        return vec![hub_id.to_owned()];
    }
    Vec::new()
}

pub fn enable_xmpp_via_websocket(
    host: &Host,
    hbus_port: u16,
    domain: &str,
    xmpp_port: u16,
    wait: Duration,
) -> bool {
    if net::port_open(host, xmpp_port, Duration::from_millis(1500)).unwrap_or(false) {
        return true;
    }
    let mut hub_ids = discover_hub_ids_http(host, hbus_port);
    if hub_ids.is_empty() {
        hub_ids = provision_mode2_http(host, hbus_port, "90000001");
    }
    for hub_id in hub_ids {
        let mut ws = WebSocket::new(host.clone(), hub_id, hbus_port, domain.to_owned());
        let Ok(get_resp) = ws.call(
            "proxy.resource?get",
            json!({ "uri": XMPP_AUTOMATION_CONFIG_URI }),
            Duration::from_secs(20),
        ) else {
            continue;
        };
        let Ok(data) = serde_json::from_str::<Value>(&get_resp.payload) else {
            continue;
        };
        let mut resource = match data.get("resource") {
            Some(Value::Object(obj)) => Value::Object(obj.clone()),
            Some(Value::String(s)) => match serde_json::from_str::<Value>(s) {
                Ok(v @ Value::Object(_)) => v,
                _ => continue,
            },
            _ => continue,
        };
        resource["enableXMPP"] = json!(1);
        let mut params = json!({
            "uri": XMPP_AUTOMATION_CONFIG_URI,
            "resource": resource,
        });
        if let Some(hetag) = data.get("hetag").or_else(|| data.get("heTag")) {
            params["hetag"] = hetag.clone();
        }
        if ws
            .call("proxy.resource?put", params, Duration::from_secs(30))
            .is_err()
        {
            continue;
        }
        let deadline = std::time::Instant::now() + wait;
        while std::time::Instant::now() < deadline {
            if net::port_open(host, xmpp_port, Duration::from_secs(1)).unwrap_or(false) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(1500));
        }
    }
    false
}
fn txt(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        _ => v.to_string(),
    }
}
fn val(v: &Value, k: &str) -> String {
    v.get(k).map(txt).unwrap_or_default()
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&#x27;")
        .replace('"', "&quot;")
}
fn unxml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}
fn attr(s: &str, n: &str) -> String {
    for q in ['\'', '"'] {
        if let Some((_, rest)) = s.split_once(&format!("{n}={q}")) {
            if let Some((v, _)) = rest.split_once(q) {
                return unxml(v);
            }
        }
    }
    String::new()
}
fn read_until(s: &mut TcpStream, marker: &[u8]) -> Result<String, Error> {
    let mut b = Vec::new();
    let mut c = [0];
    while b.len() < 2_000_000 {
        s.read_exact(&mut c)?;
        b.push(c[0]);
        if b.ends_with(marker) {
            return Ok(String::from_utf8_lossy(&b).into_owned());
        }
    }
    Err(Error::Protocol("Response too long".into()))
}
const STREAM:&str="<stream:stream to='connect.logitech.com' xmlns='jabber:client' xmlns:stream='http://etherx.jabber.org/streams' version='1.0'>";
pub struct Xmpp {
    stream: TcpStream,
    counter: u64,
}
impl Xmpp {
    pub fn connect(host: &Host, port: u16) -> Result<Self, Error> {
        let (mut s, _) = net::connect(host, port, Duration::from_secs(8))?;
        s.set_read_timeout(Some(Duration::from_secs(8)))?;
        s.set_write_timeout(Some(Duration::from_secs(8)))?;
        s.write_all(STREAM.as_bytes())?;
        read_until(&mut s, b"</stream:features>")?;
        write!(
            s,
            "<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' mechanism='PLAIN'>{}</auth>",
            STANDARD.encode(b"\0harmony-root-tool\0x")
        )?;
        loop {
            let tag = read_until(&mut s, b">")?;
            if tag.contains("<success") {
                break;
            }
            if tag.contains("<failure") {
                return Err(Error::Protocol("XMPP authentication failed".into()));
            }
        }
        s.write_all(STREAM.as_bytes())?;
        read_until(&mut s, b"</stream:features>")?;
        Ok(Self {
            stream: s,
            counter: 0,
        })
    }
}
impl Transport for Xmpp {
    fn call(&mut self, cmd: &str, body: Value, timeout: Duration) -> Result<Response, Error> {
        self.counter += 1;
        let id = format!("xr-{}", self.counter);
        self.stream.set_read_timeout(Some(timeout))?;
        self.stream.set_write_timeout(Some(timeout))?;
        write!(self.stream,"<iq type='get' id='{id}' from='harmony-root-tool'><oa xmlns='connect.logitech.com' mime='{}'>{}</oa></iq>",xml(cmd),xml(&txt(&body)))?;
        let raw = read_until(&mut self.stream, b"</iq>")?;
        if !raw.contains(&format!("id='{id}'")) && !raw.contains(&format!("id=\"{id}\"")) {
            return Err(Error::Protocol("Unexpected XMPP response".into()));
        }
        let payload = if let Some((_, r)) = raw.split_once("<![CDATA[") {
            r.split_once("]]>")
                .map(|(x, _)| x.to_owned())
                .unwrap_or_default()
        } else {
            raw.split_once("<oa ")
                .and_then(|(_, r)| r.split_once('>'))
                .and_then(|(_, r)| r.split_once("</oa>"))
                .map(|(x, _)| unxml(x))
                .unwrap_or_default()
        };
        Ok(Response {
            code: attr(&raw, "errorcode"),
            error: attr(&raw, "errorstring"),
            payload,
            raw,
        })
    }
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|v| u8::from_str_radix(v, 16).ok())
                .ok_or(())
            {
                out.push(x);
                i += 3;
            } else {
                out.push(b[i]);
                i += 1;
            }
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub struct HttpPost {
    host: Host,
    port: u16,
    counter: u64,
}
impl HttpPost {
    pub fn new(host: Host, port: u16) -> Self {
        Self {
            host,
            port,
            counter: 0,
        }
    }
}
impl Transport for HttpPost {
    fn call(&mut self, cmd: &str, body: Value, timeout: Duration) -> Result<Response, Error> {
        self.counter += 1;
        let mut obj = json!({"id":self.counter,"cmd":cmd,"timeout":timeout.as_millis() as u64});
        match body {
            Value::Object(_) => obj["params"] = body,
            Value::String(s) if s.contains('=') => {
                let mut p = serde_json::Map::new();
                for pair in s.split('&') {
                    if let Some((k, v)) = pair.split_once('=') {
                        p.insert(decode(k), Value::String(decode(v)));
                    }
                }
                obj["params"] = Value::Object(p)
            }
            _ => {}
        }
        let data = obj.to_string();
        let res = net::request_with_origin(
            &self.host,
            self.port,
            &net::Request::post("/", &data),
            timeout,
            Some("http://sl.dhg.myharmony.com"),
        )?;
        let raw = String::from_utf8_lossy(&res.body).into_owned();
        let v: Value = serde_json::from_str(&raw)?;
        Ok(Response {
            code: val(&v, "code"),
            error: val(&v, "msg"),
            payload: val(&v, "data"),
            raw,
        })
    }
}
/// One WebSocket request on the local HBus endpoint.
pub struct WebSocket {
    host: Host,
    hub_id: String,
    port: u16,
    domain: String,
}
impl WebSocket {
    pub fn new(host: Host, hub_id: String, port: u16, domain: String) -> Self {
        Self {
            host,
            hub_id,
            port,
            domain,
        }
    }
}
impl Transport for WebSocket {
    fn call(&mut self, cmd: &str, body: Value, timeout: Duration) -> Result<Response, Error> {
        let (mut s, _) = net::connect(&self.host, self.port, Duration::from_secs(8))?;
        s.set_read_timeout(Some(timeout + Duration::from_secs(8)))?;
        s.set_write_timeout(Some(timeout))?;
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce)
            .map_err(|_| Error::Protocol("Random number unavailable".into()))?;
        let key = STANDARD.encode(nonce);
        write!(s,"GET /?domain={}&hubId={} HTTP/1.1\r\nHost: {}:{}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",self.domain,self.hub_id,self.host.for_url(),self.port,key)?;
        let headers = read_until(&mut s, b"\r\n\r\n")?;
        let digest = ring::digest::digest(
            &ring::digest::SHA1_FOR_LEGACY_USE_ONLY,
            format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
        );
        let accept = STANDARD.encode(digest.as_ref());
        if !headers.starts_with("HTTP/1.1 101 ")
            || !headers.lines().any(|l| {
                l.split_once(':').is_some_and(|(n, v)| {
                    n.eq_ignore_ascii_case("sec-websocket-accept") && v.trim() == accept
                })
            })
        {
            return Err(Error::Protocol("WebSocket upgrade failed".into()));
        }
        let id = format!(
            "xroot-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        );
        let msg=json!({"hubId":self.hub_id,"timeout":timeout.as_secs(),"hbus":{"id":id,"cmd":cmd,"params":body}}).to_string();
        let bytes = msg.as_bytes();
        let mut frame = vec![0x81];
        if bytes.len() < 126 {
            frame.push(0x80 | bytes.len() as u8)
        } else if bytes.len() < 65536 {
            frame.push(0xfe);
            frame.extend_from_slice(&(bytes.len() as u16).to_be_bytes())
        } else {
            frame.push(0xff);
            frame.extend_from_slice(&(bytes.len() as u64).to_be_bytes())
        }
        let mut mask = [0; 4];
        getrandom::fill(&mut mask)
            .map_err(|_| Error::Protocol("Random number unavailable".into()))?;
        frame.extend_from_slice(&mask);
        frame.extend(bytes.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        s.write_all(&frame)?;
        let mut h = [0; 2];
        s.read_exact(&mut h)?;
        if h[0] & 15 != 1 || h[0] & 128 == 0 {
            return Err(Error::Protocol("Unexpected WebSocket frame".into()));
        }
        let len = match h[1] & 127 {
            126 => {
                let mut b = [0; 2];
                s.read_exact(&mut b)?;
                u16::from_be_bytes(b) as u64
            }
            127 => {
                let mut b = [0; 8];
                s.read_exact(&mut b)?;
                u64::from_be_bytes(b)
            }
            n => n as u64,
        };
        if len > 2_000_000 {
            return Err(Error::Protocol("Response too long".into()));
        }
        let mut mask = [0; 4];
        if h[1] & 128 != 0 {
            s.read_exact(&mut mask)?
        }
        let mut data = vec![0; len as usize];
        s.read_exact(&mut data)?;
        if h[1] & 128 != 0 {
            for (i, b) in data.iter_mut().enumerate() {
                *b ^= mask[i % 4]
            }
        }
        let raw = String::from_utf8_lossy(&data).into_owned();
        let v: Value = serde_json::from_str(&raw)?;
        Ok(Response {
            code: val(&v, "code"),
            error: val(&v, "msg"),
            payload: val(&v, "data"),
            raw,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Fake(Response);
    impl Transport for Fake {
        fn call(&mut self, _: &str, _: Value, _: Duration) -> Result<Response, Error> {
            Ok(self.0.clone())
        }
    }
    #[test]
    fn identity_probe_requires_valid_serial_and_model() {
        let mut hub = Fake(Response {
            code: "200".into(),
            payload: r#"{"serial_number":"12345678901234-123456","skin":115}"#.into(),
            ..Default::default()
        });
        assert_eq!(probe_identity(&mut hub).unwrap().1, "115");
        hub.0.payload = r#"{"skin":115}"#.into();
        assert!(probe_identity(&mut hub).is_err());
        hub.0.payload = r#"{"serial_number":"12345678901234-123456","skin":999}"#.into();
        assert!(probe_identity(&mut hub).is_err());
    }
    #[test]
    fn provisioning_mode_selects_the_local_write_path() {
        let mut hub = Fake(Response {
            code: "200".into(),
            payload: r#"{"mode":3}"#.into(),
            ..Default::default()
        });
        assert_eq!(provisioning_write_path(&mut hub).unwrap(), WritePath::Log);
        hub.0.payload = r#"{"mode":"3"}"#.into();
        assert_eq!(provisioning_write_path(&mut hub).unwrap(), WritePath::Log);
        hub.0.payload = "{}".into();
        assert_eq!(
            provisioning_write_path(&mut hub).unwrap(),
            WritePath::PackageCommand
        );
        hub.0.code = "500".into();
        assert!(provisioning_write_path(&mut hub).is_err());
    }
    #[test]
    fn xml_encoding_and_attributes() {
        let s = "a<&'\"";
        assert_eq!(unxml(&xml(s)), s);
        assert_eq!(
            attr(
                "<oa errorcode='200' errorstring=\"a&amp;b\">",
                "errorstring"
            ),
            "a&b"
        );
    }
    #[test]
    fn decodes_hbus_query_arguments() {
        assert_eq!(decode("a%2Fb+c%26d"), "a/b c&d");
        assert_eq!(decode("é%xx"), "é%xx");
    }
    #[test]
    fn http_posts_hbus_commands() {
        let (port,server)=crate::net::fake::serve_once(b"HTTP/1.1 200 OK\r\nContent-Length: 33\r\nConnection: close\r\n\r\n{\"code\":200,\"data\":{\"skin\":115}} ");
        let mut t = HttpPost::new(Host::parse("127.0.0.1").unwrap(), port);
        let r = t
            .call("connect.sysinfo?get", Value::Null, Duration::from_secs(2))
            .unwrap();
        assert_eq!(r.code, "200");
        assert_eq!(r.payload, "{\"skin\":115}");
        let sent = server.join().unwrap();
        assert!(sent.contains("connect.sysinfo?get"));
        assert!(sent.contains("Origin: http://sl.dhg.myharmony.com\r\n"));
        assert!(sent.contains("Content-Type: application/json\r\n"));
        assert!(sent.contains("Accept: application/json\r\n"));
    }
}
