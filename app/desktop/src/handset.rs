//! Touchscreen software is installed independently of RF pairing and Hub discovery.
use super::*;
use hng_core::hub::remotes::Model;
use hng_core::remote::Handset;

pub enum Page {
    Connect,
    Checking,
    Ready(Handset),
    Installing(String),
    Done(Handset),
    Problem(String),
}

fn simulated_ultimate() -> Handset {
    Handset {
        model: "Ultimate".to_owned(),
        token: "0".repeat(64),
    }
}

impl Page {
    pub(super) fn demo(state: &str) -> Self {
        match state {
            "handset-checking" => Self::Checking,
            "handset-ready" => Self::Ready(simulated_ultimate()),
            "handset-installing" => Self::Installing(simulated_ultimate().model),
            "handset-done" => Self::Done(simulated_ultimate()),
            "handset-stock" => Self::Problem("stock".into()),
            "handset-owner" => Self::Problem("owner".into()),
            _ => Self::Connect,
        }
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
        "stock" => "This remote is in Logitech USB mode. This preview needs an owner-authorized USB network connection. First-time conversion is unavailable here.",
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
        "deploy" | "unconfirmed" | "interrupted" => "Installation could not be confirmed. Keep the remote powered, wait for it to start, then check the USB connection again.",
        _ => "Connect one touchscreen remote directly by USB data cable. A charging dock won’t connect it to Setup.",
    }
}

impl Setup {
    pub fn open_handset(&mut self, cx: &mut Context<Self>) {
        self.handset = Some(Page::Connect);
        cx.notify();
    }

    fn run_handset(&mut self, cx: &mut Context<Self>) {
        let (action, token, next) = match &self.handset {
            Some(Page::Ready(h)) => (
                "install",
                h.token.clone(),
                Page::Installing(h.model.clone()),
            ),
            Some(Page::Connect | Page::Problem(_)) => ("check", String::new(), Page::Checking),
            _ => return,
        };
        self.handset = Some(next);
        let preview = self.backend == Backend::Simulated;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if preview {
                        return Ok(simulated_ultimate());
                    }
                    let folder =
                        hng_core::hub::backup::harmony_folder().ok_or("bundle".to_owned())?;
                    run(&folder, action, &token)
                })
                .await;
            this.update(cx, |this, cx| {
                this.handset = Some(match result {
                    Ok(h) if action == "install" => Page::Done(h),
                    Ok(h) => Page::Ready(h),
                    Err(code) => Page::Problem(code),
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
                "Connect one charged remote directly to this computer with a USB data cable. This preview requires an existing owner key and USB network access.", "Check remote"),
            Page::Checking => ("Checking your remote".to_owned(),
                "Setup is checking the model, USB connection and available space.", "Checking…"),
            Page::Ready(_) => (format!("Harmony {model}"),
                "Setup will back up this remote on your computer, install the matching software and restart it. Keep it connected until verification finishes.", "Install on remote"),
            Page::Installing(_) => ("Installing remote software".to_owned(),
                "Backing up, installing and verifying. Leave Setup open, keep the cable connected and keep your computer awake.", "Installing…"),
            Page::Done(_) => (format!("Harmony {model} is ready"),
                "Setup verified both files and the running remote software. Pair the remote with your Hub and test its buttons.", "Done"),
            Page::Problem(code) => ("Check the remote".to_owned(),help(code),"Check again"),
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
                    &format!("Remote software  ·  {}", install::preview_version()),
                    busy,
                ))
                .when(matches!(page, Page::Connect), |v| {
                    v.child("Ultimate, Ultimate One, Ultimate Home, Touch, Elite, 950 and Pro 2400")
                }),
            footer(back, button),
        )
        .into_any_element()
    }
}
