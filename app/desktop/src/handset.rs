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

const MOVE_STEPS: [&str; 6] = [
    "Verify remote & owner key",
    "Back up settings & flash volumes",
    "Keep a copy of the original kernel",
    "Switch to Linux 6.18 & restart",
    "Install Harmony-NG software",
    "Verify running screen",
];

/// Live progress and last verified milestone shown during a Linux 6.18 move/install.
#[derive(Debug, Default, Clone)]
pub struct ProgressState {
    pub step_index: usize,
    pub active: String,
    pub last_verified: Option<String>,
    /// The settings archive ran. The core skips it on a remote that already has Harmony-NG.
    settings_saved: bool,
    /// The stock-kernel tools went on. A remote on Linux 6.18 needs none.
    tools_staged: bool,
    /// What the core skipped or found unusual, for the screens during and after the move.
    notes: Vec<String>,
}

#[cfg(any(not(target_os = "android"), test))]
impl ProgressState {
    /// Takes over a stage of the move. A milestone names only what the core has checked by then.
    fn record(&mut self, stage: &hng_core::remote::Kernel6Stage) {
        use hng_core::remote::{system::Stage as Sys, Kernel6Stage as K6};
        if let K6::System(Sys::Note(text)) = stage {
            self.notes.push(text.clone());
            return;
        }
        let (step_index, active, verified) = describe_kernel6_stage(stage);
        self.step_index = step_index;
        self.active = active;
        self.settings_saved |= matches!(stage, K6::BackingUpFiles);
        self.tools_staged |= matches!(stage, K6::Preparing);
        let verified = match stage {
            K6::Preparing if !self.settings_saved => Some("Identity and owner access verified"),
            K6::System(Sys::Checking) if !self.tools_staged => {
                Some("Identity and owner access verified")
            }
            _ => verified,
        };
        if let Some(done) = verified {
            self.last_verified = Some(done.to_owned());
        }
    }
}

/// Preserved device evidence from the last check or interrupted remote operation.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LastEvidence {
    pub model: Option<String>,
    pub current_version: Option<String>,
    pub kernel: Option<String>,
    pub backup_dir: Option<String>,
    pub last_verified: Option<String>,
    pub failed_step: Option<usize>,
}

impl LastEvidence {
    fn from_handset(h: &Handset, last_verified: Option<String>) -> Self {
        Self {
            model: (!h.model.is_empty()).then(|| h.model.clone()),
            current_version: h.current_version.clone().or_else(|| {
                h.stock_version
                    .as_ref()
                    .map(|v| format!("Logitech {v}"))
            }),
            kernel: h.kernel.clone(),
            backup_dir: h.backup_dir.clone(),
            last_verified,
            failed_step: None,
        }
    }

    fn has_any(&self) -> bool {
        self.model.is_some()
            || self.current_version.is_some()
            || self.kernel.is_some()
            || self.backup_dir.is_some()
            || self.last_verified.is_some()
            || self.failed_step.is_some()
    }
}

#[cfg(any(not(target_os = "android"), test))]
fn describe_kernel6_stage(
    stage: &hng_core::remote::Kernel6Stage,
) -> (usize, String, Option<&'static str>) {
    use hng_core::remote::{system::Stage as Sys, Kernel6Stage as K6};
    match stage {
        K6::Checking => (0, "Checking remote identity and owner key…".into(), None),
        K6::BackingUpFiles => (
            1,
            "Backing up original remote settings files…".into(),
            Some("Identity and owner access verified"),
        ),
        K6::Preparing => (
            1,
            "Staging stock-kernel support tools…".into(),
            Some("Original settings backup verified"),
        ),
        K6::System(Sys::Checking) => (
            1,
            "Checking storage, kernel and fallback slot…".into(),
            Some("Stock support tools staged"),
        ),
        K6::System(Sys::BackingUp { volume, bytes }) => (
            1,
            format!(
                "Volume {volume} · {:.1} MB (~15–20 min total)",
                *bytes as f64 / 1_048_576.0
            ),
            Some("Pre-move checks passed"),
        ),
        K6::System(Sys::KeepingStockKernel) => (
            2,
            "Keeping a copy of the original kernel…".into(),
            // only this one: a mounted volume that could not be read does not stop the core
            Some("Backup of the original kernel verified"),
        ),
        K6::System(Sys::Sending { what, sent, total }) => {
            let pct = sent.saturating_mul(100) / (*total).max(1);
            (
                3,
                format!("Copying {what} ({pct}%)…"),
                // not that the fallback slot is written: some remotes have none
                None,
            )
        }
        K6::System(Sys::WritingKernel) => (
            3,
            "Writing Linux 6.18 kernel — keep cable connected".into(),
            Some("System files copied"),
        ),
        K6::System(Sys::Restarting) => (
            3,
            "Restarting remote into Linux 6.18…".into(),
            Some("Linux 6.18 kernel written and verified"),
        ),
        K6::System(Sys::Waiting) => (
            3,
            "Waiting for remote on Linux 6.18…".into(),
            Some("Linux 6.18 kernel written and verified"),
        ),
        K6::System(Sys::Note(text)) => (1, text.clone(), None),
        K6::Deploying => (
            4,
            "Installing Harmony-NG software…".into(),
            Some("Linux 6.18 booted and confirmed"),
        ),
        K6::WaitingForUi => (
            5,
            "Verifying running screen…".into(),
            Some("Harmony-NG files deployed"),
        ),
    }
}

/// The core's notes as sentences.
fn notes_text(notes: Vec<String>) -> String {
    notes
        .iter()
        .map(|note| {
            let mut chars = note.chars();
            let first = chars.next().map(|c| c.to_uppercase().to_string());
            format!("{}{}.", first.unwrap_or_default(), chars.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn move_checklist(active_step: usize, detail: Option<&str>, failed: bool) -> impl IntoElement {
    let mut list = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(px(10.0))
        .bg(theme::card())
        .border_1()
        .border_color(theme::divider());
    for (idx, title) in MOVE_STEPS.iter().enumerate() {
        let is_done = idx < active_step;
        let is_current = idx == active_step;
        let base_mark = div()
            .flex_none()
            .size(px(22.0))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.0))
            .font_weight(FontWeight::BOLD);
        let (mark, title_color, sub): (AnyElement, Rgba, Option<(String, Rgba)>) = if is_done {
            (
                base_mark
                    .bg(theme::live())
                    .text_color(theme::on_primary())
                    .child("✓")
                    .into_any_element(),
                theme::text(),
                None,
            )
        } else if is_current && failed {
            (
                base_mark
                    .bg(theme::error())
                    .text_color(theme::on_primary())
                    .child("!")
                    .into_any_element(),
                theme::text(),
                Some(("Stopped at this step".to_owned(), theme::warning())),
            )
        } else if is_current {
            (
                base_mark
                    .bg(theme::primary())
                    .text_color(theme::on_primary())
                    .child((idx + 1).to_string())
                    .with_animation(
                        ("handset-step", idx),
                        Animation::new(Duration::from_millis(1200))
                            .repeat()
                            .with_easing(ease_in_out),
                        |mark, delta| mark.opacity(0.45 + 0.55 * (1.0 - (2.0 * delta - 1.0).abs())),
                    )
                    .into_any_element(),
                theme::text(),
                detail.map(|text| (text.to_owned(), theme::text_variant())),
            )
        } else {
            (
                base_mark
                    .border_1()
                    .border_color(theme::border_subtle())
                    .bg(theme::surface_elevated())
                    .text_color(theme::text_variant())
                    .child((idx + 1).to_string())
                    .into_any_element(),
                theme::text_variant(),
                None,
            )
        };
        let mut text_col = div().flex().flex_col().min_w_0().child(
            div()
                .text_size(px(13.0))
                .font_weight(if is_current {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(title_color)
                .child(*title),
        );
        if let Some((line, color)) = sub {
            text_col = text_col.child(div().text_size(px(12.0)).text_color(color).child(line));
        }
        list = list.child(div().flex().items_start().gap_3().child(mark).child(text_col));
    }
    list
}

fn stock_journey_banner(step_one_done: bool, step_one_active: bool) -> impl IntoElement {
    let pill = |text: &'static str, bg: Rgba, border: Rgba, fg: Rgba| {
        div()
            .px_3()
            .py_1()
            .rounded_full()
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .child(text)
    };
    let (p1_label, p1_bg, p1_border, p1_fg) = if step_one_done {
        (
            "✓ 1. Convert USB mode",
            theme::live_container(),
            theme::live(),
            theme::text(),
        )
    } else if step_one_active {
        (
            "1. Convert USB mode",
            theme::primary_container(),
            theme::primary(),
            theme::on_primary_container(),
        )
    } else {
        (
            "1. Convert USB mode",
            theme::surface_elevated(),
            theme::border_subtle(),
            theme::text_variant(),
        )
    };
    let (p2_bg, p2_border, p2_fg) = if step_one_done {
        (
            theme::primary_container(),
            theme::primary(),
            theme::on_primary_container(),
        )
    } else {
        (
            theme::surface_elevated(),
            theme::border_subtle(),
            theme::text_variant(),
        )
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(pill(p1_label, p1_bg, p1_border, p1_fg))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme::text_variant())
                .child("→"),
        )
        .child(pill(
            "2. Back up, move to 6.18 & install",
            p2_bg,
            p2_border,
            p2_fg,
        ))
}

fn normalize_remote_version(v: &str) -> &str {
    let trimmed = v.trim();
    trimmed.strip_prefix('v').unwrap_or(trimmed)
}

fn is_handset_up_to_date(h: &Handset, target_version: &str) -> bool {
    !h.needs_kernel6
        && h.state == State::Update
        && h.condition == Condition::Running
        && h.current_version
            .as_deref()
            .is_some_and(|v| {
                let current = normalize_remote_version(v);
                let target = normalize_remote_version(target_version);
                !current.is_empty() && !target.is_empty() && current == target
            })
}

fn format_kernel_label(kernel: &str) -> String {
    let k = kernel.trim();
    if k.starts_with("2.6.37") {
        format!("Linux {k} (original)")
    } else if k.contains("harmony") || k.starts_with("6.18") {
        format!("Linux {k} (current)")
    } else {
        format!("Linux {k}")
    }
}

fn next_action(h: &Handset) -> Option<&'static str> {
    if h.needs_kernel6 {
        return match h.state {
            State::Update => Some("kernel6"),
            State::FirstInstall if updates_only() => Some("check"),
            State::FirstInstall => Some("kernel6"),
            _ => None,
        };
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
    let (current_version, kernel) = match state {
        State::Stock => (None, Some("2.6.37 (Logitech)".into())),
        State::FirstInstall => (None, Some("2.6.37-ge384483".into())),
        State::Update => (Some("4.0.8".into()), Some("6.18.65-harmony".into())),
        State::Installed => (
            Some(install::remote_version().into()),
            Some("6.18.65-harmony".into()),
        ),
        State::Bundle => (None, None),
    };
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
        current_version,
        kernel,
        backup_dir: matches!(state, State::FirstInstall | State::Update | State::Installed)
            .then(|| "Harmony-NG/Backups/Remotes/<unit>".into()),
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
    run_selected_with_progress(hub, action, token, key, image, None)
}

#[cfg(not(target_os = "android"))]
fn run_selected_with_progress(
    hub: &std::path::Path,
    action: &str,
    token: &str,
    key: Option<&std::path::Path>,
    image: Option<&hng_core::release::stable::Touchscreen>,
    progress: Option<Arc<Mutex<ProgressState>>>,
) -> Result<Handset, String> {
    if cfg!(feature = "existing-hub") {
        return Err("upgrade_only".to_owned());
    }
    if updates_only() && !matches!(action, "bundle" | "check" | "install" | "kernel6") {
        return Err("upgrade_only".to_owned());
    }
    let folder = hub.parent().ok_or("bundle")?;
    if action == "kernel6" {
        return hng_core::remote::kernel6_with_options(
            folder,
            install::remote_version(),
            Some(include_str!("../assets/remote-files.json")),
            token,
            key,
            image,
            &mut |stage| {
                if let Some(shared) = &progress {
                    shared
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .record(&stage);
                }
            },
        )
        .map_err(|e| e.code);
    }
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
        "bundle" => "Setup’s own files didn’t pass the check",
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
        "bundle" => "Setup’s own copy of the remote software is incomplete or was changed, so it can’t be installed. This isn’t a fault of your remote. Download Setup again, extract it into a new, empty folder and run it from there.",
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
        #[cfg(factory_install)]
        {
            self.handset_key = None;
        }
        self.handset_image = None;
        self.handset_progress = None;
        self.handset_last = None;
        self.handset = Some(Page::Connect);
        cx.notify();
    }

    pub fn handset_demo(&mut self, state: &str) {
        if updates_only()
            && matches!(
                state,
                "handset-stock"
                    | "handset-first-install"
                    | "handset-first-install-k6"
                    | "handset-ready"
            )
        {
            self.handset = Some(Page::Problem("stock".to_owned(), String::new()));
            return;
        }
        self.handset_progress = None;
        self.handset_last = None;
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
                current_version: Some("4.0.2".into()),
                kernel: Some("2.6.37-ge384483".into()),
                ..simulated(State::Update)
            }),
            "handset-first-install-k6" => Page::Ready(Handset {
                needs_kernel6: true,
                kernel: Some("2.6.37-ge384483".into()),
                ..simulated(State::FirstInstall)
            }),
            "handset-partial-k6" => Page::Ready(Handset {
                condition: Condition::Partial,
                needs_kernel6: true,
                current_version: None,
                kernel: Some("2.6.37-ge384483".into()),
                ..simulated(State::Update)
            }),
            "handset-up-to-date" => Page::Ready(Handset {
                condition: Condition::Running,
                needs_kernel6: false,
                current_version: Some(install::remote_version().into()),
                kernel: Some("6.18.65-harmony".into()),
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
            "handset-moving" => {
                self.handset_progress = Some(Arc::new(Mutex::new(ProgressState {
                    step_index: 1,
                    active: "Volume root · 48.2 MB (~15–20 min total)".into(),
                    last_verified: Some("Pre-move checks passed".into()),
                    ..ProgressState::default()
                })));
                Page::MovingSystem("Ultimate".into())
            }
            "handset-first-install" | "handset-ready" => {
                Page::Ready(simulated(State::FirstInstall))
            }
            _ => Page::Ready(simulated(State::Update)),
        });
    }

    pub(crate) fn run_handset(&mut self, cx: &mut Context<Self>) {
        let (action, token, next, prior) = match &self.handset {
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
                (
                    action,
                    h.token.clone(),
                    next,
                    Some(LastEvidence::from_handset(
                        h,
                        self.handset_last
                            .as_ref()
                            .and_then(|e| e.last_verified.clone()),
                    )),
                )
            }
            Some(Page::Connect) => ("check", String::new(), Page::Checking, None),
            Some(Page::Problem(_, token) | Page::Diagnostic(Some(_), token)) => (
                "check",
                token.clone(),
                Page::Checking,
                self.handset_last.clone(),
            ),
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
        let progress = (action == "kernel6").then(|| {
            Arc::new(Mutex::new(ProgressState {
                step_index: 0,
                active: "Checking remote identity and owner key…".to_owned(),
                ..ProgressState::default()
            }))
        });
        self.handset_progress = progress.clone();
        if action != "check" {
            self.handset_last = prior.clone();
        }
        self.handset = Some(next);
        let preview = self.backend == Backend::Simulated;
        #[cfg(desktop_pick)]
        let key = self.owner_pick.key.clone();
        #[cfg(factory_install)]
        let key = self.handset_key.clone();
        #[cfg(all(not(desktop_pick), not(factory_install), not(target_os = "android")))]
        let key: Option<std::path::PathBuf> = None;
        cx.notify();
        if progress.is_some() {
            cx.spawn(async move |this, cx| loop {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let keep_going = this
                    .update(cx, |this, cx| {
                        let moving = matches!(this.handset, Some(Page::MovingSystem(_)));
                        if moving {
                            cx.notify();
                        }
                        moving
                    })
                    .unwrap_or(false);
                if !keep_going {
                    return;
                }
            })
            .detach();
        }
        let worker_progress = progress.clone();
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
                                run_selected_with_progress(
                                    &folder,
                                    action,
                                    &token,
                                    key.as_deref(),
                                    selected.as_deref(),
                                    worker_progress,
                                )
                            });
                        (result, selected)
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                this.handset_image = selected;
                let progress_snapshot = progress
                    .as_ref()
                    .map(|p| p.lock().unwrap_or_else(|e| e.into_inner()).clone());
                let last_verified = progress_snapshot
                    .as_ref()
                    .and_then(|s| s.last_verified.clone());
                let failed_step = progress_snapshot.as_ref().map(|s| s.step_index);
                this.handset_notes = progress_snapshot.map(|s| s.notes).unwrap_or_default();
                this.handset_progress = None;
                this.handset = Some(match result {
                    Ok(h) if h.state == State::Installed => {
                        this.handset_last = None;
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
                        this.handset_last = Some(LastEvidence::from_handset(&h, last_verified));
                        Page::Problem("upgrade_only".to_owned(), h.token)
                    }
                    Ok(h) => {
                        this.handset_last = Some(LastEvidence::from_handset(&h, last_verified));
                        Page::Ready(h)
                    }
                    Err(code) => {
                        if let Some(mut ev) = prior.or_else(|| this.handset_last.clone()) {
                            if last_verified.is_some() {
                                ev.last_verified = last_verified;
                            }
                            ev.failed_step = failed_step;
                            this.handset_last = Some(ev);
                        } else if last_verified.is_some() || failed_step.is_some() {
                            this.handset_last = Some(LastEvidence {
                                last_verified,
                                failed_step,
                                ..LastEvidence::default()
                            });
                        }
                        Page::Problem(code, previous)
                    }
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
            let mut actions = div().flex().flex_wrap().gap_2();
            #[cfg(windows)]
            if report.code == Some("driver") {
                actions = actions.child(self.rndis_driver_button(false, cx));
            }
            actions = actions.child(secondary_button(
                "remote-copy-diagnostic",
                "Copy diagnostic details",
                cx,
                move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())),
            ));
            body = body.child(rows).child(actions);
            #[cfg(windows)]
            if report.code == Some("driver") {
                if let Some((ok, note)) = &self.rndis_note {
                    body = body.child(
                        div()
                            .text_size(px(13.0))
                            .text_color(if *ok { theme::live() } else { theme::warning() })
                            .child(note.clone()),
                    );
                }
                if !self.rndis_busy && self.rndis_note.is_some() {
                    body = body.child(self.rndis_fallback_buttons(cx));
                }
            }
            return Some(body.into_any_element());
        }
        #[cfg(windows)]
        if matches!(page, Page::Problem(code, _) if code == "driver") {
            let mut actions = div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(self.rndis_driver_button(true, cx));
            if !cfg!(feature = "existing-hub") {
                actions = actions.child(secondary_button(
                    "remote-diagnostic",
                    "View connection details",
                    cx,
                    |this, _, cx| this.diagnose_handset(cx),
                ));
            }
            body = body.child(actions);
            if let Some((ok, note)) = &self.rndis_note {
                body = body.child(
                    div()
                        .text_size(px(13.0))
                        .text_color(if *ok { theme::live() } else { theme::warning() })
                        .child(note.clone()),
                );
            }
            if !self.rndis_busy && self.rndis_note.is_some() {
                body = body.child(self.rndis_fallback_buttons(cx));
            }
            return Some(body.into_any_element());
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

    #[cfg(windows)]
    fn rndis_driver_button(&self, primary: bool, cx: &mut Context<Self>) -> AnyElement {
        let label = if self.rndis_busy {
            "Installing driver…"
        } else {
            "Install RNDIS driver"
        };
        if primary {
            primary_button(
                "remote-install-rndis",
                label,
                !self.rndis_busy,
                cx,
                |this, _, cx| this.install_windows_rndis_driver(cx),
            )
            .into_any_element()
        } else {
            secondary_button("remote-install-rndis", label, cx, |this, _, cx| {
                this.install_windows_rndis_driver(cx);
            })
            .into_any_element()
        }
    }

    #[cfg(windows)]
    fn rndis_fallback_buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div().flex().flex_wrap().gap_2().child(secondary_button(
            "remote-open-devmgmt",
            "Open Device Manager",
            cx,
            |_, _, _| {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("mmc.exe")
                    .creation_flags(0x0800_0000)
                    .arg("devmgmt.msc")
                    .spawn();
            },
        ));
        if let Some(log) = self.rndis_log.clone().filter(|s| !s.is_empty()) {
            row = row.child(secondary_button(
                "remote-copy-rndis-log",
                "Copy driver log",
                cx,
                move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(log.clone())),
            ));
        }
        row.into_any_element()
    }

    #[cfg(windows)]
    fn install_windows_rndis_driver(&mut self, cx: &mut Context<Self>) {
        if self.rndis_busy {
            return;
        }
        self.rndis_busy = true;
        self.rndis_log = None;
        self.rndis_note = Some((
            true,
            "Waiting for administrator permission (UAC) to install the USB Ethernet/RNDIS driver and configure 192.168.2.x…"
                .to_owned(),
        ));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let out = run_windows_rndis_install();
                    if matches!(out, RndisOutcome::Ready { .. }) {
                        std::thread::sleep(Duration::from_millis(1500));
                    }
                    out
                })
                .await;
            this.update(cx, |this, cx| {
                this.rndis_busy = false;
                match outcome {
                    RndisOutcome::Ready { adapter, ip, .. } => {
                        this.rndis_log = None;
                        let detail = match (adapter.is_empty(), ip.is_empty()) {
                            (false, false) => format!("Ready on {adapter} ({ip}). Checking the remote…"),
                            _ => "RNDIS driver installed. Checking the remote…".to_owned(),
                        };
                        this.rndis_note = Some((true, detail));
                        cx.notify();
                        this.run_handset(cx);
                    }
                    RndisOutcome::DriverOnly {
                        message,
                        log_excerpt,
                    } => {
                        this.rndis_log = log_excerpt;
                        this.rndis_note = Some((false, message));
                        cx.notify();
                    }
                    RndisOutcome::Declined => {
                        this.rndis_note = Some((
                            false,
                            "Administrator permission was declined. Click Install RNDIS driver to try again, or open Device Manager."
                                .to_owned(),
                        ));
                        cx.notify();
                    }
                    RndisOutcome::Failed {
                        message,
                        log_excerpt,
                    } => {
                        this.rndis_log = log_excerpt;
                        this.rndis_note = Some((false, message));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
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
        self.handset_last = Some(LastEvidence::from_handset(
            h,
            Some("Logitech USB mode verified".to_owned()),
        ));
        self.handset = Some(Page::Converting(model));
        let preview = self.backend == Backend::Simulated;
        #[cfg(desktop_pick)]
        let key = self.owner_pick.key.clone();
        #[cfg(factory_install)]
        let key = self.handset_key.clone();
        #[cfg(all(not(desktop_pick), not(factory_install)))]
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
        #[cfg(all(not(desktop_pick), factory_install))]
        {
            let shown = match page {
                Page::Connect => true,
                Page::Ready(h) => h.state == State::Stock && !updates_only(),
                Page::Problem(code, _) => {
                    matches!(code.as_str(), "owner" | "unrecorded" | "kernel6_key")
                }
                Page::Diagnostic(Some(report), _) => report.code == Some("owner"),
                _ => false,
            };
            if !shown {
                return None;
            }
            let selected = self
                .handset_key
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned());
            let mut row = div().flex().flex_wrap().items_center().gap_2().child(
                secondary_button(
                    "remote-owner-key",
                    "Use another owner key…",
                    cx,
                    |this, _, cx| this.pick_handset_key(cx),
                ),
            );
            if let Some(name) = selected {
                row = row
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(theme::text_variant())
                            .child(format!("Key: {name}")),
                    )
                    .child(secondary_button(
                        "remote-owner-key-reset",
                        "Reset to default key",
                        cx,
                        |this, _, cx| {
                            this.handset_key = None;
                            cx.notify();
                        },
                    ));
            }
            Some(row.into_any_element())
        }
        #[cfg(all(not(desktop_pick), not(factory_install)))]
        {
            let _ = (page, cx);
            None
        }
    }

    #[cfg(factory_install)]
    fn pick_handset_key(&mut self, cx: &mut Context<Self>) {
        let choice = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose owner key".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = choice.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |view, cx| {
                if view.handset.is_some() {
                    view.handset_key = Some(path);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn review_card(
        &self,
        h: &Handset,
        target_version: &str,
        up_to_date: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let current_sw = if h.state == State::Stock {
            h.stock_version
                .as_deref()
                .map_or_else(|| "Logitech software".into(), |v| format!("Logitech {v}"))
        } else if h.state == State::FirstInstall {
            "Not installed (USB network ready)".into()
        } else if let Some(v) = &h.current_version {
            format!("Harmony-NG {v}")
        } else if matches!(h.condition, Condition::Partial | Condition::NotRunning) {
            "Harmony-NG (version unreadable — partial)".into()
        } else {
            "Harmony-NG (version unread)".into()
        };
        let kernel = h
            .kernel
            .as_deref()
            .map_or_else(|| "Not yet checked".into(), format_kernel_label);
        let proposed = if up_to_date {
            "Already up to date — no write needed".into()
        } else if h.state == State::Stock && !updates_only() {
            format!(
                "Step 1: Convert USB mode · Step 2: Back up, move to 6.18 & install {target_version}"
            )
        } else if h.state == State::FirstInstall && h.needs_kernel6 && !updates_only() {
            format!(
                "Back up settings & flash volumes, move to Linux 6.18, install {target_version}"
            )
        } else if h.needs_kernel6 {
            format!(
                "Back up flash volumes, move to Linux 6.18, install {target_version}"
            )
        } else if h.state == State::FirstInstall && !updates_only() {
            format!("Back up settings and install {target_version}")
        } else if matches!(h.condition, Condition::Partial | Condition::NotRunning) {
            format!("Back up and repair {target_version}")
        } else {
            format!("Back up and update to {target_version}")
        };
        let row = |label: &'static str, value: String| {
            div()
                .flex()
                .justify_between()
                .items_start()
                .gap_4()
                .child(div().flex_none().text_color(theme::text_variant()).child(label))
                .child(
                    div()
                        .min_w_0()
                        .text_right()
                        .font_weight(FontWeight::MEDIUM)
                        .child(value),
                )
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(10.0))
            .bg(theme::card())
            .border_1()
            .border_color(theme::divider())
            .text_size(px(13.0))
            .child(row("Model", format!("Harmony {}", h.model)))
            .child(row("Current software", current_sw))
            .child(row("Current kernel", kernel))
            .child(row("Proposed action", proposed));
        if let Some(dir) = &h.backup_dir {
            let copy_dir = dir.clone();
            #[cfg(not(target_os = "android"))]
            let display = crate::stock_backup::wrapped_path(std::path::Path::new(dir));
            #[cfg(target_os = "android")]
            let display = dir.clone();
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme::divider())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_color(theme::text_variant())
                                    .child("Backup location"),
                            )
                            .when(self.backend != Backend::Simulated, |hdr| {
                                hdr.child(secondary_button(
                                    "remote-review-copy-backup",
                                    "Copy path",
                                    cx,
                                    move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy_dir.clone(),
                                        ))
                                    },
                                ))
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(12.0))
                            .text_color(theme::text_variant())
                            .child(display),
                    ),
            );
        }
        if let Some(last) = self
            .handset_last
            .as_ref()
            .and_then(|e| e.last_verified.as_deref())
        {
            card = card.child(row("Last verified step", last.to_owned()));
        }
        card
    }

    fn last_evidence_card(&self) -> Option<AnyElement> {
        let ev = self.handset_last.as_ref().filter(|e| e.has_any())?;
        let row = |label: &'static str, value: String| {
            div()
                .flex()
                .justify_between()
                .gap_4()
                .child(div().text_color(theme::text_variant()).child(label))
                .child(div().child(value))
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .rounded(px(10.0))
            .bg(theme::card())
            .border_1()
            .border_color(theme::divider())
            .text_size(px(13.0))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Last verified state"),
            );
        if let Some(model) = &ev.model {
            card = card.child(row("Model", format!("Harmony {model}")));
        }
        if let Some(sw) = &ev.current_version {
            card = card.child(row("Software", sw.clone()));
        }
        if let Some(kernel) = &ev.kernel {
            card = card.child(row("Kernel", format_kernel_label(kernel)));
        }
        if let Some(dir) = &ev.backup_dir {
            card = card.child(row("Backup folder", dir.clone()));
        }
        if let Some(step) = &ev.last_verified {
            card = card.child(row("Last verified step", step.clone()));
        }
        Some(card.into_any_element())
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
        let notes = notes_text(match &self.handset_progress {
            Some(shared) => shared.lock().unwrap_or_else(|e| e.into_inner()).notes.clone(),
            None => self.handset_notes.clone(),
        });
        let review = self.flow == Some(Flow::Install);
        let standalone = self.flow.is_none();
        let target_version = self
            .handset_image
            .as_ref()
            .map_or(install::remote_version(), |image| image.version());
        let up_to_date = matches!(page, Page::Ready(h) if is_handset_up_to_date(h, target_version));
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
            Page::Ready(_) if up_to_date => (
                format!("Harmony {model} is up to date"),
                "This remote already runs the latest Harmony-NG software on Linux 6.18. No update is needed.",
                if standalone { "Choose a Hub" } else { "Test buttons" },
            ),
            Page::Ready(h) if !updates_only() && h.state == State::Stock => (format!("Convert your Harmony {model}?"),
                "This remote is in Logitech USB mode. To install Harmony-NG, Setup first switches it to owner-authorized USB network access. This changes the remote’s software and restarts it. No backup is taken by this step — the install afterwards saves and verifies one before it replaces the interface.", "Convert and continue"),
            Page::Converting(_) => ("Switching the remote to USB network access".to_owned(),
                "Converting the remote and waiting for it to restart once. Leave Setup open, keep the cable connected and keep your computer awake.", "Converting…"),
            Page::Ready(h) if !updates_only() && h.state == State::FirstInstall && h.needs_kernel6 => (format!("Install Harmony-NG on your {model}?"),
                "Your remote is ready on USB (it stays on the Harmony logo until this finishes). Setup will save verified backups, move it to Linux 6.18 with the original kernel kept as a fallback, and install Harmony-NG. Keep the cable connected.", "Back up, move & install"),
            Page::Ready(h) if !updates_only() && h.state == State::FirstInstall => (format!("Install Harmony-NG on your {model}?"),
                "The remote is open for its owner and no longer starts the Logitech interface, so it stays on the Harmony logo until this step finishes. Setup will save and verify a backup on this computer before installing. Keep the remote plugged in until verification finishes.", "Back up and install"),
            Page::Ready(h) if h.needs_kernel6 && matches!(h.condition, Condition::Partial | Condition::NotRunning) => (format!("Move and repair your {model}?"),
                "An earlier installation stopped or isn’t running, and the remote still runs its original Linux 2.6.37 kernel. Setup backs up the whole remote, keeps the original kernel as a fallback, moves to Linux 6.18, and installs the complete software.", "Back up, move & repair"),
            Page::Ready(h) if h.needs_kernel6 => (format!("Move your {model} to Linux 6.18?"),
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
            Page::MovingSystem(_) => ("Moving the remote to Linux 6.18".to_owned(),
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
                this.handset_progress = None;
                this.handset_last = None;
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
                if done || up_to_date {
                    this.handset = None;
                    this.handset_progress = None;
                    this.handset_last = None;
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
        let live_progress = if matches!(page, Page::MovingSystem(_)) {
            self.handset_progress
                .as_ref()
                .map(|p| p.lock().unwrap_or_else(|e| e.into_inner()).clone())
        } else {
            None
        };
        let done_backup_dir = match page {
            Page::Done(h) if self.backend != Backend::Simulated => h.backup_dir.clone(),
            _ => None,
        };
        let done_summary = match page {
            Page::Done(h) => Some((
                h.model.clone(),
                h.current_version
                    .clone()
                    .unwrap_or_else(|| target_version.to_owned()),
                h.kernel.clone(),
            )),
            _ => None,
        };
        let failed_step = match page {
            Page::Problem(..) => self.handset_last.as_ref().and_then(|e| e.failed_step),
            _ => None,
        };
        let converted_problem = matches!(
            page,
            Page::Problem(code, _) if matches!(code.as_str(), "converted_address" | "converted_waiting")
        );
        let journey = match page {
            Page::Ready(h) if !updates_only() && h.state == State::Stock => Some((false, true)),
            Page::Converting(_) => Some((false, true)),
            Page::Ready(h) if !updates_only() && h.state == State::FirstInstall => {
                Some((true, false))
            }
            _ if converted_problem => Some((true, false)),
            _ => None,
        };
        let state_pill = match page {
            Page::Ready(h) if up_to_date => Some((theme::live(), "Up to date")),
            Page::Ready(h) if h.state == State::Stock => Some((theme::warning(), "Logitech USB mode")),
            Page::Ready(h) if matches!(h.condition, Condition::Partial | Condition::NotRunning) => {
                Some((theme::warning(), "Needs repair"))
            }
            Page::Ready(h) if h.needs_kernel6 => Some((theme::warning(), "Needs Linux 6.18")),
            Page::Ready(h) if h.state == State::FirstInstall => {
                Some((theme::primary(), "Ready for install"))
            }
            Page::Ready(_) => Some((theme::primary(), "Update available")),
            _ => None,
        };
        let safety_card = match page {
            Page::Ready(h) if stock && !waiting => Some(notice_card(
                theme::warning(),
                format!(
                    "Before you convert (Logitech {})",
                    h.stock_version.as_deref().unwrap_or("stock")
                ),
                "Step 1 switches USB mode before a backup is possible and is unverified on some models. Step 2 saves verified backups before replacing the interface. Keep the cable connected; if you rely on this remote, cancel and keep it on Logitech software.",
            )),
            Page::Ready(h) if h.needs_kernel6 => Some(notice_card(
                theme::warning(),
                "Keep the remote on USB (~15–20 min)".to_owned(),
                "The full flash backup can take 15–20 minutes, then the remote restarts into Linux 6.18. Don’t unplug it or press buttons until Setup finishes. If the new system doesn’t start, the remote falls back to its original kernel.",
            )),
            Page::Ready(h) if h.state == State::FirstInstall => Some(notice_card(
                theme::warning(),
                "Keep the USB cable connected".to_owned(),
                "An interruption can leave the remote unable to start. This installation changes only the remote.",
            )),
            _ => None,
        };
        let release_chip_label = match self.handset_image.as_ref() {
            Some(image) => format!("Signed stable · {}", image.version()),
            None => format!("Included software · {}", install::remote_version()),
        };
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
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .when_some(state_pill, |row, (color, text)| {
                            row.child(status_chip(color, text, false))
                        })
                        .child(status_chip(theme::primary(), &release_chip_label, busy)),
                )
                .when_some(journey, |v, (done1, active1)| {
                    v.child(stock_journey_banner(done1, active1))
                })
                .when(converted_problem, |v| {
                    v.child(notice_card(
                        theme::live(),
                        "Step 1 finished — remote is waiting for Step 2",
                        "Seeing the Harmony logo on screen is normal. Complete the network step below, then choose Check again.",
                    ))
                })
                .when_some(match page {
                    Page::Ready(h) => Some(h),
                    _ => None,
                }, |v, h| v.child(self.review_card(h, target_version, up_to_date, cx)))
                .when(up_to_date, |v| {
                    v.child(div().flex().child(secondary_button(
                        "remote-reinstall",
                        "Reinstall software",
                        cx,
                        |this, _, cx| this.run_handset(cx),
                    )))
                })
                .when_some(live_progress, |v, prog| {
                    v.child(move_checklist(
                        prog.step_index,
                        Some(&prog.active),
                        false,
                    ))
                })
                .when_some(failed_step, |v, step| {
                    v.child(move_checklist(step, None, true))
                })
                .when(
                    !notes.is_empty()
                        && matches!(page, Page::MovingSystem(_) | Page::Done(_) | Page::Problem(..)),
                    |v| v.child(notice_card(theme::warning(), "About this backup", notes)),
                )
                .when(matches!(page, Page::Problem(..)), |v| {
                    v.children(self.last_evidence_card())
                })
                .when(stock && matches!(page, Page::Ready(h) if h.address == AddressCheck::AnsweredElsewhere), |v| v.child(
                    notice_card(theme::primary(), "Another device answers at 192.168.2.1",
                        "It may be your modem or router. Setup will only use the remote’s own USB connection, so you can continue. That device may be out of reach from this computer while the remote is plugged in.")))
                .children(safety_card)
                .children(self.handset_key_row(page, cx))
                .children(self.handset_help(page, cx))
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
                .when_some(done_summary, |v, (done_model, done_version, done_kernel)| {
                    let mut card = div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_3()
                        .rounded(px(10.0))
                        .bg(theme::live_container())
                        .border_1()
                        .border_color(theme::live())
                        .text_size(px(13.0))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("Harmony {done_model} · {done_version}")),
                        );
                    if let Some(kernel) = done_kernel {
                        card = card.child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme::text_variant())
                                .child(format_kernel_label(&kernel)),
                        );
                    }
                    v.child(card)
                })
                .when(done && self.backend != Backend::Simulated, |v| {
                    let default_hint = if cfg!(target_os = "android") {
                        "A matching installation needs no changes. Backups from updates are private to this app and are removed if you uninstall it."
                    } else if cfg!(windows) {
                        r"Keep the folder %LOCALAPPDATA%\Harmony-NG\Backups\Remotes private."
                    } else if cfg!(target_os = "linux") {
                        "Keep the remotes folder in your private Harmony-NG backups (~/.local/state/harmony-ng/backups/remotes)."
                    } else {
                        "Keep the folder ~/Library/Application Support/Harmony-NG/Backups/Remotes private."
                    };
                    let backup_card = if let Some(dir) = done_backup_dir {
                        let copy_dir = dir.clone();
                        #[cfg(not(target_os = "android"))]
                        let shown = crate::stock_backup::wrapped_path(std::path::Path::new(&dir));
                        #[cfg(target_os = "android")]
                        let shown = dir.clone();
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_3()
                            .rounded(px(10.0))
                            .bg(theme::card())
                            .border_1()
                            .border_color(theme::divider())
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Backup saved on this computer"),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(12.0))
                                    .text_color(theme::text_variant())
                                    .child(shown),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(secondary_button(
                                        "remote-show-backup",
                                        "Show backup folder",
                                        cx,
                                        move |_, _, cx| cx.reveal_path(std::path::Path::new(&dir)),
                                    ))
                                    .child(secondary_button(
                                        "remote-copy-backup",
                                        "Copy path",
                                        cx,
                                        move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy_dir.clone(),
                                            ))
                                        },
                                    )),
                            )
                            .into_any_element()
                    } else {
                        notice_card(
                            theme::live(),
                            if cfg!(target_os = "android") {
                                "Running software verified"
                            } else {
                                "Backup saved on this computer"
                            },
                            default_hint,
                        )
                        .into_any_element()
                    };
                    v.child(backup_card)
                })
                .when(done, |v| {
                    v.child(notice_card(
                        theme::primary(),
                        "Need to pair with your Hub?",
                        "If this remote isn’t already paired, open Settings → System → RF Pairing on the remote and choose Pair remote in Setup at the same time — both sides listen for 30 seconds.",
                    ))
                }),
            footer(back, button),
        )
        .into_any_element()
    }
}

#[cfg(windows)]
#[derive(Debug, PartialEq, Eq)]
enum RndisOutcome {
    Ready {
        adapter: String,
        ip: String,
        reachable: bool,
    },
    DriverOnly {
        message: String,
        log_excerpt: Option<String>,
    },
    Declined,
    Failed {
        message: String,
        log_excerpt: Option<String>,
    },
}

#[cfg(windows)]
fn parse_rndis_result(text: &str, exit_code: Option<i32>, log_excerpt: Option<String>) -> RndisOutcome {
    let mut status = "";
    let mut driver_added = false;
    let mut reboot_req = false;
    let mut device = "";
    let mut adapter = "";
    let mut ip = "";
    let mut reachable = false;
    let mut error = "";

    for line in text.lines() {
        let line = line.trim_start_matches('\u{feff}').trim();
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "status" => status = v.trim(),
                "driver_added" => driver_added = v.trim().eq_ignore_ascii_case("true"),
                "reboot_req" => reboot_req = v.trim().eq_ignore_ascii_case("true"),
                "device" => device = v.trim(),
                "adapter" => adapter = v.trim(),
                "ip" => ip = v.trim(),
                "reachable" => reachable = v.trim().eq_ignore_ascii_case("true"),
                "error" => error = v.trim(),
                _ => {}
            }
        }
    }

    if status == "ready" {
        return RndisOutcome::Ready {
            adapter: adapter.to_owned(),
            ip: ip.to_owned(),
            reachable,
        };
    }
    if status == "driver_only" || (exit_code == Some(2) && driver_added) {
        let reboot_hint = if reboot_req {
            " Windows may also need a restart."
        } else {
            ""
        };
        let dev_hint = if device.is_empty() {
            String::new()
        } else {
            format!(" Detected: {device}.")
        };
        return RndisOutcome::DriverOnly {
            message: format!(
                "RNDIS driver was installed, but Windows hasn't bound the network adapter yet.{dev_hint}{reboot_hint} Unplug and reconnect the remote's USB cable, wait 5 seconds, then click Check remote."
            ),
            log_excerpt,
        };
    }
    if exit_code == Some(1223) {
        return RndisOutcome::Declined;
    }
    let message = if !error.is_empty() {
        format!("Driver install failed: {error}")
    } else if let Some(code) = exit_code {
        format!("Driver installer exited with code {code}. Use Open Device Manager or Copy driver log for details.")
    } else {
        "Driver installer did not complete. Please try again or use Open Device Manager.".to_owned()
    };
    RndisOutcome::Failed {
        message,
        log_excerpt,
    }
}

#[cfg(windows)]
fn trim_driver_log(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lines: Vec<&str> = trimmed.lines().collect();
    let start = lines.len().saturating_sub(80);
    Some(lines[start..].join("\n"))
}

#[cfg(windows)]
fn run_windows_rndis_install() -> RndisOutcome {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const SCRIPT: &[u8] = include_bytes!("../../../tools/setup_remote_driver.ps1");
    const INF: &[u8] = include_bytes!("../../../drivers/windows/rndis/rndis.inf");
    const CAT: &[u8] = include_bytes!("../../../drivers/windows/rndis/RNDIS.cat");

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "harmony-ng-rndis-{}-{stamp}",
        std::process::id()
    ));
    let drv_dir = dir.join("drivers").join("windows").join("rndis");
    if let Err(e) = std::fs::create_dir_all(&drv_dir) {
        return RndisOutcome::Failed {
            message: format!("Could not prepare temporary driver folder: {e}"),
            log_excerpt: None,
        };
    }
    let script_path = dir.join("setup_remote_driver.ps1");
    let result_path = dir.join("result.txt");
    let log_path = dir.join("install.log");
    let write_err = std::fs::write(&script_path, SCRIPT)
        .err()
        .map(|e| format!("Could not write driver installer script: {e}"))
        .or_else(|| {
            std::fs::write(drv_dir.join("rndis.inf"), INF)
                .err()
                .map(|e| format!("Could not write rndis.inf: {e}"))
        })
        .or_else(|| {
            std::fs::write(drv_dir.join("RNDIS.cat"), CAT)
                .err()
                .map(|e| format!("Could not write RNDIS.cat: {e}"))
        });
    if let Some(message) = write_err {
        let _ = std::fs::remove_dir_all(&dir);
        return RndisOutcome::Failed {
            message,
            log_excerpt: None,
        };
    }

    let q = |p: &std::path::Path| p.to_string_lossy().replace('\'', "''");
    let cmd = format!(
        "try {{ $p = Start-Process powershell.exe -Verb RunAs -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File','\"{}\"','-NonInteractive','-ResultFile','\"{}\"','-LogFile','\"{}\"') -PassThru -Wait; exit $p.ExitCode }} catch {{ exit 1223 }}",
        q(&script_path),
        q(&result_path),
        q(&log_path)
    );
    let status = match std::process::Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
        .status()
    {
        Ok(s) => s,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return RndisOutcome::Failed {
                message: format!("Could not launch Windows PowerShell: {e}"),
                log_excerpt: None,
            };
        }
    };

    let result_text = std::fs::read_to_string(&result_path).unwrap_or_default();
    let log_excerpt = std::fs::read_to_string(&log_path)
        .ok()
        .and_then(|s| trim_driver_log(&s));
    let _ = std::fs::remove_dir_all(&dir);
    parse_rndis_result(&result_text, status.code(), log_excerpt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_setup_folder_is_not_blamed_on_the_remote() {
        assert_ne!(heading("bundle"), heading("unlisted"));
        if !cfg!(target_os = "android") {
            assert!(help("bundle").contains("new, empty folder"));
        }
    }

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

    #[test]
    fn first_install_on_stock_kernel_routes_to_kernel6_in_unified_setup() {
        let h = Handset {
            needs_kernel6: true,
            ..simulated(State::FirstInstall)
        };
        let expected = if updates_only() { "check" } else { "kernel6" };
        assert_eq!(next_action(&h), Some(expected));
    }

    #[test]
    fn up_to_date_remote_is_recognized_only_on_running_618_matching_version() {
        let base = Handset {
            condition: Condition::Running,
            needs_kernel6: false,
            current_version: Some("4.1.2".into()),
            kernel: Some("6.18.65-harmony".into()),
            ..simulated(State::Update)
        };
        assert!(is_handset_up_to_date(&base, "4.1.2"));
        assert!(is_handset_up_to_date(&base, "v4.1.2"));
        assert!(!is_handset_up_to_date(&base, "4.1.3"));
        assert!(!is_handset_up_to_date(
            &Handset {
                needs_kernel6: true,
                ..base.clone()
            },
            "4.1.2"
        ));
        assert!(!is_handset_up_to_date(
            &Handset {
                condition: Condition::Partial,
                ..base.clone()
            },
            "4.1.2"
        ));
        assert!(!is_handset_up_to_date(
            &Handset {
                condition: Condition::NotRunning,
                ..base.clone()
            },
            "4.1.2"
        ));
        assert!(!is_handset_up_to_date(
            &Handset {
                state: State::FirstInstall,
                ..base.clone()
            },
            "4.1.2"
        ));
        assert!(!is_handset_up_to_date(
            &Handset {
                current_version: Some("4.1.0".into()),
                ..base
            },
            "4.1.2"
        ));
    }

    #[test]
    fn kernel6_stage_progress_records_last_verified_milestones() {
        use hng_core::remote::{system::Stage as Sys, Kernel6Stage as K6};
        let mut prev_step = 0usize;
        for stage in [
            K6::Checking,
            K6::BackingUpFiles,
            K6::Preparing,
            K6::System(Sys::BackingUp {
                volume: "root".into(),
                bytes: 2 * 1_048_576,
            }),
            K6::System(Sys::KeepingStockKernel),
            K6::System(Sys::WritingKernel),
            K6::System(Sys::Waiting),
            K6::Deploying,
            K6::WaitingForUi,
        ] {
            let (step_index, active, milestone) = describe_kernel6_stage(&stage);
            assert!(step_index < MOVE_STEPS.len(), "{stage:?}");
            assert!(step_index >= prev_step, "{stage:?}: {step_index} < {prev_step}");
            prev_step = step_index;
            assert!(!active.is_empty(), "{stage:?}");
            if !matches!(stage, K6::Checking) {
                assert!(milestone.is_some(), "{stage:?}");
            }
        }
        assert_eq!(prev_step, MOVE_STEPS.len() - 1);
    }

    #[test]
    fn milestones_name_only_what_was_saved() {
        use hng_core::remote::{system::Stage as Sys, Kernel6Stage as K6};
        let sending = || {
            K6::System(Sys::Sending {
                what: "rootfs.sqfs".into(),
                sent: 1,
                total: 2,
            })
        };
        let last = |stages: &[K6]| {
            let mut state = ProgressState::default();
            stages.iter().for_each(|s| state.record(s));
            state.last_verified.unwrap()
        };
        assert_eq!(
            last(&[K6::Checking, K6::BackingUpFiles, K6::Preparing]),
            "Original settings backup verified"
        );
        // a note is kept, and changes neither the step nor the milestone
        let mut noted = ProgressState::default();
        noted.record(&K6::System(Sys::KeepingStockKernel));
        noted.record(&K6::System(Sys::Note("no fallback".into())));
        noted.record(&K6::System(Sys::Note("data changed".into())));
        assert_eq!(noted.step_index, 2);
        assert_eq!(
            noted.last_verified.as_deref(),
            Some("Backup of the original kernel verified")
        );
        assert_eq!(notes_text(noted.notes), "No fallback. Data changed.");
        // a remote that already runs Harmony-NG: no settings archive
        assert!(!last(&[K6::Checking, K6::Preparing]).contains("backup"));
        assert_eq!(
            last(&[K6::System(Sys::KeepingStockKernel), sending()]),
            "Backup of the original kernel verified"
        );
        // Linux 6.18 already runs: nothing was kept in this run
        assert_eq!(
            last(&[K6::System(Sys::Checking), sending()]),
            "Identity and owner access verified"
        );
    }

    #[test]
    fn handset_demo_covers_all_unified_remote_states() {
        let mut app = gpui::TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |view, _, _| {
            view.handset_demo("handset-first-install-k6");
            if updates_only() {
                assert!(matches!(view.handset, Some(Page::Problem(ref c, _)) if c == "stock"));
            } else if let Some(Page::Ready(h)) = &view.handset {
                assert_eq!(h.state, State::FirstInstall);
                assert!(h.needs_kernel6);
            } else {
                panic!("expected ready first-install-k6 page");
            }

            view.handset_demo("handset-partial-k6");
            if let Some(Page::Ready(h)) = &view.handset {
                assert_eq!(h.condition, Condition::Partial);
                assert!(h.needs_kernel6);
            } else {
                panic!("expected ready partial-k6 page");
            }

            view.handset_demo("handset-up-to-date");
            if let Some(Page::Ready(h)) = &view.handset {
                assert!(is_handset_up_to_date(h, install::remote_version()));
            } else {
                panic!("expected ready up-to-date page");
            }

            view.handset_demo("handset-moving");
            assert!(matches!(view.handset, Some(Page::MovingSystem(_))));
            let prog = view
                .handset_progress
                .as_ref()
                .expect("moving progress state")
                .lock()
                .unwrap();
            assert_eq!(prog.step_index, 1);
        })
        .unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn rndis_result_parser_handles_all_outcomes() {
        let ready = "\u{feff}status=ready\ndriver_added=true\nadapter=Ethernet 3 (USB Ethernet/RNDIS Gadget)\nip=192.168.2.2/24\nreachable=true\n";
        assert_eq!(
            parse_rndis_result(ready, Some(0), None),
            RndisOutcome::Ready {
                adapter: "Ethernet 3 (USB Ethernet/RNDIS Gadget)".to_owned(),
                ip: "192.168.2.2/24".to_owned(),
                reachable: true,
            }
        );

        let drv_only = "status=driver_only\ndriver_added=true\nreboot_req=true\ndevice=USB Serial Device [Ports/OK]\n";
        match parse_rndis_result(drv_only, Some(2), Some("log".to_owned())) {
            RndisOutcome::DriverOnly {
                message,
                log_excerpt,
            } => {
                assert!(message.contains("USB Serial Device"));
                assert!(message.contains("restart"));
                assert_eq!(log_excerpt.as_deref(), Some("log"));
            }
            other => panic!("expected DriverOnly, got {other:?}"),
        }

        assert_eq!(
            parse_rndis_result("", Some(1223), None),
            RndisOutcome::Declined
        );

        match parse_rndis_result("status=failed\nerror=pnputil boom\n", Some(1), Some("trace".to_owned())) {
            RndisOutcome::Failed {
                message,
                log_excerpt,
            } => {
                assert!(message.contains("pnputil boom"));
                assert_eq!(log_excerpt.as_deref(), Some("trace"));
            }
            other => panic!("expected Failed, got {other:?}"),
        }

        let many_lines = (1..=120).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let trimmed = trim_driver_log(&many_lines).expect("non-empty log");
        assert_eq!(trimmed.lines().count(), 80);
        assert!(trimmed.starts_with("line 41"));
    }
}
