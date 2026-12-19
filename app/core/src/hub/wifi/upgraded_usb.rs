//! Wi-Fi after a verified upgrade. Never use the shared USB IP as identity.
use super::{Credentials, Encryption};
use crate::hub::unit_id::UnitId;
use serde_json::Value;
use zeroize::Zeroizing;

const CHANGED: &str = "Keep the same Hub connected by USB. Setup could not confirm its identity.";
const SIGN_IN: &str = "Use Network & Wi-Fi in the Hub web interface, then choose Check again here.";
const UNKNOWN: &str =
    "Could not confirm the connection. Choose Check again before resending settings.";

fn check_unit(status: &Value, expected: UnitId) -> Result<(), &'static str> {
    if status["ok"] != true
        || status["hub_id"].as_str().and_then(UnitId::from_serial) != Some(expected)
    {
        return Err(CHANGED);
    }
    if status["auth_enabled"] != false {
        return Err(SIGN_IN);
    }
    Ok(())
}

fn body(credentials: &Credentials) -> Result<Zeroizing<String>, &'static str> {
    #[derive(serde::Serialize)]
    struct Join<'a> {
        ssid: &'a str,
        password: &'a str,
        open: bool,
        apply: &'static str,
    }
    serde_json::to_string(&Join {
        ssid: &credentials.ssid,
        password: &credentials.password,
        open: credentials.encryption == Encryption::Open,
        apply: "reconfigure",
    })
    .map(Zeroizing::new)
    .map_err(|_| "Check the network name and password.")
}

fn result(code: u16, reply: &[u8]) -> Result<(), &'static str> {
    match code {
        200 if serde_json::from_slice::<Value>(reply).is_ok_and(|r| r["ok"] == true) => Ok(()),
        400 => Err("Check the 2.4 GHz network name and password. The Hub could not join."),
        401 | 403 => Err(SIGN_IN),
        409 => Err("The Hub is already testing a network. Wait a moment and check again."),
        _ => Err(UNKNOWN),
    }
}

/// Called only after a user submits the network form. Keep the API socket
/// open across the last owner-key check to rule out a USB swap. The Hub
/// tests the network before committing it. Never retry a write automatically.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub fn join(
    unit: UnitId,
    credentials: &Credentials,
    confirm_owner: impl FnOnce() -> bool,
) -> Result<(), &'static str> {
    use crate::net::{self, Host, Request, API_PORT};
    use crate::remote::usb_net::{hub_adapter, hub_port, HUB_IP};
    use std::time::Duration;
    let adapter = hub_adapter().ok_or(CHANGED)?;
    let host = Host::parse(&HUB_IP.to_string()).map_err(|_| CHANGED)?;
    let connect = || {
        let (stream, mac) = hub_port(API_PORT).map_err(|_| CHANGED)?;
        if mac != adapter.1 || hub_adapter() != Some(adapter) {
            return Err(CHANGED);
        }
        Ok(stream)
    };
    let addr = (HUB_IP, API_PORT).into();
    let get = |path: &str| -> Result<Value, &'static str> {
        let r = net::request_on(
            connect()?,
            addr,
            &host,
            &Request::get(path),
            Duration::from_secs(8),
            None,
        )
        .map_err(|_| CHANGED)?;
        if r.status == 401 || r.status == 403 {
            return Err(SIGN_IN);
        }
        if r.status != 200 {
            return Err(CHANGED);
        }
        serde_json::from_slice(&r.body).map_err(|_| CHANGED)
    };
    check_unit(&get("/api/status")?, unit)?;
    let network = get("/api/network-status")?;
    if network["ok"] != true || network["config"]["usb_wifi_setup"] != true {
        return Err(SIGN_IN);
    }
    let stream = connect()?;
    if !confirm_owner() || hub_adapter() != Some(adapter) {
        return Err(CHANGED);
    }
    let data = body(credentials)?;
    let reply = net::request_on(
        stream,
        addr,
        &host,
        &Request::post("/api/wifi-save", &data),
        Duration::from_secs(100),
        None,
    )
    .map_err(|_| UNKNOWN)?;
    result(reply.status, &reply.body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_selected_usb_unit_without_account_auth_qualifies() {
        let id = "20200101000000-123456";
        let expected = UnitId::from_serial(id).unwrap();
        let mut status = json!({"ok":true, "hub_id":id, "auth_enabled":false});
        assert_eq!(check_unit(&status, expected), Ok(()));
        status["auth_enabled"] = json!(true);
        assert_eq!(check_unit(&status, expected), Err(SIGN_IN));
        status["auth_enabled"] = Value::Null;
        assert_eq!(check_unit(&status, expected), Err(SIGN_IN));
        status["auth_enabled"] = json!(false);
        status["hub_id"] = json!("20200101000000-123457");
        assert_eq!(check_unit(&status, expected), Err(CHANGED));
        status["hub_id"] = Value::Null;
        assert_eq!(check_unit(&status, expected), Err(CHANGED));
    }

    #[test]
    fn join_tests_before_saving_and_never_echoes_the_reply() {
        let c = Credentials::new("Room \"A\"", "test-pass", Encryption::Wpa2Psk).unwrap();
        let payload: Value = serde_json::from_str(&body(&c).unwrap()).unwrap();
        assert_eq!(
            payload,
            json!({"ssid":"Room \"A\"", "password":"test-pass", "open":false, "apply":"reconfigure"})
        );
        assert!(result(200, br#"{"ok":true}"#).is_ok());
        for code in [200, 400, 401, 409, 500] {
            assert!(!result(code, br#"{"ok":false,"error":"test-pass"}"#)
                .unwrap_err()
                .contains("test-pass"));
        }
    }
}
