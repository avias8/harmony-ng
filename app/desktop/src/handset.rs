//! Touchscreen software is installed independently of RF pairing and Hub discovery.
use super::*;
use hng_core::hub::remotes::Model;
use hng_core::remote::{diagnose::Report, AddressCheck, Condition, Handset, State};

pub enum Page {
    Connect,
    Checking,
    Ready(Handset),
    #[cfg_attr(target_os = "android", allow(dead_code))] // No stock conversion on Android.
    Converting(String),
    Installing(String),
    /// The move to the Linux 6.18 system, then the install.
    MovingSystem(String),
    Done(Handset),
    Problem(String, String),
    /// The read-only diagnostic: `None` while it runs. The token is the last check's remote.
    Diagnostic(Option<Report>, String),
}

/// A note about the last check from Start or the current Hub review. Never reuse a handset token
/// when opening a fresh check, or infer readiness for other remotes.
#[derive(Default, Debug, PartialEq, Eq)]
pub enum Review {
    #[default]
    Unchecked,
    Stock(String),
    Pending(String),
    Existing(String),
    Verified(String),
    Unknown,
}

impl Review {
    fn record(&mut self, page: &Page) {
        *self = match page {
            Page::Ready(h) if h.state == State::Stock => Self::Stock(h.model.clone()),
            Page::Ready(h) if h.state == State::Update => Self::Existing(h.model.clone()),
            Page::Ready(h) => Self::Pending(h.model.clone()),
            Page::Done(h) => Self::Verified(h.model.clone()),
            Page::Problem(..) => Self::Unknown,
            _ => return,
        };
    }

    pub fn install_label(&self) -> &'static str {
        match self {
            Self::Stock(_) | Self::Pending(_) | Self::Unknown => "Back up Hub settings",
            _ => "Back up settings",
        }
    }

    pub fn card(&self) -> impl IntoElement {
        let (title, detail) = match self {
            Self::Unchecked if cfg!(target_os = "android") => ("Using a touchscreen remote?".to_owned(),
                "Check the remote over USB first. Setup only updates Harmony-NG touchscreens. Keep both on Logitech if you rely on a stock touchscreen."),
            Self::Unchecked if updates_only() => ("Do you rely on a touchscreen remote?".to_owned(),
                "Setup can only update touchscreens already on Harmony-NG. If yours still runs Logitech software, keep both the remote and Hub on Logitech."),
            Self::Unchecked => ("Does your remote have a touchscreen?".to_owned(),
                "Check it first. Touchscreens need a separate install. Conversion from Logitech software is unverified. Companion and Smart Control pair directly."),
            Self::Stock(model) => (format!("Your {model} still runs Logitech software"),
                "It won’t work with the converted Hub. If you rely on it, go back and keep Logitech for now. Only continue if you have another way to control the Hub."),
            Self::Pending(model) => (format!("Your {model} still needs software"),
                "Check the remote again and finish its separate installation before you switch the Hub if you rely on this remote."),
            Self::Existing(model) => (format!("Harmony-NG detected on your {model}"),
                "The update was skipped. Test this remote in Remotes after installing the Hub."),
            Self::Verified(model) => (format!("Harmony {model} installation verified"),
                "After the Hub restarts, open Remotes to test it. Check any other touchscreen remotes separately."),
            Self::Unknown => ("Remote compatibility unconfirmed".to_owned(),
                "Check the remote again before changing the Hub if you depend on it."),
        };
        notice_card(
            if matches!(self, Self::Verified(_)) {
                theme::live()
            } else {
                theme::warning()
            },
            title,
            detail,
        )
    }
}

pub(super) fn drawing(model: &str) -> Model {
    match model {
        "Elite" => Model::Elite,
        "950" => Model::Harmony950,
        "Touch" => Model::Touch,
        "Ultimate One" => Model::UltimateOne,
        "Ultimate Home" => Model::UltimateHome,
        "Pro 2400" => Model::Pro2400,
        "" | "Ultimate" => Model::Ultimate,
        _ => Model::Unknown,
    }
}

fn next_action(h: &Handset) -> Option<&'static str> {
    if h.needs_kernel6 && h.state == State::Update {
        return Some("kernel6");
    }
    match h.state {
        State::Stock => Some("check"),
        State::FirstInstall if updates_only() => Some("check"),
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
        condition: match state {
            State::Stock => Condition::Stock,
            State::FirstInstall => Condition::Converted,
            _ => Condition::Running,
        },
        address: AddressCheck::Free,
        needs_kernel6: false,
        state,
    }
}

pub(crate) fn updates_only() -> bool {
    cfg!(any(feature = "owner-setup", feature = "upgrade-only"))
        || option_env!("HNG_EXISTING_REMOTES_ONLY") == Some("1")
}

/// Runs a remote action. `key`: an owner key chosen for this remote, tried first.
#[cfg(not(target_os = "android"))]
pub fn run(
    hub: &std::path::Path,
    action: &str,
    token: &str,
    key: Option<&std::path::Path>,
) -> Result<Handset, String> {
    run_selected(hub, action, token, key, None)
}

#[cfg(not(target_os = "android"))]
fn run_selected(
    hub: &std::path::Path,
    action: &str,
    token: &str,
    key: Option<&std::path::Path>,
    image: Option<&hng_core::release::stable::Touchscreen>,
) -> Result<Handset, String> {
    if cfg!(feature = "existing-hub") {
        return Err("upgrade_only".to_owned());
    }
    if updates_only() && !matches!(action, "bundle" | "check" | "install" | "kernel6") {
        return Err("upgrade_only".to_owned());
    }
    let folder = hub.parent().ok_or("bundle")?;
    hng_core::remote::run_with_firmware(
        folder,
        install::remote_version(),
        Some(include_str!("../assets/remote-files.json")),
        action,
        token,
        key,
        image,
    )
}

#[cfg(not(target_os = "android"))]
fn diagnose(hub: &std::path::Path) -> Report {
    hng_core::remote::diagnose::run(
        hub.parent().unwrap_or(hub),
        install::remote_version(),
        Some(include_str!("../assets/remote-files.json")),
    )
}

fn simulated_report() -> Report {
    use hng_core::remote::diagnose::Row;
    let row = |label, value: &str, good| Row {
        label,
        value: value.into(),
        good,
    };
    Report {
        code: Some("not_installed"),
        condition: Condition::Converted,
        rows: vec![
            row("Remote on USB", "Connected, network mode", Some(true)),
            row("Network connection for the remote", "Present", Some(true)),
            row("Private address for the remote", "Set", Some(true)),
            row(
                "Other connection using the remote's address range",
                "None",
                Some(true),
            ),
            row("Owner connection", "Trusted", Some(true)),
            row("Model", "Ultimate", None),
            row(
                "Software",
                "Ready for Harmony-NG, not installed yet",
                Some(false),
            ),
            row("Free storage on the remote", "24576 KB", None),
            row("Verified backups of this remote here", "0", None),
            row(
                "USB connection during this check",
                "Stayed the same",
                Some(true),
            ),
        ],
    }
}

/// The heading over [`help`].
fn heading(code: &str) -> &'static str {
    match code {
        "signature" => "The remote release could not be verified",
        "stock" if updates_only() => "This remote still runs Logitech software",
        "conflict" | "route" => "Another network is using the remote’s address",
        "address" => "Give the remote’s USB connection an address",
        "converted_address" => "The remote switched over. One step left on this computer",
        "converted_waiting" => "The remote switched over and is still starting",
        "host_key" => "This isn’t the remote this computer knows",
        "unreachable" => "The remote didn’t answer",
        "not_installed" => "The remote is ready for Harmony-NG",
        "partial" => "Harmony-NG is only partly installed",
        "not_running" => "Harmony-NG is installed but not running",
        "model_missing" | "model_device" | "model_read" => "Setup couldn’t read the remote’s model",
        "unrecorded" => "Check this remote first",
        c if c.starts_with("kernel6") => "The move to the new system stopped",
        _ => "Check the remote",
    }
}

/// The manual address, for a remote whose stock USB network offers none.
#[cfg(windows)]
const ADDRESS_STEPS: [&str; 4] = [
    "Open Settings, then Network & internet, then Ethernet. Choose the remote’s connection. Its description is usually USB Ethernet/RNDIS Gadget.",
    "Next to IP assignment, choose Edit, then Manual. Turn on IPv4.",
    "Enter IP address 192.168.2.2 and subnet mask 255.255.255.0 (or subnet prefix length 24). Leave Gateway and DNS empty, then choose Save.",
    "Come back here and choose Check again.",
];
#[cfg(target_os = "linux")]
const ADDRESS_STEPS: [&str; 4] = [
    "Open Network settings and select the remote’s USB Ethernet connection. Leave your normal network unchanged.",
    "In IPv4 settings, choose Manual.",
    "Enter 192.168.2.2 with prefix 24 (255.255.255.0). Leave gateway and DNS empty. Apply the change.",
    "Reconnect the USB network connection, then choose Check again.",
];
#[cfg(not(any(windows, target_os = "linux")))]
const ADDRESS_STEPS: [&str; 4] = [
    "Open System Settings, then Network. Choose the remote’s connection, usually named RNDIS/Ethernet Gadget. If it’s off, turn it on.",
    "Choose Details, then TCP/IP. Set Configure IPv4 to Manually.",
    "Enter IP address 192.168.2.2 and subnet mask 255.255.255.0. Leave Router empty, then choose OK.",
    "Come back here and choose Check again.",
];

pub(crate) fn help(code: &str) -> &'static str {
    match code {
        "usb" if cfg!(target_os = "android") => "Connect one charged Harmony-NG touchscreen by USB data cable. Check that this Android device supports USB host mode and USB Ethernet.",
        "driver" | "tools" if cfg!(target_os = "android") => "Android needs to show the remote as a USB Ethernet connection. Reconnect it directly with a data cable. Some devices do not support this adapter.",
        "owner" if cfg!(target_os = "android") => "Setup needs the existing owner key for this remote. Import it from the Setup home screen, then check the USB connection again.",
        "space" if cfg!(target_os = "android") => "Free at least 512 MB of storage on this Android device for a verified backup.",
        "bundle" if cfg!(target_os = "android") => "The touchscreen files failed verification. Reinstall Harmony-NG from a verified APK.",
        "signature" => "The signed stable release or remote image failed verification. No update was started.",
        "newer" => "The remote is running newer software. Setup won’t downgrade it. Use a newer version of Setup.",
        "version" => "Setup couldn’t verify the installed version. No update was started.",
        "remote_space" => "The touchscreen has too little free storage for a safe update.",
        "staging" => "The transfer or file check failed before activation. Leave the remote powered and check its USB connection.",
        "preflight" if cfg!(target_os = "android") => "Setup couldn’t confirm a supported Harmony-NG installation. If an update was interrupted, keep the remote powered and retain your backup.",
        "stock" if updates_only() => "This preview only updates touchscreens already on Harmony-NG. If you rely on this remote, keep it and its Hub on Logitech software.",
        "multiple" => "Disconnect other touchscreen remotes or USB network gadgets. Setup needs one remote at a time.",
        "access" => "Close other Harmony tools. Check that the Harmony-NG USB rule is installed, reconnect the data cable and run Setup as your regular desktop user.",
        "network" => "The remote is already in USB network mode. Use Check remote in Setup to verify the connection and owner key.",
        "stock" => "The remote reconnected in Logitech USB mode. Check the USB connection again.",
        "stock_identity" => "Logitech USB mode detected. Setup couldn’t confirm the remote’s identity and firmware. Wake the remote and check again.",
        #[cfg(target_os = "macos")]
        "driver" => "Check for the remote’s USB Ethernet connection in System Settings → Network. Connect the remote directly with a USB data cable.",
        #[cfg(target_os = "linux")]
        "driver" => "Check the remote’s USB Ethernet connection and connect only the remote with a data cable.",
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        "driver" => "The remote is on USB, but Windows has no working network driver for it. Open Device Manager. The remote may be listed under Other devices, or under Ports (COM & LPT) as a USB Serial Device. Update its driver to USB Ethernet/RNDIS Gadget, then check again.",
        "conflict" | "route" => "Your Harmony remote uses a private USB network. Another connection on this computer is using the same address. Setup has paused to protect your remote and other devices. Turn off Wi-Fi, unplug Ethernet or disconnect the VPN that uses 192.168.2.x, then check again. Setup doesn’t need the internet for this remote. You can reconnect afterwards.",
        "address" => "The remote is connected by USB, but this computer has no address on its private network. Set one for this connection only. Your Wi-Fi and Ethernet stay as they are.",
        "converted_address" => "The remote restarted in USB network mode. It stays on the Harmony logo until Harmony-NG is installed. Don’t reset or convert it again. Set an address for this connection, then check again to continue.",
        "converted_waiting" => "The remote restarted in USB network mode but isn’t ready yet. It stays on the Harmony logo until Harmony-NG is installed. Leave it plugged in for a minute, then check again. Don’t reset or convert it again.",
        "host_key" => "The device on USB has a different identity key from the remote recorded at this address. Setup stopped before signing in and kept the record. Connect the original remote. If you own several, check that this is the right one.",
        "unreachable" if cfg!(target_os = "macos") => "The USB connection is ready, but the remote didn’t answer. Wait a minute for it to start. In System Settings → Privacy & Security → Local Network, check that Harmony-NG Setup is allowed. Then check again.",
        "unreachable" => "The USB connection is ready, but the remote didn’t answer. Wait a minute for it to start, then check again.",
        "not_installed" => "The earlier switch to USB access worked. The Logitech interface no longer starts, so the remote stays on the Harmony logo. Choose Check remote to continue with the installation.",
        "partial" => "An earlier installation stopped part way. Keep the remote plugged in and choose Check remote to review finishing it.",
        "not_running" => "The files are on the remote, but its interface isn’t running. Choose Check remote to review a repair.",
        "unrecorded" => "The remote is connected, but this computer has no identity record for it. Choose Check remote to confirm it. Nothing is installed by checking.",
        "owner" if cfg!(feature = "owner-setup") => "Use the computer with your remote’s existing owner key and trusted USB host record. Check the USB network connection and try again.",
        "owner" => "Use the computer with your remote’s owner key. Make sure the remote’s USB network connection is active.",
        "root" => "Setup couldn’t switch the remote to USB network access. Keep it plugged in, wait for it to restart, then check again.",
        "model_missing" | "model_device" | "model_read" => "The connection and your owner key work, but Setup couldn’t confirm which remote this is. No installation was started. Keep the remote as it is, then choose View connection details and share the result.",
        "identity" | "unsupported" => "Setup could not verify a supported touchscreen remote. Check the model and connect just one handset.",
        "changed" => "The handset changed. Connect the original remote and check it again.",
        "upgrade_only" => "This upgrade is for touchscreens already running Harmony-NG. Go back to continue without changing this remote.",
        "preflight" => "The remote did not pass the readiness check. Check its storage and USB connection.",
        "space" => "Free at least 512 MB on this computer for the backup.",
        "backup" => "Setup couldn’t verify the backup. The software installation was stopped.",
        "bundle" => "The remote software is incomplete or doesn’t match this version. Extract a fresh Setup download.",
        "tools" => "Check the remote’s USB connection and try again.",
        "interrupted" => "Setup lost contact with the remote. Keep it powered, wait for it to start and check again.",
        "kernel6" => "This remote needs the move to the new system first. Check it again and choose Back up and move.",
        "kernel6_first" => "This beta only moves remotes that already run Harmony-NG, and this one doesn’t yet. Nothing was changed. Install Harmony-NG on it with Setup 0.61.0 build 16, then check it here again.",
        "kernel6_bundle" | "kernel6_files" => "This Setup has no new system for touchscreen remotes. Use a Setup download that includes it.",
        "kernel6_runtime" => "The Harmony-NG software on the remote is too old for the move. Update it with an earlier Setup first, then check again.",
        "kernel6_key" => "The remote’s new system only accepts this computer’s newer owner key, and the remote doesn’t have it. Nothing was changed.",
        "kernel6_volume" | "kernel6_unknown" => "The remote’s storage or kernel isn’t what Setup expects. Nothing was changed.",
        "kernel6_image" => "The new system didn’t start on this remote, so it went back to its previous one. Keep the remote plugged in and check again.",
        "kernel6_fallback" => "Setup couldn’t keep the original system on the remote as a fallback, so it stopped before changing the system. Check again.",
        "kernel6_write" => "Writing the new system failed. Keep the remote plugged in and don’t restart it. Check again now to finish the move.",
        "kernel6_not_back" | "kernel6_timeout" => "The remote didn’t come back on its new system. Unplug and reconnect the USB cable, wait a minute, then check again. If it stays off the new system, it goes back to its original one at its next restart.",
        "kernel6_failed" => "A step of the move failed before the restart. Keep the remote plugged in and check again.",
        "deploy" | "unconfirmed" => "Installation could not be confirmed. Keep the remote powered, wait for it to start, then check the USB connection again.",
        _ => "Connect one touchscreen remote directly by USB data cable. A charging dock won’t connect it to Setup.",
    }
}

impl Setup {
    pub fn open_handset(&mut self, cx: &mut Context<Self>) {
        if cfg!(feature = "existing-hub") {
            return;
        }
        if let Some(g) = self.upgrade.as_mut() {
            g.attempted = true;
        }
        #[cfg(desktop_pick)]
        self.owner_pick.reset();
        self.handset_image = None;
        self.handset = Some(Page::Connect);
        cx.notify();
    }

    pub fn handset_demo(&mut self, state: &str) {
        if updates_only()
            && matches!(
                state,
                "handset-stock" | "handset-first-install" | "handset-ready"
            )
        {
            self.handset = Some(Page::Problem("stock".to_owned(), String::new()));
            return;
        }
        self.handset = Some(match state {
            "handset-connect" => Page::Connect,
            "handset-checking" => Page::Checking,
            "handset-installing" => Page::Installing(simulated(State::FirstInstall).model),
            "handset-done" => Page::Done(simulated(State::Installed)),
            "handset-owner" => Page::Problem("owner".into(), String::new()),
            "handset-stock" => Page::Ready(simulated(State::Stock)),
            "handset-conflict"
            | "handset-address"
            | "handset-converted_address"
            | "handset-host_key"
            | "handset-unreachable" => Page::Problem(
                state.trim_start_matches("handset-").to_owned(),
                String::new(),
            ),
            "handset-diagnostic" => Page::Diagnostic(Some(simulated_report()), String::new()),
            "handset-stock-busy" | "handset-stock-elsewhere" => Page::Ready(Handset {
                address: if state == "handset-stock-busy" {
                    AddressCheck::InUse
                } else {
                    AddressCheck::AnsweredElsewhere
                },
                ..simulated(State::Stock)
            }),
            "handset-kernel6" => Page::Ready(Handset {
                needs_kernel6: true,
                ..simulated(State::Update)
            }),
            "handset-partial" | "handset-not_running" => Page::Ready(Handset {
                condition: if state == "handset-partial" {
                    Condition::Partial
                } else {
                    Condition::NotRunning
                },
                ..simulated(State::Update)
            }),
            "handset-first-install" | "handset-ready" => {
                Page::Ready(simulated(State::FirstInstall))
            }
            _ => Page::Ready(simulated(State::Update)),
        });
    }

    fn run_handset(&mut self, cx: &mut Context<Self>) {
        let (action, token, next) = match &self.handset {
            Some(Page::Ready(h)) => {
                let Some(action) = next_action(h) else {
                    return;
                };
                let next = if action == "check" {
                    Page::Checking
                } else if action == "kernel6" {
                    Page::MovingSystem(h.model.clone())
                } else {
                    Page::Installing(h.model.clone())
                };
                (action, h.token.clone(), next)
            }
            Some(Page::Connect) => ("check", String::new(), Page::Checking),
            Some(Page::Problem(_, token) | Page::Diagnostic(Some(_), token)) => {
                ("check", token.clone(), Page::Checking)
            }
            _ => return,
        };
        let upgrading = updates_only() || self.upgrade.is_some();
        if upgrading && !matches!(action, "check" | "install" | "kernel6") {
            return;
        }
        if action == "check" {
            self.handset_image = None;
        }
        let selected = self.handset_image.clone();
        let previous = token.clone();
        self.handset = Some(next);
        let preview = self.backend == Backend::Simulated;
        #[cfg(desktop_pick)]
        let key = self.owner_pick.key.clone();
        #[cfg(all(not(desktop_pick), not(target_os = "android")))]
        let key: Option<std::path::PathBuf> = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (result, selected) = cx
                .background_executor()
                .spawn(async move {
                    if preview {
                        return (
                            Ok(simulated(if action != "check" {
                                State::Installed
                            } else if upgrading {
                                State::Update
                            } else if cfg!(target_os = "linux") || !token.is_empty() {
                                State::Stock
                            } else {
                                State::FirstInstall
                            })),
                            None,
                        );
                    }
                    #[cfg(target_os = "android")]
                    {
                        (hng_android_platform::handset::run(action, &token), selected)
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        let selected = if action == "check" {
                            use hng_core::release::stable::{Failure, Stable};
                            match Stable::latest().and_then(|s| {
                                if s.digest("bin/arm/remote_ui").is_none() {
                                    return Ok(None);
                                }
                                let ui = s.touchscreen()?;
                                if hng_core::hub::plugins::compare_versions(
                                    ui.version(),
                                    install::remote_version(),
                                )
                                .is_lt()
                                {
                                    return Ok(None);
                                }
                                Ok(Some(Arc::new(ui)))
                            }) {
                                Ok(image) => image,
                                Err(Failure::Offline) => None,
                                Err(Failure::Invalid) => {
                                    return (Err("signature".to_owned()), None)
                                }
                            }
                        } else {
                            selected
                        };
                        let result = hng_core::hub::backup::harmony_folder()
                            .ok_or("bundle".to_owned())
                            .and_then(|folder| {
                                run_selected(
                                    &folder,
                                    action,
                                    &token,
                                    key.as_deref(),
                                    selected.as_deref(),
                                )
                            });
                        (result, selected)
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                this.handset_image = selected;
                this.handset = Some(match result {
                    Ok(h) if h.state == State::Installed => {
                        if let Some(g) = this.upgrade.as_mut() {
                            let version = this
                                .handset_image
                                .as_ref()
                                .map_or(install::remote_version(), |image| image.version());
                            let label = format!("{} - {version}", h.model);
                            if !g.updated.contains(&label) {
                                g.updated.push(label);
                            }
                        }
                        Page::Done(h)
                    }
                    Ok(h) if upgrading && h.state != State::Update => {
                        Page::Problem("upgrade_only".to_owned(), h.token)
                    }
                    Ok(h) => Page::Ready(h),
                    Err(code) => Page::Problem(code, previous),
                });
                if this.flow.is_none() || this.flow == Some(Flow::Install) {
                    if let Some(page) = &this.handset {
                        this.remote_review.record(page);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Reads the connection and the remote without changing either. Never continues on its own.
    #[cfg(not(target_os = "android"))]
    fn diagnose_handset(&mut self, cx: &mut Context<Self>) {
        let token = match &self.handset {
            Some(Page::Problem(_, token) | Page::Diagnostic(Some(_), token)) => token.clone(),
            Some(Page::Connect) => String::new(),
            _ => return,
        };
        self.handset = Some(Page::Diagnostic(None, token));
        let preview = self.backend == Backend::Simulated;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move {
                    if preview {
                        return simulated_report();
                    }
                    hng_core::hub::backup::harmony_folder().map_or_else(
                        || Report {
                            code: Some("bundle"),
                            ..Report::default()
                        },
                        |folder| diagnose(&folder),
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(Page::Diagnostic(slot @ None, _)) = &mut this.handset {
                    *slot = Some(report);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The diagnostic's entry points, and the steps some problems need on this computer.
    fn handset_help(&self, page: &Page, cx: &mut Context<Self>) -> Option<AnyElement> {
        if cfg!(target_os = "android") {
            return None;
        }
        let mut body = div().flex().flex_col().gap_3();
        if let Page::Diagnostic(Some(report), _) = page {
            let mut rows = div().flex().flex_col().gap_1().text_size(px(13.0));
            for row in &report.rows {
                rows = rows.child(
                    div()
                        .flex()
                        .justify_between()
                        .gap_4()
                        .child(div().text_color(theme::text_variant()).child(row.label))
                        .child(
                            div()
                                .text_color(match row.good {
                                    Some(true) => theme::live(),
                                    Some(false) => theme::warning(),
                                    None => theme::text(),
                                })
                                .child(row.value.clone()),
                        ),
                );
            }
            let text = report.text(env!("CARGO_PKG_VERSION"));
            return Some(
                body.child(rows)
                    .child(div().flex().child(secondary_button(
                        "remote-copy-diagnostic",
                        "Copy diagnostic details",
                        cx,
                        move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                        },
                    )))
                    .into_any_element(),
            );
        }
        if cfg!(any(windows, target_os = "macos"))
            && matches!(page, Page::Problem(code, _) if code.ends_with("address"))
        {
            let mut steps = div()
                .flex()
                .flex_col()
                .gap_2()
                .text_size(px(13.0))
                .line_height(px(20.0));
            for (n, step) in ADDRESS_STEPS.iter().enumerate() {
                steps = steps.child(format!("{}. {step}", n + 1));
            }
            body = body.child(steps).child(div().flex().child(secondary_button(
                "remote-network-settings",
                "Open Network settings",
                cx,
                |_, _, cx| {
                    cx.open_url(if cfg!(windows) {
                        "ms-settings:network-ethernet"
                    } else {
                        "x-apple.systempreferences:com.apple.Network-Settings.extension"
                    })
                },
            )));
        }
        #[cfg(not(target_os = "android"))]
        if matches!(page, Page::Connect | Page::Problem(..)) && !cfg!(feature = "existing-hub") {
            body = body.child(div().flex().child(secondary_button(
                "remote-diagnostic",
                "View connection details",
                cx,
                |this, _, cx| this.diagnose_handset(cx),
            )));
            return Some(body.into_any_element());
        }
        None
    }

    /// Convert a factory-stock remote to owner-authorized USB network access. Runs only from a
    /// Stock page the owner has just confirmed, and never installs or backs up: on success the
    /// remote re-identifies as the same unit in first-install state and the normal install path
    /// (with its mandatory, verified backup) takes over.
    #[cfg(not(target_os = "android"))]
    fn root_handset(&mut self, cx: &mut Context<Self>) {
        if updates_only() {
            return;
        }
        let Some(Page::Ready(h)) = &self.handset else {
            return;
        };
        if h.state != State::Stock {
            return;
        }
        let (model, token) = (h.model.clone(), h.token.clone());
        let previous = token.clone();
        self.handset = Some(Page::Converting(model));
        let preview = self.backend == Backend::Simulated;
        #[cfg(desktop_pick)]
        let key = self.owner_pick.key.clone();
        #[cfg(not(desktop_pick))]
        let key: Option<std::path::PathBuf> = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if preview {
                        return Ok(simulated(State::FirstInstall));
                    }
                    let folder =
                        hng_core::hub::backup::harmony_folder().ok_or("bundle".to_owned())?;
                    run(&folder, "root", &token, key.as_deref())
                })
                .await;
            this.update(cx, |this, cx| {
                this.handset = Some(match result {
                    Ok(h) => Page::Ready(h),
                    Err(code) => Page::Problem(code, previous),
                });
                if this.flow.is_none() || this.flow == Some(Flow::Install) {
                    if let Some(page) = &this.handset {
                        this.remote_review.record(page);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Choosing the owner key, where a key matters: before the check, before a conversion
    /// (which opens the remote for that key), and when the remote refused the key.
    fn handset_key_row(&self, page: &Page, cx: &mut Context<Self>) -> Option<AnyElement> {
        #[cfg(desktop_pick)]
        {
            let shown = match page {
                Page::Connect => true,
                Page::Ready(h) => h.state == State::Stock && !updates_only(),
                Page::Problem(code, _) => matches!(code.as_str(), "owner" | "unrecorded"),
                Page::Diagnostic(Some(report), _) => report.code == Some("owner"),
                _ => false,
            };
            shown.then(|| self.owner_pick_row(crate::owner_pick::PickFor::Remote, cx))
        }
        #[cfg(not(desktop_pick))]
        {
            let _ = (page, cx);
            None
        }
    }

    pub fn handset_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = self.handset.as_ref().expect("visible handset page");
        let busy = matches!(
            page,
            Page::Checking
                | Page::Converting(_)
                | Page::Installing(_)
                | Page::MovingSystem(_)
                | Page::Diagnostic(None, _)
        );
        let done = matches!(page, Page::Done(_));
        let model = match page {
            Page::Ready(h) | Page::Done(h) => h.model.as_str(),
            Page::Converting(model) | Page::Installing(model) | Page::MovingSystem(model) => {
                model.as_str()
            }
            _ => "",
        };
        let drawing = drawing(model);
        let review = self.flow == Some(Flow::Install);
        let standalone = self.flow.is_none();
        let stock = !updates_only() && matches!(page, Page::Ready(h) if h.state == State::Stock);
        // A conversion would put the remote on an address this computer uses for something else.
        let waiting = stock && matches!(page, Page::Ready(h) if h.address == AddressCheck::InUse);
        let paused = waiting || matches!(page, Page::Problem(code, _) if code == "conflict");
        let return_label = if review { "Back to Hub" } else { "Back" };
        let (title, detail, label) = match page {
            Page::Connect if cfg!(target_os = "android") => ("Update your touchscreen".to_owned(),
                "Connect one charged Harmony-NG touchscreen by USB data cable. Use USB Ethernet and the remote’s existing owner key. Check remote saves the remote’s verified identity on this device on first use.", "Check remote"),
            Page::Connect if self.upgrade.is_some() || updates_only() => ("Update your touchscreen remote".to_owned(),
                "Connect one charged Harmony-NG remote directly to your computer with a USB data cable. Use its USB network connection and the computer with its owner key and trusted host record. Checking won’t change it.", "Check remote"),
            Page::Connect if review => ("Check your touchscreen remote".to_owned(),
                "Keep the Hub plugged in. Use a second USB data cable to connect one charged remote directly to this computer. Checking won’t install anything.", "Check remote"),
            Page::Connect => ("Set up a touchscreen remote".to_owned(),
                "Connect one charged remote directly with a USB data cable. Setup will check the model and whether it can install Harmony-NG. Leave the charging dock disconnected.", "Check remote"),
            Page::Checking => ("Checking your remote".to_owned(),
                "Setup is checking the model, USB connection and available space.", "Checking…"),
            Page::Ready(h) if updates_only() && h.state != State::Update => ("This remote needs Harmony-NG first".to_owned(),help("upgrade_only"),"Check again"),
            Page::Ready(_) if waiting => (heading("conflict").to_owned(),help("conflict"),"Check again"),
            Page::Ready(h) if !updates_only() && h.state == State::Stock => (format!("Convert your Harmony {model}?"),
                "This remote is in Logitech USB mode. To install Harmony-NG, Setup first switches it to owner-authorized USB network access. This changes the remote’s software and restarts it. No backup is taken by this step — the install afterwards saves and verifies one before it replaces the interface.", "Convert and continue"),
            Page::Converting(_) => ("Switching the remote to USB network access".to_owned(),
                "Converting the remote and waiting for it to restart once. Leave Setup open, keep the cable connected and keep your computer awake.", "Converting…"),
            Page::Ready(h) if !updates_only() && h.state == State::FirstInstall => (format!("Install Harmony-NG on your {model}?"),
                "The remote is open for its owner and no longer starts the Logitech interface, so it stays on the Harmony logo until this step finishes. Setup will save and verify a backup on this computer before installing. Keep the remote plugged in until verification finishes.", "Back up and install"),
            Page::Ready(h) if h.needs_kernel6 => (format!("Move your {model} to the new system?"),
                "This software runs on the remote’s new Linux 6.18 system, and the remote still runs its original one. Setup backs up the whole remote on this computer, keeps the original system on it as a fallback, installs the new system and restarts the remote, then installs the software. It takes a few minutes.", "Back up and move"),
            Page::Ready(h) if h.condition == Condition::Partial => (format!("Finish installing Harmony-NG on your {model}?"),
                "An earlier installation stopped part way. Setup will save and verify a new backup, then install the complete software and restart the remote. Nothing changes until you continue.", "Back up and finish"),
            Page::Ready(h) if h.condition == Condition::NotRunning => (format!("Repair Harmony-NG on your {model}?"),
                "Harmony-NG is on the remote, but its interface isn’t running. Setup will save and verify a backup, install the software again and restart the remote. Nothing changes until you continue.", "Back up and repair"),
            Page::Ready(_) if cfg!(target_os = "android") => (format!("Update your Harmony {model}?"),
                "Setup will verify a private backup on this device, install the matching software and restart the remote. Leave it connected until verification finishes.", "Back up and update"),
            Page::Ready(_) if self.upgrade.is_some() || updates_only() => (format!("Update your Harmony {model}?"),
                "Install the matching avias8 software. Setup saves and verifies a backup first, then restarts the remote and checks both files. Keep the USB cable connected.", "Back up and update"),
            Page::Ready(_) => (format!("Update your Harmony {model}?"),
                "Setup will back up this remote on your computer, install the matching software and restart it. Keep it connected until verification finishes.", "Install on remote"),
            Page::MovingSystem(_) => ("Moving the remote to its new system".to_owned(),
                "Backing up the whole remote, installing the new system, restarting the remote and installing its software. This takes a few minutes. Keep the cable connected, don’t press the remote’s buttons and keep your computer awake.", "Moving…"),
            Page::Installing(_) if cfg!(target_os = "android") => ("Installing remote software".to_owned(),
                "Backing up, installing and verifying. Keep Setup open and the remote connected until this finishes.", "Installing…"),
            Page::Installing(_) => ("Installing remote software".to_owned(),
                "Backing up, installing and verifying. Leave Setup open, keep the cable connected and keep your computer awake.", "Installing…"),
            Page::Done(_) if self.upgrade.is_some() => (format!("Harmony {model} updated"),
                "Setup verified the avias8 software. Disconnect the remote and press a button on the next screen. If it works, you can keep the existing pairing.", "Test buttons"),
            Page::Done(_) if review => (format!("Harmony {model} installed"),
                "Setup verified the remote software. You can now disconnect the remote. Keep the Hub connected and review its installation.", "Review Hub install"),
            Page::Done(_) => (format!("Harmony {model} is ready"),
                "Setup verified the remote software. Press a button on the Remotes screen to test it. Choose Pair remote only if it isn’t already paired.", if standalone {"Choose a Hub"} else {"Test buttons"}),
            Page::Problem(code, _) => (heading(code).to_owned(),help(code),"Check again"),
            Page::Diagnostic(None, _) => ("Reading connection details".to_owned(),
                "Setup is looking at the USB connection and the remote. This changes nothing.", "Checking…"),
            Page::Diagnostic(Some(report), _) => match report.code {
                Some(code) => (heading(code).to_owned(),help(code),"Check remote"),
                None if report.condition == Condition::Stock => ("The remote runs Logitech software".to_owned(),
                    "The USB connection works. Nothing was changed.", "Check remote"),
                None => ("No problem found".to_owned(),
                    "The remote answers over its own USB connection and Harmony-NG is running. Nothing was changed.", "Check remote"),
            },
        };
        let back = (!busy && (!done || standalone)).then(|| {
            let label = if paused {
                "Stop here"
            } else if stock {
                "Cancel"
            } else if done {
                "Finish later"
            } else {
                return_label
            };
            secondary_button("remote-usb-back", label, cx, move |this, _, cx| {
                this.handset = None;
                cx.notify();
            })
            .into_any_element()
        });
        let button = primary_button(
            "remote-usb-next",
            label,
            !busy,
            cx,
            move |this, window, cx| {
                if done {
                    this.handset = None;
                    if this.upgrade.is_some() && this.flow == Some(Flow::Update) {
                        this.guide_open_remotes(cx);
                    } else if standalone {
                        this.begin(Flow::Remotes, window, cx);
                    }
                    cx.notify();
                } else if stock && !waiting {
                    #[cfg(not(target_os = "android"))]
                    this.root_handset(cx);
                } else {
                    this.run_handset(cx);
                }
            },
        );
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
                    &match self.handset_image.as_ref() {
                        Some(image) => format!("Signed stable  -  {}",image.version()),
                        None => format!("Included remote software  -  {}",install::remote_version()),
                    },
                    busy,
                ))
                .when_some(match page {
                    Page::Ready(h) => h.stock_version.as_deref(),
                    _ => None,
                }, |v, version| v.child(notice_card(
                    theme::warning(), format!("Logitech firmware {version}"),
                    "Conversion from stock firmware is unverified. Setup won’t update older Logitech firmware first. If you depend on this remote, cancel and keep it and the Hub on Logitech software.",
                )))
                .when(stock && matches!(page, Page::Ready(h) if h.address == AddressCheck::AnsweredElsewhere), |v| v.child(
                    notice_card(theme::primary(), "Another device answers at 192.168.2.1",
                        "It may be your modem or router. Setup will only use the remote’s own USB connection, so you can continue. That device may be out of reach from this computer while the remote is plugged in.")))
                .when(stock && !waiting, |v| v.child(
                    notice_card(theme::warning(), "This change happens before backup",
                        "Keep the cable connected. An interruption can leave the remote unable to start. The next step saves and verifies a backup before replacing the interface.")))
                .children(self.handset_help(page, cx))
                .when(matches!(page, Page::Ready(h) if h.needs_kernel6), |v| v.child(
                    notice_card(theme::warning(), "Keep the remote on USB until it’s back",
                        "The remote restarts on the new system part way through. Don’t unplug it or press its buttons until Setup says it’s done. If the new system doesn’t start, the remote goes back to its original one at its next restart.")))
                .children(self.handset_key_row(page, cx))
                .when(matches!(page,Page::Ready(h) if h.state == State::FirstInstall), |v| v.child(
                    notice_card(theme::warning(), "Keep the USB cable connected",
                        "An interruption can leave the remote unable to start. This installation changes only the remote.")))
                .when(matches!(page, Page::Connect), |v| {
                    v.child("Ultimate, Ultimate One, Ultimate Home, Touch, Elite, 950 and Pro 2400")
                })
                .when(matches!(page, Page::Connect) && standalone, |v| {
                    v.child(notice_card(theme::primary(), "Companion or Smart Control?",
                        "These remotes pair directly with a Harmony-NG Hub. Skip USB and choose Pair remote on the Remotes screen."))
                    .child(div().flex().child(secondary_button("radio-only","Choose a Hub",cx,|this,window,cx|{
                        this.handset = None;
                        this.begin(Flow::Remotes,window,cx);
                    })))
                })
                .when(done && self.backend != Backend::Simulated, |v| {
                    v.child(notice_card(theme::live(),if cfg!(target_os = "android") { "Running software verified" } else { "Backup saved on this computer" },
                        if cfg!(target_os = "android") {"A matching installation needs no changes. Backups from updates are private to this app and are removed if you uninstall it."}
                        else if cfg!(windows) {r"Keep the folder %LOCALAPPDATA%\Harmony-NG\Backups\Remotes private."}
                        else if cfg!(target_os = "linux") {"Keep the remotes folder in your private Harmony-NG backups. The default is ~/.local/state/harmony-ng/backups/remotes."}
                        else {"Keep the folder ~/Library/Application Support/Harmony-NG/Backups/Remotes private."}))
                }),
            footer(back, button),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(feature = "owner-setup", feature = "upgrade-only"))]
    #[test]
    fn public_setup_rejects_non_update_actions_before_starting_a_helper() {
        assert!(updates_only());
        assert!(help("stock").contains("Logitech software"));
        for action in [
            "root",
            "first_install",
            "first-install",
            "convert",
            "unknown",
        ] {
            assert!(
                matches!(run(std::path::Path::new(""), action, "x", None), Err(e) if e == "upgrade_only")
            );
        }
    }

    #[test]
    fn every_remote_code_has_its_own_words() {
        for code in [
            "conflict",
            "address",
            "converted_address",
            "converted_waiting",
            "host_key",
            "unreachable",
            "not_installed",
            "partial",
            "not_running",
            "unrecorded",
            "model_missing",
            "model_device",
            "model_read",
        ] {
            assert_ne!(help(code), help("unlisted"), "{code}");
            assert_ne!(heading(code), heading("unlisted"), "{code}");
        }
        // Someone whose remote is stuck on its logo must not be told to start over.
        for code in ["converted_address", "converted_waiting"] {
            assert!(help(code).contains("Don’t reset or convert it again"));
        }
    }

    #[test]
    fn hub_and_remote_versions_are_separate() {
        let pins: std::collections::BTreeMap<String, String> =
            serde_json::from_str(include_str!("../assets/remote-files.json")).unwrap();
        let digest = |version: &str| {
            hng_core::remote::identity::sha256_hex(format!("{version}\n").as_bytes())
        };
        // The pinned VERSION file is the label's only source of truth.
        assert!(
            pins["VERSION"] == digest(install::remote_version())
                || pins["VERSION"]
                    == hng_core::remote::identity::sha256_hex(install::remote_version().as_bytes())
        );
    }

    #[test]
    fn hub_review_distinguishes_a_check_from_a_verified_install() {
        let mut review = Review::default();
        assert_eq!(review.install_label(), "Back up settings");
        review.record(&Page::Ready(simulated(State::Stock)));
        review.record(&Page::Connect);
        assert!(matches!(review, Review::Stock(_)));
        assert_eq!(review.install_label(), "Back up Hub settings");
        review.record(&Page::Ready(simulated(State::FirstInstall)));
        assert_eq!(review.install_label(), "Back up Hub settings");
        review.record(&Page::Problem("changed".into(), String::new()));
        assert_eq!(review.install_label(), "Back up Hub settings");
        review.record(&Page::Ready(simulated(State::Update)));
        assert!(matches!(review, Review::Existing(_)));
        review.record(&Page::Done(simulated(State::Installed)));
        assert!(matches!(review, Review::Verified(_)));
        assert_eq!(review.install_label(), "Back up settings");
    }

    #[test]
    fn stock_can_only_recheck_and_install_requires_an_authorized_review() {
        assert_eq!(next_action(&simulated(State::Stock)), Some("check"));
        let first = if updates_only() {
            "check"
        } else {
            "first-install"
        };
        assert_eq!(next_action(&simulated(State::FirstInstall)), Some(first));
        assert_eq!(next_action(&simulated(State::Update)), Some("install"));
        assert_eq!(next_action(&simulated(State::Installed)), None);
        assert_eq!(next_action(&simulated(State::Bundle)), None);
    }

    #[test]
    fn a_remote_on_the_stock_kernel_is_moved_to_6_18_not_installed() {
        let h = Handset {
            needs_kernel6: true,
            ..simulated(State::Update)
        };
        assert_eq!(next_action(&h), Some("kernel6"));
        for code in [
            "kernel6",
            "kernel6_first",
            "kernel6_files",
            "kernel6_runtime",
            "kernel6_key",
            "kernel6_image",
            "kernel6_fallback",
            "kernel6_write",
            "kernel6_timeout",
            "kernel6_failed",
        ] {
            assert_ne!(help(code), help("unlisted"), "{code}");
        }
        assert!(help("kernel6_write").contains("don’t restart it"));
    }
}
