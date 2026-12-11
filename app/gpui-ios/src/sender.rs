//! Sends key presses to the Hub one after another, on one thread, so a key's release never
//! overtakes its press, and reports failures back to the UI.

use std::sync::mpsc;
use std::thread;

use crate::hub::{Hub, HubError, KeyAction};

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
}

impl Sender {
    pub fn new(hub: Hub) -> (Sender, async_channel::Receiver<Failed>) {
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
        (Sender { tx }, fail_rx)
    }

    pub fn send(&self, device_id: &str, command: &str, action: KeyAction) {
        let _ = self.tx.send(Send {
            device_id: device_id.to_string(),
            command: command.to_string(),
            action,
        });
    }
}
