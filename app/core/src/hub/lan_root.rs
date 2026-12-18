//! Orchestration for rooting a stock Hub over its LAN control service.
//!
//! This ports the sequence of `tools/root_hub_lan.py` on top of the transports in
//! [`crate::hub::lan_control`] and the payload builders in [`crate::hub::lan_payload`].
//!
//! The pure decision logic in this module — model/skin resolution, the identity
//! cross-check that binds a root to a known physical unit, the transport-selection
//! plan, and the staging path helpers — is unit-tested here. The full device I/O
//! sequence (arming the TDE gate, staging chunks, triggering the installer, waiting
//! for SSH) *drives* these decisions against a real Hub; it can only be validated on
//! hardware and is built in later slices on top of these primitives. Nothing in this
//! module contacts a Hub.

use crate::hub::unit_id::UnitId;

/// Default control-service ports, matching `tools/root_hub_lan.py`.
pub const XMPP_PORT: u16 = 5222;
pub const HBUS_PORT: u16 = 8088;
pub const SSH_PORT: u16 = 22;
/// Service domain used for the WebSocket HBus endpoint.
pub const DEFAULT_DOMAIN: &str = "svcs.myharmony.com";
/// Lua source is pushed in pieces this size to avoid control-service truncation.
pub const LUA_CHUNK_SIZE: usize = 512;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("Neither the stock control service nor SSH answered on this address")]
    Unreachable,
    #[error("The Hub at this address is already rooted (SSH is open)")]
    AlreadyRooted,
    #[error("The factory serial over the network does not match the one you entered")]
    SerialMismatch,
    #[error("This looks like a {found}, not the {expected} you selected")]
    ModelMismatch {
        expected: &'static str,
        found: &'static str,
    },
    #[error("Unrecognized Hub model (skin {0})")]
    UnsupportedModel(String),
}

/// The descriptive model a stock `skin` identifies, or `None` for an unknown skin.
///
/// Skins 97 and 106 are the standard Hub; 115 (`0x73`) is the Pro 2400. This mirrors
/// the skin table in `probe_identity` and `root_hub_lan.py`, and the models accepted by
/// [`crate::hub::stock_export::lan::Selection::new`].
pub fn model_for_skin(skin: &str) -> Option<&'static str> {
    match skin {
        "97" | "106" => Some("Standard Hub"),
        "115" | "0x73" => Some("Pro 2400"),
        _ => None,
    }
}

/// Cross-check the identity probed over the control service against the operator's
/// selection (the IP, factory serial and model they entered). This binds the root to a
/// known physical unit *before* anything is written, and rejects a confused or swapped
/// target. The serial must match exactly and the probed skin must resolve to the
/// selected model.
pub fn check_identity(
    probed_unit: UnitId,
    probed_skin: &str,
    selected_unit: UnitId,
    selected_model: &str,
) -> Result<(), Error> {
    if probed_unit != selected_unit {
        return Err(Error::SerialMismatch);
    }
    match model_for_skin(probed_skin) {
        Some(model) if model == selected_model => Ok(()),
        Some(found) => Err(Error::ModelMismatch {
            expected: model_for_static(selected_model),
            found,
        }),
        None => Err(Error::UnsupportedModel(probed_skin.to_owned())),
    }
}

/// Normalize a selected model string to one of the two static labels, for error text.
fn model_for_static(model: &str) -> &'static str {
    match model {
        "Pro 2400" => "Pro 2400",
        _ => "Standard Hub",
    }
}

/// Which transport to drive, decided from which control-service ports answer.
///
/// Mirrors the port ladder in `root_hub_lan.py`'s `main`: SSH already open means the
/// Hub is rooted; an open XMPP port is used directly; otherwise the HBus HTTP port is
/// used, first attempting to enable XMPP over a WebSocket and falling back to HTTP POST.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// SSH (22) already answers — nothing to do.
    AlreadyRooted,
    /// Use the XMPP transport on [`XMPP_PORT`].
    Xmpp,
    /// Only the HBus port answers; try to enable XMPP, else use HTTP POST.
    Hbus,
}

/// Decide the transport plan from the observed port states.
pub fn choose_transport(ssh_open: bool, xmpp_open: bool, hbus_open: bool) -> Result<Plan, Error> {
    if ssh_open {
        return Err(Error::AlreadyRooted);
    }
    if xmpp_open {
        return Ok(Plan::Xmpp);
    }
    if hbus_open {
        return Ok(Plan::Hbus);
    }
    Err(Error::Unreachable)
}

/// A `/cache`-relative traversal path, as the `harmony.log?put` write primitive expects.
pub fn cache_traversal_path(abs_path: &str) -> String {
    format!("..{abs_path}")
}

/// A `/data`-relative traversal path, as the `connect.jsonfiletransfer?put` primitive expects.
pub fn data_traversal_path(abs_path: &str) -> String {
    format!("../..{abs_path}")
}

/// Split ASCII Lua source into pieces of at most `chunk` bytes, preserving order.
/// Matches `root_hub_lan.py`'s `split_text`: empty input yields no pieces.
pub fn split_text(text: &str, chunk: usize) -> Vec<String> {
    debug_assert!(chunk > 0);
    text.as_bytes()
        .chunks(chunk)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERIAL_A: &str = "12345678901234-123456";
    const SERIAL_B: &str = "12345678901234-654321";

    fn unit(serial: &str) -> UnitId {
        UnitId::from_serial(serial).expect("valid serial")
    }

    #[test]
    fn skin_resolves_to_model() {
        assert_eq!(model_for_skin("97"), Some("Standard Hub"));
        assert_eq!(model_for_skin("106"), Some("Standard Hub"));
        assert_eq!(model_for_skin("115"), Some("Pro 2400"));
        assert_eq!(model_for_skin("0x73"), Some("Pro 2400"));
        assert_eq!(model_for_skin("999"), None);
        assert_eq!(model_for_skin(""), None);
    }

    #[test]
    fn identity_matches_when_serial_and_model_agree() {
        check_identity(unit(SERIAL_A), "106", unit(SERIAL_A), "Standard Hub").unwrap();
        check_identity(unit(SERIAL_A), "115", unit(SERIAL_A), "Pro 2400").unwrap();
    }

    #[test]
    fn identity_rejects_a_different_serial() {
        assert_eq!(
            check_identity(unit(SERIAL_B), "106", unit(SERIAL_A), "Standard Hub"),
            Err(Error::SerialMismatch)
        );
    }

    #[test]
    fn identity_rejects_a_model_the_skin_contradicts() {
        // Right unit, but a Pro skin while the operator selected a standard Hub.
        assert_eq!(
            check_identity(unit(SERIAL_A), "115", unit(SERIAL_A), "Standard Hub"),
            Err(Error::ModelMismatch {
                expected: "Standard Hub",
                found: "Pro 2400"
            })
        );
    }

    #[test]
    fn identity_rejects_an_unknown_skin() {
        assert_eq!(
            check_identity(unit(SERIAL_A), "999", unit(SERIAL_A), "Standard Hub"),
            Err(Error::UnsupportedModel("999".into()))
        );
    }

    #[test]
    fn transport_plan_follows_the_port_ladder() {
        // SSH open -> already rooted, whatever else is open.
        assert_eq!(
            choose_transport(true, true, true),
            Err(Error::AlreadyRooted)
        );
        assert_eq!(
            choose_transport(true, false, false),
            Err(Error::AlreadyRooted)
        );
        // XMPP open (and not SSH) -> XMPP.
        assert_eq!(choose_transport(false, true, false), Ok(Plan::Xmpp));
        assert_eq!(choose_transport(false, true, true), Ok(Plan::Xmpp));
        // Only HBus -> HBus ladder.
        assert_eq!(choose_transport(false, false, true), Ok(Plan::Hbus));
        // Nothing answers -> unreachable.
        assert_eq!(
            choose_transport(false, false, false),
            Err(Error::Unreachable)
        );
    }

    #[test]
    fn traversal_paths_match_the_python_tool() {
        assert_eq!(cache_traversal_path("/pkg/x/y.lua"), "../pkg/x/y.lua");
        assert_eq!(data_traversal_path("/pkg/x"), "../../pkg/x");
    }

    #[test]
    fn split_text_chunks_in_order_and_empties_to_nothing() {
        assert_eq!(split_text("abcdef", 2), vec!["ab", "cd", "ef"]);
        assert_eq!(split_text("abcde", 2), vec!["ab", "cd", "e"]);
        assert!(split_text("", 4).is_empty());
        let joined: String = split_text("hello world", LUA_CHUNK_SIZE).concat();
        assert_eq!(joined, "hello world");
    }
}
