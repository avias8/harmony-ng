//! Touchscreen software is installed independently of RF pairing and Hub discovery.
use super::*;
use hng_core::hub::remotes::Model;
use hng_core::remote::{Handset, State};

pub enum Page {
    Connect,
    Checking,
    Ready(Handset),
    Installing(String),
    Done(Handset),
    Problem(String, String),
}

fn next_action(state: State) -> Option<&'static str> {
    match state {
        State::Stock => Some("check"),
        State::FirstInstall => Some("first-install"),
        State::Update => Some("install"),
        _ => None,
    }
}

fn simulated(state: State) -> Handset {
    Handset {
        model: "Ultimate".to_owned(),
        token: "0".repeat(64),
        stock_version: (state == State::Stock).then(|| "4.15.330".into()),
        state,
    }
}

pub fn run(hub: &std::path::Path, action: &str, token: &str) -> Result<Handset, String> {
    let folder = hub.parent().ok_or("bundle")?;
    hng_core::remote::run(
        folder,
        install::preview_version(),
        option_env!("HNG_REMOTE_SHA256"),
        action,
        token,
    )
}

fn help(code: &str) -> &'static str {
    match code {
        "stock" => "The remote reconnected in Logitech USB mode. Check the USB connection again.",
        "stock_identity" => "Logitech USB mode detected. Setup couldn’t confirm the remote’s identity and firmware. Wake the remote and check again.",
        "driver" => "Windows needs a working USB Ethernet driver for this remote. Check the adapter in Device Manager.",
        "route" => "Another network is using the remote’s address. Disconnect the conflicting network and check again.",
        "owner" => "Use the computer with your remote’s owner key. Make sure the remote’s USB network connection is active.",
        "identity" | "unsupported" => "Setup could not verify a supported touchscreen remote. Check the model and connect just one handset.",
        "changed" => "The handset changed. Connect the original remote and check it again.",
        "preflight" => "The remote did not pass the readiness check. Check its storage and USB connection.",
        "space" => "Free at least 512 MB on this computer for the backup.",
        "backup" => "Setup couldn’t verify the backup. The software installation was stopped.",
        "bundle" => "The remote software is incomplete or doesn’t match this version. Extract a fresh Setup download.",
        "tools" => "OpenSSH Client is required. On Windows, enable it under Optional features.",
        "interrupted" => "Setup lost contact with the remote. Keep it powered, wait for it to start and check again.",
        "deploy" | "unconfirmed" => "Installation could not be confirmed. Keep the remote powered, wait for it to start, then check the USB connection again.",
        _ => "Connect one touchscreen remote directly by USB data cable. A charging dock won’t connect it to Setup.",
    }
}

impl Setup {
    pub fn open_handset(&mut self, cx: &mut Context<Self>) {
        self.handset = Some(Page::Connect);
        cx.notify();
    }

    pub fn handset_demo(&mut self, state: &str) {
        self.handset = Some(Page::Ready(simulated(match state {
            "handset-stock" => State::Stock,
            "handset-first-install" => State::FirstInstall,
            _ => State::Update,
        })));
    }

    fn run_handset(&mut self, cx: &mut Context<Self>) {
        let (action, token, next) = match &self.handset {
            Some(Page::Ready(h)) => {
                let Some(action) = next_action(h.state) else {
                    return;
                };
                let next = if action == "check" {
                    Page::Checking
                } else {
                    Page::Installing(h.model.clone())
                };
                (action, h.token.clone(), next)
            }
            Some(Page::Connect) => ("check", String::new(), Page::Checking),
            Some(Page::Problem(_, token)) => ("check", token.clone(), Page::Checking),
            _ => return,
        };
        let previous = token.clone();
        self.handset = Some(next);
        let preview = self.backend == Backend::Simulated;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if preview {
                        return Ok(simulated(if action != "check" {
                            State::Installed
                        } else if !token.is_empty() {
                            State::Stock
                        } else {
                            State::FirstInstall
                        }));
                    }
                    let folder =
                        hng_core::hub::backup::harmony_folder().ok_or("bundle".to_owned())?;
                    run(&folder, action, &token)
                })
                .await;
            this.update(cx, |this, cx| {
                this.handset = Some(match result {
                    Ok(h) if h.state == State::Installed => Page::Done(h),
                    Ok(h) => Page::Ready(h),
                    Err(code) => Page::Problem(code, previous),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn handset_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = self.handset.as_ref().expect("visible handset page");
        let busy = matches!(page, Page::Checking | Page::Installing(_));
        let done = matches!(page, Page::Done(_));
        let model = match page {
            Page::Ready(h) | Page::Done(h) => h.model.as_str(),
            Page::Installing(model) => model.as_str(),
            _ => "",
        };
        let drawing = match model {
            "Elite" => Model::Elite,
            "950" => Model::Harmony950,
            "Touch" => Model::Touch,
            "Ultimate One" => Model::UltimateOne,
            "Ultimate Home" => Model::UltimateHome,
            "Pro 2400" => Model::Pro2400,
            "" | "Ultimate" => Model::Ultimate,
            _ => Model::Unknown,
        };
        let (title, detail, label) = match page {
            Page::Connect => ("Set up a touchscreen remote".to_owned(),
                "Connect one charged remote directly with a USB data cable. Setup will check the model and whether it can install Harmony-NG. Leave the charging dock disconnected.", "Check remote"),
            Page::Checking => ("Checking your remote".to_owned(),
                "Setup is checking the model, USB connection and available space.", "Checking…"),
            Page::Ready(h) if h.state == State::Stock => (format!("Harmony {model} detected"),
                "This remote is in Logitech USB mode. Setup can read its details, but can’t switch it to authorized USB network access. No software has been installed.", "Check again"),
            Page::Ready(h) if h.state == State::FirstInstall => (format!("Install Harmony-NG on your {model}?"),
                "This replaces the Logitech interface on the remote. Setup will save and verify a backup on this computer before installing. Keep the remote plugged in until verification finishes.", "Back up and install"),
            Page::Ready(_) => (format!("Update your Harmony {model}?"),
                "Setup will back up this remote on your computer, install the matching software and restart it. Keep it connected until verification finishes.", "Install on remote"),
            Page::Installing(_) => ("Installing remote software".to_owned(),
                "Backing up, installing and verifying. Leave Setup open, keep the cable connected and keep your computer awake.", "Installing…"),
            Page::Done(_) => (format!("Harmony {model} is ready"),
                "Setup verified both files and the running remote software. Pair the remote with your Hub and test its buttons.", "Done"),
            Page::Problem(code, _) => ("Check the remote".to_owned(),help(code),"Check again"),
        };
        let back = (!busy && !done).then(|| {
            secondary_button("remote-usb-back", "Back", cx, |this, _, cx| {
                this.handset = None;
                cx.notify();
            })
            .into_any_element()
        });
        let button = primary_button("remote-usb-next", label, !busy, cx, move |this, _, cx| {
            if done {
                this.handset = None;
                cx.notify();
            } else {
                this.run_handset(cx);
            }
        });
        step_layout(
            self.narrow,
            remote_art::remote_image(
                drawing,
                (self.remotes.viewport_h - 170.0).clamp(300.0, 420.0),
                |_| false,
                0.0,
                false,
            ),
            title,
            detail,
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(status_chip(
                    theme::primary(),
                    &format!("Harmony-NG package  ·  {}", install::preview_version()),
                    busy,
                ))
                .when_some(match page {
                    Page::Ready(h) => h.stock_version.as_deref(),
                    _ => None,
                }, |v, version| v.child(notice_card(
                    theme::warning(), format!("Logitech firmware {version}"),
                    "Installation requires a USB network connection and the owner key for this remote. If you already have access, reconnect this same remote and check again. Otherwise, choose Back.",
                )))
                .when(matches!(page,Page::Ready(h) if h.state == State::FirstInstall), |v| v.child(
                    notice_card(theme::warning(), "Keep the USB cable connected",
                        "An interruption can leave the remote unable to start. This installation changes only the remote.")))
                .when(matches!(page, Page::Connect), |v| {
                    v.child("Ultimate, Ultimate One, Ultimate Home, Touch, Elite, 950 and Pro 2400")
                }),
            footer(back, button),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_can_only_recheck_and_install_requires_an_authorized_review() {
        assert_eq!(next_action(State::Stock), Some("check"));
        assert_eq!(next_action(State::FirstInstall), Some("first-install"));
        assert_eq!(next_action(State::Update), Some("install"));
        assert_eq!(next_action(State::Installed), None);
        assert_eq!(next_action(State::Bundle), None);
    }
}
