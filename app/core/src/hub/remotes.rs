//! The remotes a Hub knows, unpairing one and pairing a PS3 remote (`hng_remotes`, its spec
//! `docs/REMOTES_SCREEN.md`), over the Hub's REST API with a [`Session`]. The live key presses
//! come over [`super::live`].

use hng_remotes::api::{Call, Method, Problem};
use serde_json::Value;

use super::plugins::Session;
use crate::net::{self, NetError, Request};

pub use hng_remotes::*;

/// Why a remotes request failed.
#[derive(Debug, thiserror::Error)]
pub enum RemotesError {
    #[error(transparent)]
    Net(#[from] NetError),
    #[error("{0}")]
    Hub(#[from] Problem),
}

fn send(session: &Session, call: &Call) -> Result<Value, RemotesError> {
    let request = match call.method {
        Method::Get => Request::get(call.path),
        Method::Post => Request::post(call.path, call.body.as_deref().unwrap_or("{}")),
    };
    let response = net::request(
        &session.host,
        net::API_PORT,
        &request.with_token(session.token()),
        call.timeout,
    )?;
    Ok(api::read(response.status, &response.body)?)
}

/// The remotes, read once (the WebSocket's snapshot gives the same).
pub fn list(session: &Session) -> Result<Remotes, RemotesError> {
    let mut remotes = Remotes::default();
    remotes.apply_rf_status(&send(session, &api::rf_status())?);
    // a Hub without Bluetooth still has its RF remotes
    if let Ok(bt) = send(session, &api::bt_status()) {
        remotes.apply_bt_status(&bt);
    }
    Ok(remotes)
}

/// Unpairs `remote` (unchecking it).
pub fn unpair(session: &Session, remote: &Remote) -> Result<(), RemotesError> {
    send(session, &api::unpair(remote)).map(|_| ())
}

/// Starts the Hub's search for a PS3 remote held in pairing.
pub fn pair_ps3(session: &Session) -> Result<(), RemotesError> {
    send(session, &api::pair_ps3()).map(|_| ())
}
