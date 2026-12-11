//! Sends key presses to the Hub in order, so a key's release never overtakes its press, and
//! reports failures back to the UI.
//!
//! While the live connection is up a key goes out on it (`send_command`, docs/API.md 10.3) without
//! waiting for an answer: no request to set up, and a swipe's keys never queue behind each
//! other's round trips. The Hub's refusals come back on it as events. While it is down, keys go
//! as requests (`POST /api/ir-send`), one after another on a thread of their own.

use std::sync::mpsc;
use std::thread;

use serde_json::json;

use crate::hub::{Hub, HubError, KeyAction};
use crate::live::Outbox;

pub struct Send {
    pub device_id: String,
    pub command: String,
    pub action: KeyAction,
}

#[derive(Debug, Clone)]
pub struct Failed {
    pub device_id: String,
    pub command: String,
    pub action: KeyAction,
    pub error: HubError,
}

pub struct Sender {
    tx: mpsc::Sender<Send>,
    live: Option<Outbox>,
}

impl Sender {
    pub fn new(hub: Hub, live: Option<Outbox>) -> (Sender, async_channel::Receiver<Failed>) {
        let (tx, rx) = mpsc::channel::<Send>();
        let (fail_tx, fail_rx) = async_channel::unbounded();
        thread::Builder::new()
            .name("hub-keys".into())
            .spawn(move || {
                for send in rx {
                    if let Err(error) = hub.send(&send.device_id, &send.command, send.action) {
                        // A failed hold is followed by a release anyway; one report is enough.
                        if send.action == KeyAction::Hold {
                            continue;
                        }
                        let failed = Failed {
                            device_id: send.device_id,
                            command: send.command,
                            action: send.action,
                            error,
                        };
                        if fail_tx.send_blocking(failed).is_err() {
                            return;
                        }
                    }
                }
            })
            .expect("thread");
        (Sender { tx, live }, fail_rx)
    }

    pub fn send(&self, device_id: &str, command: &str, action: KeyAction) {
        if let Some(live) = self.live.as_ref().filter(|l| l.is_up()) {
            let mut msg = json!({
                "action": "send_command",
                "deviceId": device_id,
                "command": command,
                "live": true,
            });
            if let Some(a) = action.name() {
                msg["cmdAction"] = json!(a);
            }
            if live.send(msg).is_ok() {
                return;
            }
        }
        let _ = self.tx.send(Send {
            device_id: device_id.to_string(),
            command: command.to_string(),
            action,
        });
    }
}
