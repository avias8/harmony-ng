//! Harmony-NG Setup: the installer for Linux, Windows and macOS (milestone M4 of
//! `docs/APP_TOOLS_DESIGN.md`), drawn with GPUI.
//!
//! The Hub work is `hng-core`, the same code as the `hng` command-line tool, called in-process.
//! The look follows `docs/UI_DESIGN.md`: its tokens (`theme.rs`), type sizes and the wizard of
//! section 10.2 (a top bar with "Step n of m", a segmented progress bar, one question per step).
//!
//! The start screen asks what to do (`flows.rs`). The install: step 1 finds the Hub on USB and
//! shows what it runs, step 2 gives it its Wi-Fi over USB, step 3 runs the install's phases
//! (`install.rs`) and the last says what was installed. The update and the recovery of a Hub on
//! the network ask which Hub, then what to do to it, and run their phases (`maintain.rs`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod connect_app;
mod detect;
mod device_setup;
mod flows;
mod handset;
mod hub_art;
mod hub_login;
mod install;
mod key_scroll;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(desktop_pick)]
mod owner_pick;
mod maintain;
#[cfg(target_os = "android")]
#[path = "../../gpui-android/setup/mobile.rs"]
mod mobile;
#[cfg(any(desktop_owner, all(test, unix)))]
mod owner_files;
mod pebble;
mod plugins;
mod remotes;
#[cfg(all(test, target_os = "macos"))]
mod screens;
mod stock_backup;
mod stock_fw_ui;
use hng_desktop::platform_actions::{control as android_node, Control as AndroidRole};
use hng_desktop::{remote_art, text_field, theme, ui_font, window_frame};
mod upgrade;
mod wifi_scan;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{
    actions, div, ease_in_out, prelude::*, px, relative, Animation, AnimationExt as _, AnyElement,
    App, ClipboardItem, Context, ElementId, Entity, FocusHandle, Focusable, FontWeight, KeyBinding,
    Rgba, Role, SharedString, Task, Toggled, Window,
};
#[cfg(not(target_os = "android"))]
use gpui::{size, Bounds, TitlebarOptions, WindowBounds, WindowOptions};
#[cfg(not(target_os = "android"))]
use gpui_platform::application;
use hng_core::hub::plugins::text::{self, Device};
use hng_core::hub::status::{HubStatus, System, Wifi};
use hng_core::hub::wifi::{Credentials, Encryption, Outcome, WifiChange, WifiError};

use detect::{Backend, Detection};
use flows::{Flow, MaintainStep};
use hub_art::{hub as hub_illustration, HubLook};
use install::{OldSetup, Phase, PHASES};
use text_field::TextField;

actions!(setup, [Submit, FocusNext, FocusPrevious, Quit]);

/// The steps, in order: the segments of the progress bar.
const STEPS: [&str; 6] = ["Connect", "Wi-Fi", "Install", "Matter", "Plugins", "Done"];
const CONNECT: usize = 0;
const WIFI: usize = 1;
const INSTALL: usize = 2;
const MATTER_STEP: usize = 3;
const DEVICE_STEP: usize = 4;
const DONE: usize = 5;

/// Below this window width the steps leave the Hub drawing out.
const NARROW_BELOW: f32 = 780.0;
/// The smallest window: every step still fits its words, scrolling where it is tall.
#[cfg(not(target_os = "android"))]
const MIN_WINDOW: (f32, f32) = (560.0, 520.0);

/// How often the first screen looks for the Hub.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// How long without a Hub before the screen offers help: a Hub starts up for about half a
/// minute before it shows on USB.
const LOOK_HELP_AFTER: Duration = Duration::from_secs(25);

#[cfg(target_os = "android")]
impl gpui::EventEmitter<hng_android_platform::Switch> for Setup {}

pub struct Setup {
    #[cfg(target_os = "android")]
    mobile: mobile::State,
    gear: Option<Entity<hng_desktop::equipment::Panel>>,
    gear_demo: Option<hng_desktop::equipment::Link>,
    gear_start: bool,
    backend: Backend,
    /// What the app does; `None`: the start screen asks.
    flow: Option<Flow>,
    managing: bool,
    #[cfg(desktop_owner)]
    start_choice: Option<Flow>,
    #[cfg(desktop_owner)]
    start_scan: flows::StartScan,
    #[cfg(desktop_owner)]
    managed_hub: Option<flows::HubChoice>,
    #[cfg(target_os = "linux")]
    usb_page: linux::UsbPage,
    upgrade: Option<upgrade::Guide>,
    handset: Option<handset::Page>,
    handset_image: Option<Arc<hng_core::release::stable::Touchscreen>>,
    handset_progress: Option<Arc<Mutex<handset::ProgressState>>>,
    handset_last: Option<handset::LastEvidence>,
    /// What the last move to Linux 6.18 skipped or found unusual.
    handset_notes: Vec<String>,
    #[cfg(windows)]
    rndis_busy: bool,
    #[cfg(windows)]
    rndis_note: Option<(bool, String)>,
    #[cfg(windows)]
    rndis_log: Option<String>,
    #[cfg(factory_install)]
    handset_key: Option<std::path::PathBuf>,
    remote_review: handset::Review,
    /// The step of the flow shown, from 0.
    step: usize,
    /// The last look for a Hub.
    detection: Detection,
    /// Counts the Hubs found, so the "found" card animates in each time one appears.
    found_count: u64,
    /// Since when no Hub has been found, for the help that comes after [`LOOK_HELP_AFTER`].
    looking_since: Option<Instant>,
    focus: FocusHandle,
    wifi: WifiStep,
    install: InstallStep,
    install_unit: Option<hng_core::hub::unit_id::UnitId>,
    lan_install: Option<LanConnect>,
    lan_stock: Option<detect::LanStock>,
    #[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
    lan_backup: Option<stock_backup::lan::Page>,
    stock_backup: Option<stock_backup::Page>,
    stock_fw: Option<stock_fw_ui::Page>,
    backup_approval: Option<stock_backup::Approval>,
    backup_rehearsal: Option<stock_backup::Rehearsal>,
    #[cfg(desktop_owner)]
    owner: owner_files::Choices,
    /// An owner key chosen for the Hub or remote of this flow.
    #[cfg(desktop_pick)]
    owner_pick: owner_pick::OwnerPick,
    missing_stock_key: bool,
    /// The window is too narrow for the Hub drawing beside the words ([`NARROW_BELOW`]).
    narrow: bool,
    /// What to do with the setup made in Logitech's app; asked before the install starts.
    old_setup: Option<OldSetup>,
    /// The update and the recovery.
    maintain: MaintainStep,
    /// The plugin library.
    plugins: plugins::PluginStep,
    login: hng_desktop::account_form::Form,
    accounts: hub_login::AccountsPage,
    ram: hng_core::hub::account::ram::Confirmed,
    remotes: remotes::RemotesStep,
    _watch: Task<()>,
    /// The Wi-Fi attempt running, and the clock that redraws its seconds.
    _work: Vec<Task<()>>,
}

struct LanConnect {
    ip: Entity<TextField>,
    serial: Entity<TextField>,
    probing: bool,
    error: Option<detect::LanProbeError>,
}

struct WifiStep {
    ssid: Entity<TextField>,
    password: Entity<TextField>,
    open_network: bool,
    show_password: bool,
    /// The form is shown although the Hub is on a network: "Use another network" was pressed.
    changing: bool,
    /// What is wrong with the form, found before anything was sent.
    form_error: Option<String>,
    attempt: Attempt,
    /// The 2.4 GHz networks near this computer, for the list.
    nearby: Nearby,
    /// "Another network" was picked in the list: the name is typed.
    typing: bool,
    /// The look around, while it runs.
    _scan: Option<Task<()>>,
}

/// The list of networks on the Wi-Fi step.
enum Nearby {
    NotLooked,
    Looking,
    Found(wifi_scan::Scan),
}

enum Attempt {
    None,
    Running {
        ssid: String,
        started: Instant,
    },
    Joined {
        ssid: String,
        address: Option<String>,
    },
    Failed {
        title: String,
        detail: String,
    },
}

impl Setup {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_backend(Backend::from_env(), window, cx)
    }

    #[cfg(any(target_os = "linux", target_os = "macos", desktop_owner))]
    fn can_close(&self) -> bool {
        #[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
        if self.lan_backup.as_ref().is_some_and(|page| page.busy()) {
            return false;
        }
        self.backend == Backend::Simulated
            || (!self.install.running
                && !self.copying_stock()
                && !self.flashing_stock_fw()
                && !self.maintain.run.running
                && !self.upgrade.as_ref().is_some_and(|g| g.network == upgrade::Network::Joining)
                && !matches!(
                    self.handset,
                    Some(
                        handset::Page::Installing(_)
                            | handset::Page::MovingSystem(_)
                            | handset::Page::Converting(_)
                    )
                )
                && !matches!(self.wifi.attempt, Attempt::Running { .. }))
    }

    fn with_backend(backend: Backend, window: &mut Window, cx: &mut Context<Self>) -> Self {
        #[cfg(any(target_os = "linux", target_os = "macos", desktop_owner))]
        if backend == Backend::Usb || cfg!(target_os = "macos") {
            let view = cx.weak_entity();
            window.on_window_should_close(cx, move |_, cx| {
                view.upgrade().is_none_or(|view| view.read(cx).can_close())
            });
        }
        // Restore tab navigation when moving between the Plugins list and
        // the app guide removes the previously focused button.
        cx.on_focus_lost(window, |this, window, cx| {
            if this.flow == Some(Flow::Plugins) && this.gear.is_none() {
                window.focus(&this.focus, cx);
            }
        })
        .detach();
        let watch = cx.spawn(async move |this, cx| loop {
            // the first screen only: a look opens the Hub, which would get in the way of the
            // Wi-Fi write, and the later steps know the Hub already
            let Ok(looking) = this.update(cx, |this, _| this.looks_on_usb()) else {
                return;
            };
            if looking {
                let detection = cx
                    .background_executor()
                    .spawn(async move {
                        let _usb = stock_fw_ui::usb_turn();
                        backend.look()
                    })
                    .await;
                let still_open = this.update(cx, |this, cx| {
                    if !this.looks_on_usb() {
                        return;
                    }
                    let was_found = matches!(this.detection, Detection::Found(_));
                    if matches!(detection, Detection::Found(_)) && !was_found {
                        this.found_count += 1;
                    }
                    match (&detection, this.looking_since) {
                        (Detection::Looking, None) => this.looking_since = Some(Instant::now()),
                        (Detection::Looking, Some(_)) => {}
                        _ => this.looking_since = None,
                    }
                    #[cfg(desktop_owner)]
                    let reset = match (&this.detection, &detection) {
                        (Detection::Found(a), Detection::Found(b)) => {
                            a.unit != b.unit
                                || owner_files::supported(a) != owner_files::supported(b)
                        }
                        (Detection::Found(_), _) | (_, Detection::Found(_)) => true,
                        _ => false,
                    };
                    #[cfg(desktop_owner)]
                    let changed = this.found()
                        != match &detection {
                            Detection::Found(hub) => Some(hub),
                            _ => None,
                        };
                    this.detection = detection;
                    #[cfg(desktop_owner)]
                    if this.flow.is_none()
                        && this.start_choice.is_none()
                        && (changed || this.start_scan.idle())
                    {
                        this.scan_start(cx);
                    }
                    #[cfg(desktop_owner)]
                    if reset && this.flow == Some(Flow::Install) {
                        this.reset_owner(cx);
                    }
                    cx.notify();
                });
                if still_open.is_err() {
                    return;
                }
            }
            cx.background_executor().timer(LOOK_EVERY).await;
        });
        let mut setup = Self {
            #[cfg(target_os = "android")]
            mobile: mobile::State::load(cx),
            backend,
            flow: None,
            managing: false,
            #[cfg(desktop_owner)]
            start_choice: None,
            #[cfg(desktop_owner)]
            start_scan: Default::default(),
            #[cfg(desktop_owner)]
            managed_hub: None,
            gear: None,
            gear_demo: None,
            gear_start: false,
            #[cfg(target_os = "linux")]
            usb_page: linux::UsbPage::Closed,
            upgrade: None,
            handset: None,
            handset_image: None,
            handset_progress: None,
            handset_last: None,
            handset_notes: Vec::new(),
            #[cfg(windows)]
            rndis_busy: false,
            #[cfg(windows)]
            rndis_note: None,
            #[cfg(windows)]
            rndis_log: None,
            #[cfg(factory_install)]
            handset_key: None,
            remote_review: handset::Review::default(),
            step: CONNECT,
            detection: Detection::Looking,
            found_count: 0,
            looking_since: Some(Instant::now()),
            focus: cx.focus_handle(),
            wifi: WifiStep {
                ssid: cx.new(|cx| TextField::new("Network name", "Your Wi-Fi's name", cx)),
                password: cx.new(|cx| TextField::new("Password", "Its password", cx).password()),
                open_network: false,
                show_password: false,
                changing: false,
                form_error: None,
                attempt: Attempt::None,
                nearby: Nearby::NotLooked,
                typing: false,
                _scan: None,
            },
            install: InstallStep::default(),
            install_unit: None,
            lan_install: None,
            lan_stock: None,
            #[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
            lan_backup: None,
            stock_backup: None,
            stock_fw: None,
            backup_approval: None,
            backup_rehearsal: None,
            #[cfg(desktop_owner)]
            owner: Default::default(),
            #[cfg(desktop_pick)]
            owner_pick: Default::default(),
            missing_stock_key: false,
            narrow: false,
            old_setup: None,
            maintain: MaintainStep::new(cx),
            plugins: plugins::PluginStep::new(cx),
            login: hng_desktop::account_form::Form::new(cx),
            accounts: Default::default(),
            ram: Default::default(),
            remotes: remotes::RemotesStep::new(cx),
            _watch: watch,
            _work: Vec::new(),
        };
        #[cfg(any(windows, target_os = "linux"))]
        follow_system_look(backend, window, cx);
        if backend == Backend::Simulated {
            #[cfg(target_os = "android")]
            if let Some(example) = mobile::example() {
                setup.open_on(&example, window, cx);
            }
            if let Some(state) = std::env::var_os("HNG_DEMO") {
                setup.open_on(&state.to_string_lossy(), window, cx);
            }
        }
        setup
    }

    /// `HNG_DEMO=<state>`, with the simulated Hub only: opens on one state of the screens, for
    /// screenshots. The results go through the same code as real ones.
    fn open_on(&mut self, state: &str, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
        if state == "lan-backup" && self.backend == Backend::Simulated {
            self.open_lan(window, cx);
            return;
        }
        if state.starts_with("handset-") {
            self.handset_demo(state);
            return;
        }
        if state.starts_with("start")
            || state.starts_with("update")
            || state.starts_with("recover")
            || state.starts_with("plugins")
            || state.starts_with("remotes")
        {
            self.open_flow_demo(state, window, cx);
            return;
        }
        self.flow = Some(Flow::Install);
        self.missing_stock_key = cfg!(feature = "owner-setup") && state == "owner-key-missing";
        if state == "connect-none" {
            // as if it had looked for half a minute already
            self.looking_since = Instant::now().checked_sub(Duration::from_secs(30));
            return;
        }
        let on_wifi = state == "wifi-keep" || state.starts_with("install") || state == "done";
        // (install-switching, install-kernel-incomplete: the switch running, and failed mid-write)
        let network = if on_wifi {
            Some("MyHomeWiFi".to_owned())
        } else {
            None
        };
        self.detection = Detection::Found(detect::simulated_hub(network));
        if state == "connect-old-fw" {
            if let Detection::Found(hub) = &mut self.detection {
                hub.system = System::Stock {
                    version: Some("4.15.330".to_owned()),
                    skin: Some(106),
                };
            }
        }
        self.found_count = 1;
        let fill = |this: &mut Self, ssid: &str, password: &str, cx: &mut Context<Self>| {
            this.wifi
                .ssid
                .update(cx, |field, cx| field.set_text(ssid, cx));
            this.wifi
                .password
                .update(cx, |field, cx| field.set_text(password, cx));
        };
        match state {
            "wifi" | "wifi-keep" | "wifi-pick-location" => self.go_to(WIFI, window, cx),
            "wifi-pick" => {
                fill(self, "MyHomeWiFi", "", cx);
                self.go_to(WIFI, window, cx);
            }
            "wifi-filled" => {
                fill(self, "MyHomeWiFi", "correct horse", cx);
                self.go_to(WIFI, window, cx);
            }
            "wifi-connecting" => {
                self.go_to(WIFI, window, cx);
                self.wifi.attempt = Attempt::Running {
                    ssid: "MyHomeWiFi".to_owned(),
                    started: Instant::now()
                        .checked_sub(Duration::from_secs(12))
                        .unwrap_or_else(Instant::now),
                };
            }
            "wifi-joined" => {
                self.go_to(WIFI, window, cx);
                self.wifi_done(Ok(detect::simulated_change("MyHomeWiFi")), cx);
            }
            "wifi-failed" => {
                fill(self, "MyHomeWiFi-5G", "correct horse", cx);
                self.go_to(WIFI, window, cx);
                self.wifi_done(Ok(detect::simulated_change("MyHomeWiFi-5G")), cx);
            }
            "wifi-not-joined" => {
                // what a stock Hub answers to a mistyped password
                fill(self, "MyHomeWiFi", "correct hrose", cx);
                self.go_to(WIFI, window, cx);
                self.wifi_done(
                    Err(WifiError::NotJoined {
                        ssid: "MyHomeWiFi".to_owned(),
                        refusal: hng_core::usb::UsbError::Refused {
                            what: "write /sys/wifi/connect at 0 of 74".to_owned(),
                            command: 0x03,
                            code: 0x00,
                        },
                    }),
                    cx,
                );
            }
            "install" => self.go_to(INSTALL, window, cx),
            "install-stock-remote" => {
                self.go_to(INSTALL, window, cx);
                self.remote_review = handset::Review::Stock("Ultimate".to_owned());
            }
            key if key.starts_with("install-backup") => {
                self.backup_rehearsal = Some(stock_backup::demo_case(key));
                self.old_setup = Some(OldSetup::Keep);
                self.go_to(INSTALL, window, cx);
            }
            "install-fresh" | "install-keep" => {
                self.old_setup = Some(if state == "install-keep" {
                    OldSetup::Keep
                } else {
                    OldSetup::StartFresh
                });
                self.go_to(INSTALL, window, cx);
            }
            "install-run" => {
                self.old_setup = Some(OldSetup::Keep);
                self.go_to(INSTALL, window, cx);
                self.begin_settings_backup(cx);
            }
            "install-running" => {
                self.go_to(INSTALL, window, cx);
                let mut phases = vec![PhaseState::Pending; PHASES.len()];
                let checks = if cfg!(feature = "owner-setup") {
                    [
                        "at 192.168.1.50",
                        "existing key found",
                        "owner access verified",
                    ]
                } else {
                    ["at 192.168.1.50", "made", "SSH open"]
                };
                for (i, summary) in checks.iter().enumerate() {
                    phases[i] = PhaseState::Done((*summary).to_owned());
                }
                phases[3] = PhaseState::Running;
                self.install = InstallStep {
                    phases,
                    running: true,
                    ..InstallStep::default()
                };
            }
            "install-switching" | "install-kernel-incomplete" => {
                self.old_setup = Some(OldSetup::Keep);
                self.go_to(INSTALL, window, cx);
                let mut phases = vec![PhaseState::Pending; PHASES.len()];
                for (i, summary) in [
                    "at 192.168.1.50",
                    "using harmony_owner_ed25519.pub",
                    "SSH open at 192.168.1.50",
                    "2.1 MB saved",
                ]
                .iter()
                .enumerate()
                {
                    phases[i] = PhaseState::Done((*summary).to_owned());
                }
                if state == "install-switching" {
                    phases[4] = PhaseState::Running;
                    self.install = InstallStep {
                        phases,
                        running: true,
                        doing: Arc::new(Mutex::new(Some(
                            "writing the kernel: keep the power on".to_owned(),
                        ))),
                        ..InstallStep::default()
                    };
                } else {
                    // the one stop that must not be passed over
                    phases[4] = PhaseState::Failed;
                    self.install = InstallStep {
                        phases,
                        stop: Some(install::system_stop(
                            &hng_core::hub::system::SystemError::KernelIncomplete {
                                code: "1".to_owned(),
                            },
                        )),
                        ..InstallStep::default()
                    };
                }
            }
            "install-deploying" => {
                self.old_setup = Some(OldSetup::StartFresh);
                self.go_to(INSTALL, window, cx);
                let mut phases = vec![PhaseState::Pending; PHASES.len()];
                for (i, summary) in [
                    "at 192.168.1.50",
                    "using harmony_owner_ed25519.pub",
                    "SSH open at 192.168.1.50",
                    "2.1 MB saved",
                    "Linux 6.18.65",
                ]
                .iter()
                .enumerate()
                {
                    phases[i] = PhaseState::Done((*summary).to_owned());
                }
                phases[5] = PhaseState::Running;
                self.install = InstallStep {
                    phases,
                    running: true,
                    doing: Arc::new(Mutex::new(Some("copying hub_daemon".to_owned()))),
                    ..InstallStep::default()
                };
            }
            "done" | "done-fresh" | "matter-step" | "device-step" => {
                self.old_setup = Some(if state == "done" {
                    OldSetup::Keep
                } else {
                    OldSetup::StartFresh
                });
                self.install.setup = (state == "done").then(|| install::SetupDone::BroughtIn {
                    devices: 4,
                    activities: 3,
                    left_out: 147,
                    list: Some("backups/setup-import-192.168.1.50.txt".into()),
                });
                self.install.installed = Some(install::Installed {
                    address: "192.168.1.50".to_owned(),
                    version: Some(install::preview_version().to_owned()),
                    web_ui: Some("http://192.168.1.50:8089/".to_owned()),
                    remote_notice: if state == "done" {
                        let mut list = hng_core::hub::remotes::Remotes::default();
                        list.apply_rf_status(&serde_json::json!({"slots":[
                            {"slot":1,"active":true,"model":"ultimate_one","sw_version":"unknown"}
                        ]}));
                        remotes::firmware_notice(&list)
                    } else {
                        None
                    },
                });
                self.go_to(
                    match state {
                        "matter-step" => MATTER_STEP,
                        "device-step" => DEVICE_STEP,
                        _ => DONE,
                    },
                    window,
                    cx,
                );
            }
            _ => {}
        }
    }

    /// Poll only when idle on the start or USB selection page. The manual Linux
    /// diagnostics, remote checks, Wi-Fi and backup work each own their USB handle.
    fn looks_on_usb(&self) -> bool {
        if self.lan_install.is_some() || self.lan_stock.is_some() {
            return false;
        }
        #[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
        if self.lan_backup.is_some() {
            return false;
        }
        if self.stock_backup.is_some() || self.flashing_stock_fw() {
            return false;
        }
        #[cfg(target_os = "linux")]
        if !matches!(self.usb_page, linux::UsbPage::Closed) {
            return false;
        }
        !cfg!(feature = "upgrade-only")
            && self.handset.is_none()
            && ((self.flow.is_none()
                && !self.managing
                && (!cfg!(target_os = "linux") || cfg!(desktop_owner)))
                || (self.flow == Some(Flow::Install) && self.step == CONNECT))
    }

    fn found(&self) -> Option<&HubStatus> {
        match &self.detection {
            Detection::Found(status) => Some(status),
            _ => None,
        }
    }

    /// The network the Hub is on, with an address.
    fn hub_network(&self) -> Option<&Wifi> {
        self.found()?
            .wifi
            .as_ref()
            .filter(|wifi| wifi.is_connected())
    }

    fn go_to(&mut self, step: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        #[cfg(desktop_owner)]
        match step {
            INSTALL => self.check_owner(cx),
            WIFI | CONNECT => self.invalidate_check(),
            _ => {}
        }
        if step == WIFI {
            if self.hub_network().is_none() {
                self.wifi.changing = true;
            }
            if self.wifi_form_shown() {
                self.focus_wifi_form(window, cx);
                self.look_around(cx);
            }
        }
        cx.notify();
    }

    fn wifi_form_shown(&self) -> bool {
        match self.wifi.attempt {
            Attempt::Running { .. } | Attempt::Joined { .. } => false,
            Attempt::Failed { .. } => true,
            Attempt::None => self.wifi.changing || self.hub_network().is_none(),
        }
    }

    fn focus_wifi_form(&self, window: &mut Window, cx: &mut Context<Self>) {
        let empty = self.wifi.ssid.read(cx).text().is_empty();
        let field = if empty {
            &self.wifi.ssid
        } else {
            &self.wifi.password
        };
        window.focus(&field.read(cx).focus_handle(cx), cx);
    }

    /// Lists the 2.4 GHz networks near this computer, off the UI thread; once per visit to the
    /// form, and again on "Look again".
    fn look_around(&mut self, cx: &mut Context<Self>) {
        if matches!(self.wifi.nearby, Nearby::Looking | Nearby::Found(_)) {
            return;
        }
        self.wifi.nearby = Nearby::Looking;
        let backend = self.backend;
        self.wifi._scan = Some(cx.spawn(async move |this, cx| {
            let scan = cx
                .background_executor()
                .spawn(async move { backend.scan_wifi() })
                .await;
            this.update(cx, |this, cx| {
                // a name typed while the list was coming stays in view
                let typed = this.wifi.ssid.read(cx).text().to_owned();
                if let wifi_scan::Scan::Networks { rows, .. } = &scan {
                    if !typed.is_empty() && !rows.iter().any(|row| row.ssid == typed) {
                        this.wifi.typing = true;
                    }
                }
                this.wifi.nearby = Nearby::Found(scan);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// The list has rows to pick from (and the name field waits for "Another network").
    fn has_nearby_rows(&self) -> bool {
        matches!(
            &self.wifi.nearby,
            Nearby::Found(wifi_scan::Scan::Networks { rows, .. }) if !rows.is_empty()
        )
    }

    fn on_submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.gear.is_some() || self.stock_backup.is_some() || self.plugins.pebble.is_some() {
            return;
        }
        if self.handset.is_some() {
            return;
        }
        if matches!(
            self.flow,
            Some(Flow::Update | Flow::Recover | Flow::Plugins | Flow::Remotes)
        ) {
            if self.step == flows::HUB && self.upgrade.is_some() {
                // Never submit a Wi-Fi password or restart an upgrade on Enter.
                window.focus_next(cx);
            } else if self.step == flows::HUB {
                self.look_at_hub(cx);
            } else if self.step == flows::WORK {
                if self.show_login() {
                    self.login.next_field(window, cx);
                } else {
                    window.focus_next(cx)
                }
            }
            return;
        }
        if self.step == WIFI && self.wifi_form_shown() {
            self.connect(window, cx);
        }
    }

    /// Checks the form, then sends the settings off the UI thread.
    fn connect(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.wifi.attempt, Attempt::Running { .. }) {
            return;
        }
        let ssid = self.wifi.ssid.read(cx).text().to_owned();
        let (password, encryption) = if self.wifi.open_network {
            (String::new(), Encryption::Open)
        } else {
            (
                self.wifi.password.read(cx).text().to_owned(),
                Encryption::Wpa2Psk,
            )
        };
        let credentials = match Credentials::new(&ssid, &password, encryption) {
            Ok(credentials) => credentials,
            Err(problem) => {
                self.wifi.form_error = Some(sentence(&problem.to_string()));
                cx.notify();
                return;
            }
        };
        drop(password);
        self.wifi.form_error = None;
        self.wifi.attempt = Attempt::Running {
            ssid,
            started: Instant::now(),
        };
        let backend = self.backend;
        let selected = self.found().and_then(|hub| hub.unit);
        let attempt = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { backend.set_wifi(&credentials, selected) })
                .await;
            this.update(cx, |this, cx| this.wifi_done(result, cx)).ok();
        });
        let clock = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let running = this.update(cx, |this, cx| {
                cx.notify();
                matches!(this.wifi.attempt, Attempt::Running { .. })
            });
            if !matches!(running, Ok(true)) {
                return;
            }
        });
        self._work = vec![attempt, clock];
        cx.notify();
    }

    fn wifi_done(&mut self, result: Result<WifiChange, WifiError>, cx: &mut Context<Self>) {
        self.wifi.attempt =
            match result {
                Ok(change) => {
                    let shown = shown_network(&change.requested);
                    match change.outcome {
                    Outcome::Connected => {
                        let address = change.wifi.as_ref().and_then(|w| w.address.clone());
                        if let Detection::Found(status) = &mut self.detection {
                            status.wifi = change.wifi;
                        }
                        // the password has done its work: it leaves the screen and memory
                        self.wifi.password.update(cx, |field, cx| field.set_text("", cx));
                        self.wifi.changing = false;
                        Attempt::Joined {
                            ssid: change.requested,
                            address,
                        }
                    }
                    Outcome::Failed => Attempt::Failed {
                        title: format!("Your Hub could not join {shown}"),
                        detail: change
                            .wifi
                            .and_then(|w| w.last_error)
                            .map(|e| format!("The Hub says: {e}. "))
                            .unwrap_or_default()
                            + "Check the password, and that this is a 2.4 GHz network. The Hub \
                               kept its previous settings.",
                    },
                    Outcome::NoAddress => Attempt::Failed {
                        title: format!("Your Hub did not get an address on {shown}"),
                        detail: "It may still join. Check the network name and the password, \
                                 and try again."
                            .to_owned(),
                    },
                }
                }
                // the stock firmware refuses settings it cannot join with: the password, mostly
                Err(WifiError::NotJoined { ssid, .. }) => Attempt::Failed {
                    title: format!("Your Hub could not join {}", shown_network(&ssid)),
                    detail: "The usual cause is the password: letters are case-sensitive, and \
                             Show lets you check it. Also check that this is a 2.4 GHz network \
                             and that the Hub is not far from the router."
                        .to_owned(),
                },
                Err(error) => Attempt::Failed {
                    title: "The settings did not reach the Hub".to_owned(),
                    detail: detect::wifi_error_text(&error),
                },
            };
        cx.notify();
    }
}

impl Setup {
    fn gear_session(&self) -> Option<&hng_core::hub::plugins::Session> {
        if self.step != flows::WORK || self.accounts.open() {
            return None;
        }
        match self.flow {
            Some(Flow::Plugins)
                if !self.plugins.matter_direct
                    && self.plugins.busy.is_none()
                    && self.plugins.device.is_none()
                    && self.plugins.connect.is_none()
                    && self.plugins.matter.is_none() =>
            {
                self.plugins.session.as_ref()
            }
            Some(Flow::Remotes) if self.remotes.busy.is_none() => self.remotes.session.as_ref(),
            _ => None,
        }
        .filter(|s| s.signed_in())
    }
    fn show_gear(&mut self, cx: &mut Context<Self>) {
        use hng_desktop::equipment::{Area, Event, Link, Panel};
        let Some(session) = self.gear_session().cloned() else {
            return;
        };
        let area = if self.flow == Some(Flow::Plugins) {
            Area::Devices
        } else {
            Area::Remotes
        };
        let link = if self.backend == Backend::Simulated {
            self.gear_demo.get_or_insert_with(||Link::preview(vec![
                serde_json::json!({"id":"1","name":"Living room TV","manufacturer":"Sony","model":"BRAVIA","type":"TV","controlPort":7,
                    "commands":[{"name":"Volume up"},{"name":"Power"},{"name":"Source"},{"name":"Up"},{"name":"Down"},{"name":"OK"},{"name":"HDMI1"},{"name":"HDMI2"}],
                    "inputSwitching":{"mode":"current","inputs":["TV","HDMI 1","HDMI 2","HDMI 3"],"open":"Source","next":"Down","previous":"Up","confirm":"OK","menuDelayMs":600,"stepDelayMs":250}}),
                serde_json::json!({"id":"2","name":"Apple TV","config":{"host":"192.0.2.43","port":0},"type":"plugin:apple-tv","plugin":"apple-tv","commands":[{"name":"Play"},{"name":"Pause"},{"name":"Home"}]})
            ],vec!["apple-tv".into(),hng_core::hub::plugins::PS3_BD_REMOTE_ID.into()]).with_activities(vec![
                serde_json::json!({"id":"1","name":"Watch TV","type":"Custom","icon":"Default","order":1,"deviceIds":["1"],"startSequence":[{"type":"Command","deviceId":"1","command":"Power"}],"stopSequence":[{"type":"Command","deviceId":"1","command":"Power"}],"inputTargets":{"1":"TV"}}),
                serde_json::json!({"id":"2","name":"Stream a movie","type":"Custom","icon":"Default","order":2,"deviceIds":["1","2"],"startSequence":[{"type":"Command","deviceId":"1","command":"Power"},{"type":"Command","deviceId":"1","command":"HDMI2"}],"stopSequence":[{"type":"Command","deviceId":"1","command":"Power"}],"inputTargets":{"1":"HDMI 2"}})
            ], &[("1","TV")])).clone()
        } else {
            Link::setup(session.clone())
        };
        let panel = cx.new(|cx| Panel::new(link, area, true, session.host.as_str().to_owned(), cx));
        cx.subscribe(&panel, move |this, entity, _: &Event, cx| {
            if this.gear.as_ref() != Some(&entity) {
                return;
            }
            this.gear = None;
            if this.gear_session().is_none_or(|s| s.host != session.host) {
                cx.notify();
                return;
            }
            if this.flow == Some(Flow::Plugins) {
                if let Some((installed, entries)) = entity.read(cx).snapshot() {
                    this.plugins.entries = entries;
                    this.plugins.on_hub = Some(installed);
                }
            } else if let Some(hands) = entity.read(cx).demo_remotes() {
                this.remotes.remotes = hands;
            }
            cx.notify()
        })
        .detach();
        self.gear = Some(panel);
        self.gear_start = false;
        cx.notify()
    }
}
impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.window_page(window, cx).into_any_element();
        #[cfg(target_os = "linux")]
        let can_close = self.backend != Backend::Usb || self.can_close();
        #[cfg(not(target_os = "linux"))]
        let can_close = true;
        div()
            .size_full()
            .text_color(theme::text())
            .font_family(ui_font::family(cx))
            .child(window_frame::frame(self.window_title(), can_close, page, window))
    }
}
impl Setup {
    fn window_title(&self) -> &'static str {
        if self.backend == Backend::Simulated {
            "Harmony-NG Setup Preview"
        } else {
            "Harmony-NG Setup"
        }
    }

    fn window_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = window_frame::content_size(window);
        #[cfg(target_os = "android")]
        self.refresh_awake();
        self.narrow = room.width < px(NARROW_BELOW);
        self.check_expiry(cx);
        // The Hub picker focuses its address field. Once that field leaves
        // the tree its handle can still be alive, swallowing the first Tab.
        if self.flow == Some(Flow::Plugins)
            && self.step != flows::HUB
            && self
                .maintain
                .address
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        {
            window.focus(&self.focus, cx);
        }
        self.remotes.viewport_h = f32::from(room.height);
        if self.gear_session().is_none() {
            self.gear = None
        } else if self.gear_start {
            self.show_gear(cx)
        }
        let body = match (self.flow, self.step) {
            _ if self.stock_backup.is_some() => self.stock_backup_view(cx),
            _ if self.stock_fw.is_some() => self.stock_fw_view(cx),
            _ if self.gear.is_some() => self.gear.clone().unwrap().into_any_element(),
            #[cfg(target_os = "linux")]
            _ if !matches!(self.usb_page, linux::UsbPage::Closed) => self.usb_screen(cx),
            _ if self.handset.is_some() => self.handset_view(cx),
            (Some(Flow::Update), flows::FINISHED..) => self.upgrade_page(cx),
            (Some(Flow::Plugins | Flow::Remotes), flows::HUB) if self.upgrade.is_some() => {
                self.upgrade_connect(window, cx)
            }
            (None, _) => self.start_screen(cx).into_any_element(),
            (Some(Flow::Install), CONNECT) => self.connect_step(cx).into_any_element(),
            (Some(Flow::Install), WIFI) => self.wifi_step(window, cx).into_any_element(),
            (Some(Flow::Install), INSTALL) => self
                .install_step(room.width < px(900.), cx)
                .into_any_element(),
            (Some(Flow::Install), MATTER_STEP | DEVICE_STEP) => self.optional_step(cx),
            (Some(Flow::Install), _) => self.done_step(cx).into_any_element(),
            (Some(flow), flows::HUB) => self.hub_step(flow, cx).into_any_element(),
            (Some(Flow::Plugins), flows::WORK) => self.plugins_step(cx),
            (Some(Flow::Plugins), _) => self.plugins_done(cx).into_any_element(),
            (Some(Flow::Remotes), _) => {
                self.remotes_step(f32::from(room.width), cx)
            }
            (Some(flow), flows::WORK) => self.work_step(flow, cx),
            (Some(_), _) => self.finished_step(cx).into_any_element(),
        };
        div()
            .key_context("Setup")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_submit))
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, cx| window.focus_prev(cx)))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::canvas())
            .text_color(theme::text())
            .text_size(px(15.0))
            .when(self.gear.is_none(), |v| {
                v.child(top_bar(
                    self.upgrade
                        .as_ref()
                        .map_or(self.flow.filter(|_| self.handset.is_none()), |_| {
                            Some(Flow::Update)
                        }),
                    self.upgrade
                        .as_ref()
                        .map_or(self.step, |g| g.stage as usize),
                    (self.backend == Backend::Simulated).then_some(
                        if cfg!(target_os = "android") {
                            "Lab"
                        } else if self.narrow {
                            "Simulated Hub"
                        } else {
                            "Preview · Simulated Hub"
                        },
                    ),
                    self.plugins.after_install,
                    self.accounts.open(),
                    self.plugins.matter_direct || self.plugins.matter.is_some(),
                    self.plugins.pebble.as_ref().map(pebble::Guide::step),
                ))
            })
            .child(body)
    }
}

/// A screen of the wizard: the illustration, the question with its help line and content,
/// and the buttons at the bottom.
fn step_layout(
    narrow: bool,
    illustration: impl IntoElement,
    question: impl Into<SharedString>,
    help: impl Into<SharedString>,
    content: impl IntoElement,
    footer: impl IntoElement,
) -> impl IntoElement {
    let help = help.into();
    let question: SharedString = question.into();
    div()
        .flex_1()
        // no taller than the window below the top bar: the content column scrolls instead
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .px(px(if cfg!(target_os = "android") {
            16.0
        } else {
            32.0
        }))
        .py(px(if cfg!(target_os = "android") {
            12.0
        } else {
            18.0
        }))
        .child(
            div()
                .flex_1()
                // as with the width below: lets the row be shorter than the column, which scrolls
                .min_h(px(0.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(36.0))
                // Leave room for the content when the illustration is visible.
                .when(!narrow, |row| row.child(illustration))
                .child(key_scroll::StepBody(
                    div()
                        .py(px(8.0))
                        .flex()
                        .flex_col()
                        .gap(px(if cfg!(target_os = "android") {
                            12.
                        } else {
                            16.
                        }))
                        .child(
                            div()
                                .text_size(px(if cfg!(target_os = "android") {
                                    22.
                                } else {
                                    28.
                                }))
                                .font_weight(FontWeight::SEMIBOLD)
                                .children(android_node(&question, AndroidRole::Heading))
                                .child(question),
                        )
                        .when(!help.is_empty(), |v| {
                            v.child(
                                div()
                                    .text_color(theme::text_variant())
                                    .line_height(px(22.0))
                                    .children(android_node(&help, AndroidRole::Text))
                                    .child(help),
                            )
                        })
                        .child(content),
                )),
        )
        .child(footer)
}

/// Subtle uppercase section eyebrow for grouping cards on dense screens.
pub(crate) fn section_eyebrow(label: &'static str) -> impl IntoElement {
    div()
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::text_variant())
        .child(label)
}

/// Back on the left, the way forward on the right.
fn footer(back: Option<AnyElement>, forward: impl IntoElement) -> impl IntoElement {
    div()
        // keeps its height when the step above scrolls
        .flex_none()
        .mt(px(if cfg!(target_os = "android") {
            6.0
        } else {
            10.0
        }))
        .pt(px(if cfg!(target_os = "android") {
            10.0
        } else {
            16.0
        }))
        .border_t_1()
        .border_color(theme::divider())
        .flex()
        .when(cfg!(target_os = "android"), |v| v.flex_wrap().gap_2())
        .justify_between()
        .items_center()
        .child(back.unwrap_or_else(|| div().into_any_element()))
        .child(forward)
}

/// The flow's title, "Step n of m", and one segment per step; the app's name alone on the start
/// screen.
fn top_bar(
    flow: Option<Flow>,
    step: usize,
    preview: Option<&'static str>,
    after_install: bool,
    accounts: bool,
    matter: bool,
    pebble: Option<usize>,
) -> impl IntoElement {
    let (flow, step) = if after_install && flow == Some(Flow::Plugins) {
        (
            Some(Flow::Install),
            if matter { MATTER_STEP } else { DEVICE_STEP },
        )
    } else {
        (flow, step)
    };
    let step = pebble.unwrap_or(step);
    let (title, steps): (_, &[&str]) = if pebble.is_some() {
        ("Pebble smartwatch", &["Watch app", "Phone settings"])
    } else if accounts {
        ("Hub access", &["Hub", "Account"])
    } else if matter && flow == Some(Flow::Plugins) {
        ("Matter", &["Hub", "Bridge", "Home app"])
    } else {
        (
            flow.map_or(
                concat!("Harmony-NG Setup  ·  ", env!("HNG_SETUP_DISPLAY_VERSION")),
                |f| {
                    if cfg!(target_os = "android") && f == Flow::Install {
                        "Set up Hub"
                    } else {
                        f.title()
                    }
                },
            ),
            flow.map_or(&[], Flow::steps),
        )
    };
    let show_version = flow.is_none() && pebble.is_none() && !accounts;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .px(px(if cfg!(target_os = "android") {
            16.0
        } else {
            32.0
        }))
        .pt(px(if cfg!(target_os = "android") {
            10.0
        } else {
            16.0
        }))
        .pb(px(if cfg!(target_os = "android") {
            10.0
        } else {
            14.0
        }))
        .bg(theme::bar())
        .border_b_1()
        .border_color(theme::divider())
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(logo_mark())
                        .child(
                            div()
                                .text_size(px(if cfg!(target_os = "android") {
                                    16.0
                                } else {
                                    19.0
                                }))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if show_version {
                                    "Harmony-NG Setup"
                                } else {
                                    title
                                }),
                        )
                        .when(show_version, |row| {
                            row.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(theme::card())
                                    .border_1()
                                    .border_color(theme::border_subtle())
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_variant())
                                    .child(concat!("v", env!("HNG_SETUP_DISPLAY_VERSION"))),
                            )
                        }),
                )
                .when_some(
                    preview.filter(|_| !cfg!(target_os = "android") || steps.is_empty()),
                    |row, label| {
                        row.child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded_full()
                                .bg(theme::warning_container())
                                .border_1()
                                .border_color(Rgba {
                                    a: 0.35,
                                    ..theme::warning()
                                })
                                .text_color(theme::warning())
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(label),
                        )
                    },
                )
                .when(!steps.is_empty(), |row| {
                    row.child(
                        div()
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded_full()
                            .bg(theme::card())
                            .border_1()
                            .border_color(theme::border_subtle())
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_variant())
                            .child(format!("Step {} of {}", step + 1, steps.len())),
                    )
                }),
        )
        .when(!steps.is_empty(), |bar| {
            bar.child(
                div()
                    .flex()
                    .gap_2()
                    .children(steps.iter().enumerate().map(|(i, name)| {
                        let completed = i < step;
                        let active = i == step;
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().h(px(4.0)).rounded_full().bg(if completed {
                                theme::live()
                            } else if active {
                                theme::primary()
                            } else {
                                theme::key_raised()
                            }))
                            .when(!cfg!(target_os = "android") || steps.len() <= 3, |bar| {
                                bar.child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(if active {
                                            theme::primary()
                                        } else if completed {
                                            theme::text()
                                        } else {
                                            theme::text_variant()
                                        })
                                        .child(*name),
                                )
                            })
                    })),
            )
        })
}

/// A small round mark in the accent colour: the app's identity until there is a real logo.
fn logo_mark() -> impl IntoElement {
    div()
        .size(px(30.0))
        .rounded_full()
        .bg(theme::primary_container())
        .border_1()
        .border_color(Rgba {
            a: 0.45,
            ..theme::primary()
        })
        .flex()
        .items_center()
        .justify_center()
        .child(div().size(px(10.0)).rounded_full().bg(theme::primary()))
}

impl Setup {
    #[cfg(all(not(feature = "upgrade-only"), any(test, not(target_os = "android"))))]
    fn start_lan_install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.begin(Flow::Install, window, cx);
        self.open_lan_install(window, cx);
    }

    fn open_lan_install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ip = cx.new(|cx| TextField::new("Hub IPv4 address", "192.168.1.50", cx));
        let serial = cx.new(|cx| {
            TextField::new("Factory serial", if cfg!(desktop_owner) {
                "Leave blank to detect a Pro 2400"
            } else {
                "14 digits, hyphen, 6 digits"
            }, cx).password()
        });
        if self.backend == Backend::Simulated {
            ip.update(cx, |f, cx| f.set_text("192.168.1.50", cx));
            serial.update(cx, |f, cx| f.set_text("00000000000000-000001", cx));
        }
        window.focus(&ip.read(cx).focus_handle(cx), cx);
        self.lan_stock = None;
        self.lan_install = Some(LanConnect {
            ip,
            serial,
            probing: false,
            error: None,
        });
        #[cfg(desktop_owner)]
        self.reset_owner(cx);
        cx.notify();
    }

    fn probe_lan_install(&mut self, model: &'static str, cx: &mut Context<Self>) {
        let Some(lan) = &mut self.lan_install else {
            return;
        };
        if lan.probing {
            return;
        }
        let ip = lan.ip.read(cx).text().to_owned();
        let serial = lan.serial.read(cx).text().to_owned();
        let field = lan.ip.clone();
        #[cfg(desktop_owner)]
        let owner = self.owner.key.clone().zip(self.owner.hosts.clone());
        #[cfg(not(desktop_owner))]
        let owner = None;
        #[cfg(desktop_owner)]
        let generation = self.owner.generation.clone();
        lan.probing = true;
        lan.error = None;
        self.lan_stock = None;
        let backend = self.backend;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let requested = (ip.clone(), serial.clone());
            let result = cx
                .background_executor()
                .spawn(async move { backend.probe_stock_lan(&ip, &serial, model, owner) })
                .await;
            let _ = this.update(cx, |view, cx| {
                if let Some(lan) = &mut view.lan_install {
                    if lan.ip != field { return; }
                    lan.probing = false;
                    #[cfg(desktop_owner)]
                    if !std::sync::Arc::ptr_eq(&generation, &view.owner.generation) {
                        cx.notify();
                        return;
                    }
                    if lan.ip.read(cx).text() != requested.0 || lan.serial.read(cx).text() != requested.1 {
                        cx.notify();
                        return;
                    }
                    match result {
                        Ok(stock) => {
                            lan.error = None;
                            view.lan_stock = Some(stock);
                        }
                        Err(err) => {
                            lan.error = Some(err);
                            view.lan_stock = None;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn connect_step(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(lan) = &self.lan_install {
            let confirmed = self.lan_stock.as_ref().filter(|stock| {
                let serial = lan.serial.read(cx).text().trim();
                lan.ip.read(cx).text().trim() == stock.ip.to_string()
                    && ((serial.is_empty() && stock.model == "Pro 2400")
                        || hng_core::hub::unit_id::UnitId::from_serial(serial) == Some(stock.unit))
            });
            let ready = confirmed.is_some() && !lan.probing && !self.missing_stock_key;
            let mut content = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(field_label("Hub IPv4 address"))
                .child(lan.ip.clone())
                .child(field_label(if cfg!(desktop_owner) {
                    "Factory serial (optional for Pro 2400)"
                } else { "Factory serial from your records" }))
                .child(lan.serial.clone())
                .child(field_label(
                    "Confirm your Hub model to check it over the network",
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(secondary_button(
                            "lan-install-standard",
                            "Check Standard Hub",
                            cx,
                            |this, _, cx| this.probe_lan_install("standard", cx),
                        ))
                        .child(secondary_button(
                            "lan-install-pro",
                            "Check Pro 2400",
                            cx,
                            |this, _, cx| this.probe_lan_install("pro-2400", cx),
                        )),
                );
            #[cfg(desktop_owner)]
            if self.backend == Backend::Usb {
                content = content.child(self.owner_controls(cx));
            }
            if lan.probing {
                content = content.child(status_chip(
                    theme::primary(),
                    "Checking Hub over network…",
                    true,
                ));
            }
            if let Some(err) = &lan.error {
                content = content.child(problem_card(err.title.to_string(), err.detail.clone()));
            }
            if let Some(stock) = confirmed {
                let mut rows = vec![
                    ("Model", stock.model.to_owned()),
                    ("Address", stock.ip.to_string()),
                    ("Factory serial", "Verified".to_owned()),
                ];
                if let Some(fw) = &stock.firmware {
                    rows.push(("Firmware", fw.clone()));
                }
                content = content
                    .child(status_chip(
                        theme::live(),
                        &format!("Found: {} (LAN)", stock.model),
                        false,
                    ))
                    .child(details_card(rows));
            }
            content = content.child(div().flex().child(secondary_button(
                "use-usb-install",
                "Use USB instead",
                cx,
                |this, _, cx| {
                    this.lan_install = None;
                    this.lan_stock = None;
                    cx.notify();
                },
            )));
            return step_layout(
                self.narrow,
                hub_illustration(if confirmed.is_some() {
                    HubLook::Live
                } else if lan.probing {
                    HubLook::Searching
                } else {
                    HubLook::Idle
                }),
                "Connect to your Hub over the network",
                if cfg!(desktop_owner) {
                    "For a Pro 2400, enter the IP address and choose Check Pro 2400. Setup verifies the serial using your owner files and checks the model."
                } else {
                    "For a Harmony Pro 2400 (Ethernet) or a Hub whose USB does not appear. Enter its IPv4 address and factory serial, then confirm your model."
                },
                content,
                footer(
                    Some(
                        secondary_button("back", "Back", cx, |this, _, cx| this.go_start(cx))
                            .into_any_element(),
                    ),
                    primary_button("continue", "Continue", ready, cx, |this, window, cx| {
                        this.go_to(WIFI, window, cx)
                    }),
                ),
            )
            .into_any_element();
        }
        let found = self.found().is_some();
        let stock = matches!(self.found().map(|s| &s.system), Some(System::Stock { .. }));
        let ready = stock && !self.missing_stock_key;
        let content = self.detection_view();
        #[cfg(any(not(desktop_owner), factory_install))]
        let content = if let Some(fw_card) = self.stock_fw_notice_card(cx) {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(content)
                .child(fw_card)
                .into_any_element()
        } else {
            content
        };
        #[cfg(desktop_owner)]
        let ready = ready
            && (self.backend == Backend::Simulated
                || self.found().is_some_and(owner_files::supported));
        #[cfg(desktop_owner)]
        let content = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(content)
            .child(self.owner_controls(cx));
        // Only with the Hub's factory identity: the choice is remembered for that Hub, which is
        // how the install's phases find it.
        #[cfg(desktop_pick)]
        let content = match self.found().and_then(|h| h.unit).filter(|_| stock) {
            Some(unit) => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(content)
                .child(self.owner_pick_row(owner_pick::PickFor::Hub(Some(unit)), cx))
                .into_any_element(),
            None => content,
        };
        let content = if !cfg!(feature = "upgrade-only") {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(content)
                .child(div().flex().child(secondary_button(
                    "use-lan-install",
                    "Connect over network (Pro 2400 / Ethernet)",
                    cx,
                    |this, window, cx| this.open_lan_install(window, cx),
                )))
                .into_any_element()
        } else {
            content.into_any_element()
        };
        step_layout(
            self.narrow,
            hub_illustration(if found {
                HubLook::Live
            } else {
                HubLook::Searching
            }),
            if stock && cfg!(all(desktop_owner, not(factory_install))) && self.backend == Backend::Usb {
                "Check this Hub and your owner files"
            } else if stock && self.missing_stock_key {
                "Use the computer with your owner key"
            } else if found {
                "Is this the right Hub?"
            } else {
                "Plug in your Harmony Hub"
            },
            if stock && self.backend == Backend::Usb && cfg!(target_os = "android") {
                "Use the key and trusted SSH record for this Hub. Setup checks access after Wi-Fi and cannot unlock a factory Hub."
            } else if stock
                && cfg!(all(desktop_owner, not(factory_install)))
                && self.backend == Backend::Usb
            {
                "Logitech firmware doesn’t report owner access over USB. Choose the existing private key and trusted-hosts file on this computer. Setup can’t grant access to a factory Hub."
            } else if stock && self.missing_stock_key {
                "Setup couldn’t find a Harmony owner key on this computer. This Hub must already accept the key. Setup cannot unlock a factory Hub."
            } else if stock && cfg!(feature = "owner-setup") {
                "Connect only this Hub. Setup checks USB identity and trusted owner access, then pauses after the backup. It cannot grant access to a factory Hub."
            } else if stock && self.stock_fw_update_info().is_some() {
                "Update the Logitech firmware below first, then continue to Wi-Fi."
            } else if stock {
                "Check the firmware and network address. Keep only this Hub connected by USB."
            } else if found {
                "Setup needs a Hub running Logitech firmware. Return to the start screen to manage Harmony-NG."
            } else {
                "Use a micro-USB data cable. Setup will detect the Hub automatically."
            },
            content,
            footer(
                Some(
                    secondary_button("back", "Back", cx, |this, _, cx| this.go_start(cx))
                        .into_any_element(),
                ),
                primary_button("continue", "Check Wi-Fi", ready, cx, |this, window, cx| {
                    this.go_to(WIFI, window, cx)
                }),
            ),
        )
        .into_any_element()
    }

    fn detection_view(&self) -> AnyElement {
        match &self.detection {
            Detection::Looking => {
                let chip = status_chip(theme::primary(), "Looking for your Hub…", true);
                let waited = self
                    .looking_since
                    .is_some_and(|since| since.elapsed() >= LOOK_HELP_AFTER);
                if !waited {
                    return chip.into_any_element();
                }
                // what found the first Hub on 2026-12-10: patience, then the cable and the port
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(chip)
                    .child(notice_card(
                        theme::warning(),
                        "No Hub yet? Try these, one at a time",
                        "1. Wait half a minute: the Hub starts up before it shows here.\n\
                         2. Use another cable, one that can sync a phone: many micro-USB \
                         cables only charge, and the Hub lights up on those too.\n\
                         3. Plug it straight into this computer, not into a USB hub, a \
                         monitor or a keyboard.\n\
                         4. Unplug it, wait five seconds and plug it in again.",
                    ))
                    .into_any_element()
            }
            Detection::Problem { title, detail } => {
                problem_card(title.to_string(), detail.clone()).into_any_element()
            }
            Detection::Found(status) => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(status_chip(
                    theme::live(),
                    &format!("Found: {}", status.model.name()),
                    false,
                ))
                .child(found_card(status))
                .with_animation(
                    SharedString::from(format!("found-{}", self.found_count)),
                    Animation::new(Duration::from_millis(400)).with_easing(ease_in_out),
                    |this, delta| this.opacity(delta).mt(px(6.0 * (1.0 - delta))),
                )
                .into_any_element(),
        }
    }

    fn wifi_step(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let back = |cx: &mut Context<Self>| {
            Some(
                secondary_button("back", "Back", cx, |this, window, cx| {
                    this.go_to(CONNECT, window, cx)
                })
                .into_any_element(),
            )
        };
        let to_install = |enabled: bool, cx: &mut Context<Self>| {
            primary_button(
                "continue",
                if cfg!(desktop_owner) && self.backend == Backend::Usb {
                    "Verify owner access"
                } else {
                    "Review install"
                },
                enabled,
                cx,
                |this, window, cx| this.go_to(INSTALL, window, cx),
            )
        };
        if let Some(lan) = &self.lan_stock {
            return step_layout(
                self.narrow,
                hub_illustration(HubLook::Live),
                "Your Hub is on the network",
                "Connected over Ethernet / LAN. Your Hub keeps this address for the install.",
                details_card(vec![
                    ("Model", lan.model.to_owned()),
                    ("Address", lan.ip.to_string()),
                ]),
                footer(back(cx), to_install(true, cx)),
            )
            .into_any_element();
        }

        if let Attempt::Running { ssid, started } = &self.wifi.attempt {
            let seconds = started.elapsed().as_secs();
            return step_layout(
                self.narrow,
                hub_illustration(HubLook::Joining),
                format!("Connecting your Hub to {}", shown_network(ssid)),
                "The Hub tests the network before it switches to it. This takes up to 40 \
                 seconds; keep the Hub plugged in.",
                status_chip(
                    theme::primary(),
                    &format!("Waiting for the Hub… {seconds} s"),
                    true,
                ),
                footer(None, to_install(false, cx)),
            )
            .into_any_element();
        }

        if let Attempt::Joined { ssid, address } = &self.wifi.attempt {
            return step_layout(
                self.narrow,
                hub_illustration(HubLook::Live),
                format!("Your Hub is on {}", shown_network(ssid)),
                "It keeps this network from now on, also after a restart.",
                details_card(vec![
                    ("Wi-Fi", shown_network(ssid)),
                    (
                        "Address",
                        address.clone().unwrap_or_else(|| "none yet".to_owned()),
                    ),
                ]),
                footer(back(cx), to_install(true, cx)),
            )
            .into_any_element();
        }

        if !self.wifi_form_shown() {
            let wifi = self.hub_network().cloned();
            let network = wifi
                .as_ref()
                .and_then(|w| w.network.as_deref())
                .map(shown_network)
                .unwrap_or_default();
            let address = wifi.and_then(|w| w.address).unwrap_or_default();
            return step_layout(
                self.narrow,
                hub_illustration(HubLook::Live),
                format!("Your Hub is on {network}"),
                "Keep this network if your computer can reach the Hub. You can also choose another network.",
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(details_card(vec![
                        ("Wi-Fi", network.clone()),
                        ("Address", address),
                    ]))
                    .child(div().flex().child(secondary_button(
                        "another-network",
                        "Use another network",
                        cx,
                        |this, window, cx| {
                            this.wifi.changing = true;
                            this.focus_wifi_form(window, cx);
                            this.look_around(cx);
                            cx.notify();
                        },
                    ))),
                footer(back(cx), to_install(true, cx)),
            )
            .into_any_element();
        }

        let can_connect = !self.wifi.ssid.read(cx).text().is_empty();
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Idle),
            "Which Wi-Fi should your Hub use?",
            self.wifi_help(),
            self.wifi_form(window, cx),
            footer(
                back(cx),
                primary_button("connect", "Connect", can_connect, cx, |this, window, cx| {
                    this.connect(window, cx)
                }),
            ),
        )
        .into_any_element()
    }

    fn wifi_form(&self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut form = div().flex().flex_col().gap_3();
        if let Attempt::Failed { title, detail } = &self.wifi.attempt {
            form = form.child(problem_card(title.clone(), detail.clone()));
        }
        let typed = self.wifi.typing || !self.has_nearby_rows();
        form = form.child(self.nearby_list(cx));
        if typed {
            form = form
                .child(field_label("Network name"))
                .child(self.wifi.ssid.clone());
        }
        if !self.wifi.open_network {
            let shown = self.wifi.show_password;
            form = form.child(field_label("Password")).child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().child(self.wifi.password.clone()))
                    .child(secondary_button(
                        "show-password",
                        if shown { "Hide" } else { "Show" },
                        cx,
                        |this, _, cx| {
                            this.wifi.show_password = !this.wifi.show_password;
                            let masked = !this.wifi.show_password;
                            this.wifi
                                .password
                                .update(cx, |field, cx| field.set_masked(masked, cx));
                            cx.notify();
                        },
                    )),
            );
        }
        // a network picked in the list says itself whether it has a password
        form = form.when(typed, |form| {
            form.child(switch(
                "open-network",
                "This network has no password",
                self.wifi.open_network,
                cx,
                |this, cx| {
                    this.wifi.open_network = !this.wifi.open_network;
                    cx.notify();
                },
            ))
        });
        if let Some(problem) = &self.wifi.form_error {
            form = form.child(
                div()
                    .text_size(px(13.0))
                    .text_color(theme::error())
                    .child(problem.clone()),
            );
        }
        form
    }

    /// The words under the Wi-Fi step's question: with the list, what it holds.
    fn wifi_help(&self) -> &'static str {
        match &self.wifi.nearby {
            Nearby::Found(wifi_scan::Scan::Networks {
                rows,
                own_not_on_2_4,
            }) if !rows.is_empty() => {
                if *own_not_on_2_4 {
                    "The Hub only uses 2.4 GHz Wi-Fi. This computer is on a 5 GHz network, so \
                     that one isn't listed: your router may show its 2.4 GHz network under \
                     another name."
                } else {
                    "The Hub only uses 2.4 GHz Wi-Fi. These are the 2.4 GHz networks this \
                     computer hears."
                }
            }
            _ => {
                "The Hub only uses 2.4 GHz Wi-Fi. If your router has a separate 2.4 GHz \
                 network, pick that one."
            }
        }
    }

    /// The networks near this computer the Hub could use, as rows to pick; or why there are
    /// none. Nothing on a system without a list (the name field is enough there).
    fn nearby_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let note = |text: String| {
            div()
                .text_size(px(13.0))
                .line_height(px(19.0))
                .text_color(theme::text_variant())
                .child(text)
        };
        let look_again = |cx: &mut Context<Self>| {
            secondary_button("look-again", "Look again", cx, |this, _, cx| {
                this.wifi.nearby = Nearby::NotLooked;
                this.look_around(cx);
            })
        };
        let scan = match &self.wifi.nearby {
            Nearby::NotLooked | Nearby::Found(wifi_scan::Scan::Unavailable) => {
                return div().into_any_element()
            }
            Nearby::Looking => {
                return status_chip(
                    theme::primary(),
                    "Looking for 2.4 GHz networks near this computer…",
                    true,
                )
                .into_any_element()
            }
            Nearby::Found(scan) => scan,
        };
        match scan {
            wifi_scan::Scan::Networks { rows, .. } if !rows.is_empty() => {
                let hub_on = self
                    .found()
                    .and_then(|status| status.wifi.as_ref())
                    .and_then(|wifi| wifi.network.clone());
                let picked = self.wifi.ssid.read(cx).text().to_owned();
                let mut list = div().flex().flex_col().gap_1();
                for (index, row) in rows.iter().enumerate() {
                    let chosen = !self.wifi.typing && row.ssid == picked;
                    list = list.child(network_row(
                        index,
                        row,
                        shown_nearby(row, index, hub_on.as_deref()),
                        hub_on.as_deref() == Some(row.ssid.as_str()),
                        chosen,
                        cx,
                    ));
                }
                list.child(another_network_row(self.wifi.typing, cx))
                    .into_any_element()
            }
            wifi_scan::Scan::Networks { .. } => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(note(
                    "This computer hears no 2.4 GHz network. Type your network's name below, \
                     or move closer to the router and look again."
                        .to_owned(),
                ))
                .child(div().flex().child(look_again(cx)))
                .into_any_element(),
            wifi_scan::Scan::LocationOff => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(note(
                    "Windows shows nearby networks to apps only when location access is on. \
                     Turn on \"Let desktop apps access your location\" to pick from a list, or \
                     type your network's name below."
                        .to_owned(),
                ))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(secondary_button(
                            "location-settings",
                            "Open location settings",
                            cx,
                            |_, _, _| wifi_scan::open_location_settings(),
                        ))
                        .child(look_again(cx)),
                )
                .into_any_element(),
            wifi_scan::Scan::NoWifi => note(
                "This computer has no Wi-Fi to look around with: type your network's name."
                    .to_owned(),
            )
            .into_any_element(),
            wifi_scan::Scan::Failed(problem) => note(format!(
                "The list of networks is not available ({problem}): type your network's name."
            ))
            .into_any_element(),
            wifi_scan::Scan::Unavailable => div().into_any_element(),
        }
    }

    /// The Hub to install, once it is on Wi-Fi or confirmed over LAN and the old setup question is answered.
    fn install_target(&self) -> Option<install::Target> {
        let old_setup = self.old_setup?;
        if let Some(lan) = &self.lan_stock {
            return Some(install::Target {
                medium: install::Medium::Lan,
                lan_model: Some(lan.model),
                unit: Some(lan.unit),
                address: lan.ip.to_string(),
                old_setup,
                resume: lan.switched_618,
                switched_618: lan.switched_618,
                relocated_hosts: None,
            });
        }
        #[cfg(desktop_owner)]
        if self.backend == Backend::Usb && !owner_files::supported(self.found()?) {
            return None;
        }
        self.hub_network()
            .and_then(|wifi| wifi.address.clone())
            .map(|address| install::Target {
                medium: install::Medium::Usb,
                lan_model: None,
                unit: self.found().and_then(|hub| hub.unit),
                address,
                old_setup,
                resume: false,
                switched_618: false,
                relocated_hosts: None,
            })
    }

    fn on_install_network(&self) -> bool {
        self.lan_stock.is_some() || self.hub_network().is_some_and(|wifi| wifi.address.is_some())
    }

    /// Runs the phases one after the other, off the UI thread; stops at the first that fails.
    fn start_confirmed_install(
        &mut self,
        approval: stock_backup::Approval,
        cx: &mut Context<Self>,
    ) {
        if cfg!(feature = "upgrade-only") || self.stock_backup.is_some() {
            return;
        }
        let Some(mut target) = self.install_target() else {
            return;
        };
        if self.install.running {
            return;
        }
        if !approval.matches(&target, self.backend) {
            return;
        }
        self.backup_approval = Some(approval.clone());
        // Try again: the phases run again, each knowing its work done
        target.resume = target.switched_618
            || self
                .install
                .phases
                .iter()
                .zip(PHASES)
                .any(|(state, phase)| phase == Phase::Root && matches!(state, PhaseState::Done(_)));
        let doing = Arc::new(Mutex::new(None));
        self.install_unit = target.unit;
        self.install = InstallStep {
            list: &PHASES,
            phases: vec![PhaseState::Pending; PHASES.len()],
            running: true,
            stop: None,
            installed: None,
            setup: None,
            unconfirmed: false,
            doing: doing.clone(),
        };
        let backend = self.backend;
        // redraws the running phase's progress, which the phase writes from its own thread
        let tick = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let running = this.update(cx, |this, cx| {
                cx.notify();
                this.install.running
            });
            if !matches!(running, Ok(true)) {
                return;
            }
        });
        let task = cx.spawn(async move |this, cx| {
            for (i, phase) in PHASES.into_iter().enumerate() {
                let started = this.update(cx, |this, cx| {
                    this.install.phases[i] = PhaseState::Running;
                    cx.notify();
                });
                if started.is_err() {
                    return;
                }
                let on = target.clone();
                let approval = approval.clone();
                let shared = doing.clone();
                *shared.lock().unwrap_or_else(|e| e.into_inner()) = None;
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        install::run(backend, Some(&approval), phase, &on, &mut |words| {
                            *shared.lock().unwrap_or_else(|e| e.into_inner()) = Some(words)
                        })
                    })
                    .await;
                let go_on = this.update(cx, |this, cx| {
                    cx.notify();
                    match result {
                        Ok(ran) => {
                            this.install.phases[i] = PhaseState::Done(ran.summary);
                            if let Some((new_ip, pin)) = ran.relocated {
                                if let Ok(ip) = new_ip.parse::<std::net::Ipv4Addr>() {
                                    if let Some(lan) = &mut this.lan_stock {
                                        lan.ip = ip;
                                    }
                                }
                                target.address = new_ip;
                                target.relocated_hosts = Some(pin);
                            }
                            if ran.installed.is_some() {
                                this.install.installed = ran.installed;
                            }
                            if ran.setup.is_some() {
                                this.install.setup = ran.setup;
                            }
                            true
                        }
                        Err(stop) => {
                            this.install.phases[i] = PhaseState::Failed;
                            this.install.stop = Some(stop);
                            this.install.running = false;
                            false
                        }
                    }
                });
                if !matches!(go_on, Ok(true)) {
                    return;
                }
            }
            this.update(cx, |this, cx| {
                this.install.running = false;
                this.step = MATTER_STEP;
                this.account_after_install(cx);
                cx.notify();
            })
            .ok();
        });
        self._work = vec![task, tick];
        cx.notify();
    }

    fn install_step(&self, single_column: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let back = |cx: &mut Context<Self>| {
            Some(
                secondary_button("back", "Back", cx, |this, window, cx| {
                    this.go_to(WIFI, window, cx)
                })
                .into_any_element(),
            )
        };
        if self.lan_stock.is_none()
            && matches!(self.found().map(|s| &s.system), Some(System::HarmonyNg))
        {
            return step_layout(
                self.narrow,
                hub_illustration(HubLook::Live),
                "This Hub runs Harmony-NG already",
                "Go back to the start screen and choose Upgrade Harmony-NG to check for an update.",
                div(),
                footer(back(cx), div()),
            )
            .into_any_element();
        }
        #[cfg(desktop_owner)]
        if let Some(screen) = self.access_screen(cx) {
            return screen;
        }
        let target = self.backup_target();

        if self.install.running {
            return step_layout(
                self.narrow,
                hub_illustration(self.install.look()),
                "Installing Harmony-NG",
                "Keep the Hub plugged in and this window open. Each step is checked before the \
                 next one starts.",
                phase_list(&self.install, false),
                footer(
                    None,
                    primary_button("continue", "Continue", false, cx, |_, _, _| {}),
                ),
            )
            .into_any_element();
        }

        let resumed_618 = self.lan_stock.as_ref().is_some_and(|l| l.switched_618);
        if let Some(stop) = &self.install.stop {
            return step_layout(
                self.narrow,
                hub_illustration(if stop.urgent {
                    HubLook::Urgent
                } else {
                    HubLook::Stopped
                }),
                "The install stopped",
                if stop.urgent {
                    "The new kernel may be half written. Keep the Hub plugged in and powered, \
                     and press Try again now."
                } else {
                    "The steps after the one marked did not run."
                },
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(stop_card(stop, cx))
                    .child(phase_list(&self.install, true)),
                footer(
                    back(cx),
                    primary_button(
                        "try-again",
                        "Try again",
                        target.is_some(),
                        cx,
                        move |this, _, cx| {
                            if resumed_618 {
                                this.begin_resumed_618_install(cx);
                            } else {
                                this.begin_settings_backup(cx);
                            }
                        },
                    ),
                ),
            )
            .into_any_element();
        }

        // On a short phone a fixed warning and both choices can crowd out
        // the entire step. Keep the two navigation actions reachable and
        // let the rest scroll with the touchscreen advice.
        let compact = self.remotes.viewport_h < 716.;
        let inline_warning = cfg!(target_os = "android") && self.remotes.viewport_h < 600.;
        let inline_choices = inline_warning && self.remotes.viewport_h < 490.;
        let warning = || {
            notice_card(
                theme::warning(),
                if self.lan_stock.is_some() {
                    "Keep Ethernet connected and this computer awake"
                } else if cfg!(target_os = "android") {
                    "Keep USB connected and the screen awake"
                } else {
                    "Keep the USB data cable connected and this computer awake"
                },
                if cfg!(target_os = "android") {
                    "Power loss during installation can stop the Hub from starting."
                } else if cfg!(target_os = "linux") {
                    "Use a spare Hub. Linux installs are unverified. Losing power can leave the Hub unable to start."
                } else {
                    "Losing power while writing firmware can leave the Hub unable to start."
                },
            )
        };
        // On Linux both the touchscreen check and the import decision
        // should be visible before the owner can commit to installation.
        let beside = cfg!(target_os = "linux") && !single_column && !compact && self.on_install_network();
        let illustration = if beside {
            div()
                .id("remote-review")
                .w(px(280.0))
                .flex_none()
                .max_h_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_2()
                .when(self.remotes.viewport_h >= 740.0, |column| {
                    column.child(
                        div()
                            .flex()
                            .justify_center()
                            .child(hub_illustration(HubLook::Idle)),
                    )
                })
                .child(self.remote_review.card())
                .into_any_element()
        } else {
            hub_illustration(HubLook::Idle).into_any_element()
        };
        let fw_notice = self.stock_fw_notice_card(cx);
        let before = if self.on_install_network() {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .children(resumed_618.then(|| {
                    notice_card(
                        theme::live(),
                        "Linux 6.18 system ready",
                        format!(
                            "The system switch already finished. Continuing deploys Harmony-NG {} without changing your saved stock backups.",
                            hng_core::release::stable::PRO_VERSION
                        ),
                    )
                }))
                .children(fw_notice)
                .when(!beside, |v| v.child(self.remote_review.card()))
                .when(!compact || inline_choices, |v| {
                    v.child(old_setup_card(self.old_setup, compact, cx))
                })
                .into_any_element()
        } else {
            problem_card(
                "Your Hub is not on Wi-Fi".to_owned(),
                "The install reaches the Hub over your network. Go back and connect it.".to_owned(),
            )
            .into_any_element()
        };
        let lan_address = self.lan_stock.as_ref().map(|lan| lan.ip.to_string());
        let address = lan_address.as_deref()
            .or_else(|| self.hub_network().and_then(|w| w.address.as_deref()))
            .unwrap_or("your Hub");
        let minimal = cfg!(feature = "owner-setup") && self.remotes.viewport_h < 600.;
        step_layout(
            single_column || compact,
            illustration,
            if cfg!(target_os = "android") {
                "Back up Hub settings".to_owned()
            } else if resumed_618 {
                format!("Finish installing on {address}")
            } else {
                format!("Save settings from {address}")
            },
            if cfg!(target_os = "android") {
                format!("Save /cache and /data from {address} privately on this device. You can review the backup before installation.")
            } else if resumed_618 {
                "Linux 6.18 is already running on this Hub. Choose whether to import your Logitech setup or start fresh, then deploy Harmony-NG.".to_owned()
            } else if cfg!(desktop_owner) && self.backend == Backend::Usb {
                "Logitech firmware · Owner access verified. Back up /cache and /data before deciding whether to install.".to_owned()
            } else if minimal {
                "Backup first. Installation waits for your confirmation.".to_owned()
            } else if cfg!(not(feature = "owner-setup")) {
                "Setup enables SSH over USB if needed, saves a verified backup of /cache and /data on this computer, and pauses before replacing firmware.".to_owned()
            } else {
                "Setup reads /cache and /data with your existing owner access and saves them privately on this computer. Check the archive before you decide whether to install.".to_owned()
            },
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(before)
                .when(inline_warning, |v| v.child(warning())),
            div().flex_none().flex().flex_col().pt_2()
                .when(compact && !inline_choices && self.on_install_network(), |v| {
                    v.child(div().flex().justify_center().pb_2()
                        .child(old_setup_card(self.old_setup, true, cx)))
                })
                .when(!inline_warning, |v| v.child(warning()))
                .child(footer(
                    Some(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(back(cx))
                            .when(!cfg!(target_os = "android"), |row| row.child(secondary_button(
                                "check-before-hub",
                                "Check a remote",
                                cx,
                                |this, _, cx| this.open_handset(cx),
                            )))
                            .into_any_element(),
                    ),
                    primary_button(
                        "start",
                        if resumed_618 {
                            "Finish installation"
                        } else {
                            self.remote_review.install_label()
                        },
                        target.is_some(),
                        cx,
                        move |this, _, cx| {
                            if resumed_618 {
                                this.begin_resumed_618_install(cx);
                            } else {
                                this.begin_settings_backup(cx);
                            }
                        },
                    ),
                )),
        )
        .into_any_element()
    }

    fn optional_step(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(hub) = self.install.installed.as_ref() else {
            return self.done_step(cx).into_any_element();
        };
        let address = hub.address.clone();
        let matter = self.step == MATTER_STEP;
        let (heading, help, note, action, skip, next) = if matter {
            ("Connect your home with Matter?",
             "Connect activities to Apple Home, Google Home or Home Assistant. Amazon Alexa support is experimental.",
             "Each activity becomes a switch. If this Hub came from someone else, skip Matter until you’ve reviewed the activities.",
             "Set up Matter", "Skip Matter", DEVICE_STEP)
        } else {
            (
                "Add plugins?",
                "Connect devices like Apple TV and Roku or check for remote plugins.",
                "You can add plugins later from Manage Hub → Plugins.",
                "Choose plugins",
                "Skip plugins",
                DONE,
            )
        };
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Live),
            heading,
            help,
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(status_chip(
                    theme::live(),
                    &format!("Harmony-NG installed · {address}"),
                    false,
                ))
                .child(notice_card(theme::primary(), "Optional", note)),
            footer(
                Some(
                    secondary_button("skip-optional", skip, cx, move |this, window, cx| {
                        this.go_to(next, window, cx);
                    })
                    .into_any_element(),
                ),
                primary_button("optional-continue", action, true, cx, move |this, _, cx| {
                    this.plugins_for(&address, matter, cx)
                }),
            ),
        )
        .into_any_element()
    }

    fn done_step(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let installed = self.install.installed.clone();
        let web_ui = installed.as_ref().and_then(|i| i.web_ui.clone());
        let mut rows = match &installed {
            Some(i) => vec![
                (
                    "Version",
                    i.version.clone().unwrap_or_else(|| "unknown".to_owned()),
                ),
                ("Address", i.address.clone()),
                (
                    "Web UI",
                    i.web_ui
                        .clone()
                        .unwrap_or_else(|| "not reported".to_owned()),
                ),
            ],
            None => Vec::new(),
        };
        match &self.install.setup {
            Some(install::SetupDone::BroughtIn {
                devices,
                activities,
                left_out,
                list,
            }) => {
                rows.push((
                    "Your setup",
                    format!("{devices} devices, {activities} activities"),
                ));
                if *left_out > 0 {
                    let file = list
                        .as_ref()
                        .and_then(|l| l.file_name())
                        .map(|n| format!(", listed in {}", n.to_string_lossy()))
                        .unwrap_or_default();
                    rows.push(("Left out", format!("{left_out} import warnings{file}")));
                }
            }
            Some(install::SetupDone::NotBroughtIn { reason }) => {
                rows.push(("Your setup", format!("not brought in: {reason}")));
            }
            None => {}
        }
        let not_read = matches!(
            self.install.setup,
            Some(install::SetupDone::NotBroughtIn { .. })
        );
        let address = installed.as_ref().map(|i| i.address.clone());
        let mut content = div().flex().flex_col().gap_3();
        let warning = installed
            .as_ref()
            .and_then(|hub| hub.remote_notice.as_ref());
        if let Some(warning) = warning {
            content = content.child(notice_card(
                theme::warning(),
                warning.title.clone(),
                warning.detail,
            ));
        }
        if let Some(address) = address {
            // the remotes the Hub knows, each key lit as it is pressed
            content = content.child(flows::action_row(
                "check-remotes",
                hng_core::hub::remotes::text::AFTER_INSTALL.0,
                if warning.is_some() {
                    "Wake the remote to refresh its status. Update compatible Harmony-NG touchscreens separately over USB."
                } else {
                    "Test a button or pair a remote. Touchscreen remotes need their own Harmony-NG installation."
                },
                cx,
                move |this, window, cx| this.remotes_for(&address, window, cx),
            ));
        }
        content = content.child(details_card(rows));
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Live),
            "Your Hub runs Harmony-NG",
            if self.old_setup == Some(OldSetup::StartFresh) {
                "You can add devices in Plugins or open the advanced web settings. Your original backup stays on this computer."
            } else if not_read {
                "Setup couldn’t read your earlier devices. Your original backup stays on this computer."
            } else {
                "Your devices and activities came across. Check the import summary for any items that need attention."
            },
            content,
            footer(
                web_ui
                    .filter(|_| self.backend != Backend::Simulated)
                    .map(|url| {
                        secondary_button(
                            "open-web-ui",
                            "Advanced web settings",
                            cx,
                            move |_, _, cx| hng_desktop::platform_actions::open(cx, &url),
                        )
                        .into_any_element()
                    }),
                primary_button("setup-complete", "Done", true, cx, |this, _, cx| {
                    this.go_start(cx)
                }),
            ),
        )
    }
}

#[derive(Default)]
struct InstallStep {
    /// The phases: the install's (`install::PHASES`, also when empty) or a job's of `maintain.rs`.
    list: &'static [Phase],
    /// One per phase of `list`; empty before the first start.
    phases: Vec<PhaseState>,
    running: bool,
    stop: Option<install::Stop>,
    installed: Option<install::Installed>,
    /// What became of the Logitech setup on the Hub.
    setup: Option<install::SetupDone>,
    /// The Hub stopped answering, so the result is not known (`install::Ran`).
    unconfirmed: bool,
    /// The running phase's progress, written from its thread; `None` shows its `doing` line.
    doing: Arc<Mutex<Option<String>>>,
}

#[derive(Debug, Clone)]
enum PhaseState {
    Pending,
    Running,
    Done(String),
    Failed,
}

impl InstallStep {
    /// How the Hub is drawn while this runs: as its running phase, by what that is doing.
    fn look(&self) -> HubLook {
        let running = self
            .phases
            .iter()
            .position(|p| matches!(p, PhaseState::Running));
        match running.and_then(|i| self.list().get(i)) {
            Some(&phase) => {
                let doing = self.doing.lock().unwrap_or_else(|e| e.into_inner()).clone();
                HubLook::of_phase(phase, doing.as_deref())
            }
            None => HubLook::Working,
        }
    }

    fn list(&self) -> &'static [Phase] {
        if self.list.is_empty() {
            &PHASES
        } else {
            self.list
        }
    }
}

/// The phases with their state; `reached_only` leaves out those that did not start.
fn phase_list(install: &InstallStep, reached_only: bool) -> impl IntoElement {
    let list = install.list();
    let total = list.len().max(1);
    let done_count = install
        .phases
        .iter()
        .filter(|s| matches!(s, PhaseState::Done(_)))
        .count();
    let failed = install
        .phases
        .iter()
        .any(|s| matches!(s, PhaseState::Failed));
    let active_idx = install
        .phases
        .iter()
        .position(|s| matches!(s, PhaseState::Running));
    let pct = ((done_count * 100) / total).min(100);
    let header_label = if failed {
        format!("Stopped after {done_count} of {total} steps")
    } else if let Some(idx) = active_idx {
        format!("Step {} of {total}", idx + 1)
    } else if done_count == total {
        "All steps complete".to_owned()
    } else {
        format!("{done_count} of {total} steps complete")
    };

    let rows = list.iter().copied().enumerate().filter_map(|(i, phase)| {
        let state = install
            .phases
            .get(i)
            .cloned()
            .unwrap_or(PhaseState::Pending);
        if reached_only && matches!(state, PhaseState::Pending) {
            return None;
        }
        let doing = matches!(state, PhaseState::Running)
            .then(|| {
                install
                    .doing
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone()
            })
            .flatten();
        Some(phase_row(i + 1, phase, state, doing))
    });

    let segments = (0..total).map(|i| {
        let state = install.phases.get(i);
        let bg = match state {
            Some(PhaseState::Done(_)) => theme::live(),
            Some(PhaseState::Running) => theme::primary(),
            Some(PhaseState::Failed) => theme::error(),
            _ => theme::key_raised(),
        };
        div().flex_1().h(px(4.0)).rounded_full().bg(bg)
    });

    div()
        .flex()
        .flex_col()
        .rounded(px(theme::RADIUS_CARD))
        .bg(theme::card())
        .border_1()
        .border_color(theme::border_subtle())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .px(px(18.0))
                .pt(px(14.0))
                .pb(px(12.0))
                .border_b_1()
                .border_color(theme::divider())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if failed {
                                    theme::error()
                                } else if active_idx.is_some() {
                                    theme::primary()
                                } else {
                                    theme::live()
                                })
                                .child(header_label),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_variant())
                                .child(format!("{pct}%")),
                        ),
                )
                .child(div().flex().gap(px(4.0)).children(segments)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(8.0))
                .children(rows),
        )
}

fn phase_row(
    index: usize,
    phase: Phase,
    state: PhaseState,
    doing: Option<String>,
) -> impl IntoElement {
    let is_running = matches!(state, PhaseState::Running);
    let is_failed = matches!(state, PhaseState::Failed);
    let mark = div()
        .flex_none()
        .size(px(22.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .font_weight(FontWeight::BOLD);
    let (mark, title_colour, live_sub, right_note): (AnyElement, Rgba, Option<String>, String) =
        match &state {
            PhaseState::Pending => (
                mark.border_1()
                    .border_color(theme::border_subtle())
                    .bg(theme::surface_elevated())
                    .text_color(theme::text_variant())
                    .child(index.to_string())
                    .into_any_element(),
                theme::text_variant(),
                None,
                String::new(),
            ),
            PhaseState::Running => (
                mark.bg(theme::primary())
                    .text_color(theme::on_primary())
                    .child(index.to_string())
                    .with_animation(
                        ("phase", phase as usize),
                        Animation::new(Duration::from_millis(1200))
                            .repeat()
                            .with_easing(ease_in_out),
                        |mark, delta| mark.opacity(0.45 + 0.55 * (1.0 - (2.0 * delta - 1.0).abs())),
                    )
                    .into_any_element(),
                theme::text(),
                Some(format!("{}…", doing.as_deref().unwrap_or(phase.doing()))),
                String::new(),
            ),
            PhaseState::Done(summary) => (
                mark.bg(theme::live())
                    .text_color(theme::on_primary())
                    .child("✓")
                    .into_any_element(),
                theme::text(),
                None,
                summary.clone(),
            ),
            PhaseState::Failed => (
                mark.bg(theme::error())
                    .text_color(theme::power_container())
                    .child("!")
                    .into_any_element(),
                theme::error(),
                None,
                "stopped".to_owned(),
            ),
        };
    div()
        .flex()
        .items_center()
        .gap_3()
        .min_h(px(38.0))
        .py(px(8.0))
        .px(px(12.0))
        .rounded(px(theme::RADIUS_FIELD + 2.0))
        .when(is_running, |row| {
            row.bg(theme::running()).border_1().border_color(Rgba {
                a: 0.40,
                ..theme::primary()
            })
        })
        .when(is_failed, |row| {
            row.bg(theme::power_container())
                .border_1()
                .border_color(Rgba {
                    a: 0.35,
                    ..theme::error()
                })
        })
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(if is_running {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(title_colour)
                        .child(phase.title()),
                )
                .when_some(live_sub, |col, sub| {
                    col.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme::primary())
                            .child(sub),
                    )
                }),
        )
        .when(!right_note.is_empty(), |row| {
            row.child(
                div()
                    .min_w(px(0.0))
                    .max_w(relative(0.45))
                    .text_right()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_failed {
                        theme::error()
                    } else {
                        theme::text_variant()
                    })
                    .child(right_note),
            )
        })
}

/// Why the install stopped, with the commands to go on, each with a Copy button.
fn stop_card(stop: &install::Stop, cx: &mut Context<Setup>) -> impl IntoElement {
    let commands = stop.commands.iter().enumerate().map(|(i, command)| {
        let copied = command.clone();
        div()
            .flex()
            .items_center()
            .gap_2()
            .pl(px(12.0))
            .pr(px(4.0))
            .py(px(4.0))
            .rounded(px(theme::RADIUS_FIELD))
            .bg(theme::canvas())
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .font_family(MONOSPACE)
                    .text_size(px(12.0))
                    .child(command.clone()),
            )
            .child(
                div()
                    .id(("copy", i))
                    .role(Role::Button)
                    .aria_label("Copy the command")
                    .children(android_node("Copy the command", AndroidRole::Button))
                    .focusable()
                    .tab_stop(true)
                    .flex_none()
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded_full()
                    .bg(theme::key_raised())
                    .text_size(px(13.0))
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::primary_container()))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        hng_desktop::platform_actions::copy(cx, copied.clone());
                    }))
                    .child("Copy"),
            )
    });
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p(px(16.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::power_container())
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::error())
                .child(stop.title.clone()),
        )
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .child(stop.detail.clone()),
        )
        .children(commands)
}

/// The question before the install: keep the setup made in Logitech's app, or start fresh.
fn old_setup_card(
    chosen: Option<OldSetup>,
    compact: bool,
    cx: &mut Context<Setup>,
) -> impl IntoElement {
    div()
        .flex()
        .gap_2()
        .when(!compact, |v| {
            v.flex_col()
                .p(px(16.0))
                .rounded(px(theme::RADIUS_SMALL_CARD))
                .bg(theme::card())
                .border_1()
                .border_color(theme::border_subtle())
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("What would you like to bring over?"),
                )
        })
        .child(choice_row(
            "keep-setup",
            if compact && cfg!(target_os = "android") {
                "Keep my setup"
            } else {
                "Keep my devices and activities"
            },
            if compact {
                ""
            } else {
                "Imports your existing Logitech devices and activities into Harmony-NG."
            },
            chosen == Some(OldSetup::Keep),
            cx,
            |this, _| this.old_setup = Some(OldSetup::Keep),
        ))
        .child(choice_row(
            "start-fresh",
            if compact {
                "Start fresh"
            } else {
                "Start fresh without importing devices or activities"
            },
            if compact {
                ""
            } else {
                "Leaves the previous Logitech setup unused on the Hub."
            },
            chosen == Some(OldSetup::StartFresh),
            cx,
            |this, _| this.old_setup = Some(OldSetup::StartFresh),
        ))
}

/// One answer of a question: a radio mark, a title and a line under it.
fn choice_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    chosen: bool,
    cx: &mut Context<Setup>,
    on_pick: impl Fn(&mut Setup, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    let title: SharedString = title.into();
    let detail: SharedString = detail.into();
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(title.clone())
        .children(android_node(
            &title,
            if chosen {
                AndroidRole::Selected
            } else {
                AndroidRole::Button
            },
        ))
        .aria_toggled(if chosen {
            Toggled::True
        } else {
            Toggled::False
        })
        .focusable()
        .tab_stop(true)
        .flex()
        .items_start()
        .gap_3()
        .px(px(12.0))
        .py(px(if detail.is_empty() { 9.0 } else { 12.0 }))
        .rounded(px(theme::RADIUS_FIELD + 2.0))
        .bg(if chosen {
            theme::primary_container()
        } else {
            theme::surface_elevated()
        })
        .border_1()
        .border_color(if chosen {
            Rgba {
                a: 0.50,
                ..theme::primary()
            }
        } else {
            theme::border_subtle()
        })
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(theme::primary_container())
                .border_color(theme::border_hover())
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            on_pick(this, cx);
            cx.notify();
        }))
        .child(
            div()
                .flex_none()
                .mt(px(2.0))
                .size(px(18.0))
                .rounded_full()
                .border_2()
                .border_color(if chosen {
                    theme::primary()
                } else {
                    theme::text_variant()
                })
                .flex()
                .items_center()
                .justify_center()
                .when(chosen, |mark| {
                    mark.child(div().size(px(8.0)).rounded_full().bg(theme::primary()))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().font_weight(FontWeight::MEDIUM).child(title))
                .when(!detail.is_empty(), |col| {
                    col.child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(20.0))
                            .text_color(theme::text_variant())
                            .child(detail),
                    )
                }),
        )
}

/// A note to read before going on: a coloured title and a line of text.
fn notice_card(
    colour: Rgba,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
) -> impl IntoElement {
    let (title, detail): (SharedString, SharedString) = (title.into(), detail.into());
    div()
        .children(android_node(
            &format!("{title}. {detail}"),
            AndroidRole::Text,
        ))
        .flex()
        .flex_col()
        .gap_1()
        .p(px(16.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::card())
        .border_1()
        .border_color(Rgba { a: 0.30, ..colour })
        .border_l(px(3.0))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colour)
                .child(title),
        )
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(theme::text_variant())
                .child(detail),
        )
}

#[cfg(target_os = "windows")]
const MONOSPACE: &str = "Consolas";
#[cfg(target_os = "macos")]
const MONOSPACE: &str = "Menlo";
// GPUI's Android font database does not resolve CSS generic family names.
// System UI has tabular digits and is available on both Quest and phones.
#[cfg(target_os = "android")]
const MONOSPACE: &str = ".SystemUIFont";
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "android")))]
const MONOSPACE: &str = "monospace";

/// The Hub, drawn: a dark puck with its light, and a ring that pulses while the app waits.
/// `HNG_SCREENSHOT=1`: screenshots for others show a made-up Wi-Fi name. Only what is drawn
/// changes; nothing sent to the Hub does. The simulated Hub's names are made up already.
fn screenshot_mode() -> bool {
    std::env::var_os("HNG_SCREENSHOT").is_some_and(|v| v == "1")
        && Backend::from_env() == Backend::Usb
}

/// A network's name as drawn.
fn shown_network(name: &str) -> String {
    if screenshot_mode() {
        "MyHomeWiFi".to_owned()
    } else {
        name.to_owned()
    }
}

/// A nearby network's name as drawn: in screenshots for others, the Hub's or this computer's
/// network is "MyHomeWiFi" and the neighbours' are numbered.
fn shown_nearby(row: &wifi_scan::Network, index: usize, hub_on: Option<&str>) -> String {
    if !screenshot_mode() {
        row.ssid.clone()
    } else if row.current || hub_on == Some(row.ssid.as_str()) {
        "MyHomeWiFi".to_owned()
    } else {
        format!("Nearby Wi-Fi {}", index + 1)
    }
}

/// The last row of the Wi-Fi step's list: a network not in it (hidden, or too far for this
/// computer), whose name is typed.
fn another_network_row(chosen: bool, cx: &mut Context<Setup>) -> impl IntoElement {
    list_row("another-network-row", "Another network", chosen)
        .children(android_node(
            "Another network",
            if chosen {
                AndroidRole::Selected
            } else {
                AndroidRole::Button
            },
        ))
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .hover(|style| style.bg(theme::primary_container()))
        .on_click(cx.listener(|this, _, window, cx| {
            this.wifi.typing = true;
            this.wifi.open_network = false;
            this.wifi.form_error = None;
            this.wifi
                .ssid
                .update(cx, |field, cx| field.set_text("", cx));
            window.focus(&this.wifi.ssid.read(cx).focus_handle(cx), cx);
            cx.notify();
        }))
        .child(radio_mark(chosen))
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::MEDIUM)
                .child("Another network"),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(13.0))
                .text_color(theme::text_variant())
                .child("Type its name"),
        )
}

/// A row of the Wi-Fi step's list, before its parts: a radio button, lit when chosen.
fn list_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    chosen: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label.into())
        .aria_toggled(if chosen {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .items_center()
        .gap_3()
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(theme::RADIUS_FIELD))
        .bg(if chosen {
            theme::primary_container()
        } else {
            theme::canvas()
        })
}

/// The round mark of a radio button.
fn radio_mark(chosen: bool) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(18.0))
        .rounded_full()
        .border_2()
        .border_color(if chosen {
            theme::primary()
        } else {
            theme::text_variant()
        })
        .flex()
        .items_center()
        .justify_center()
        .when(chosen, |mark| {
            mark.child(div().size(px(8.0)).rounded_full().bg(theme::primary()))
        })
}

/// One network of the Wi-Fi step's list: a radio mark, its name, and its signal or why the Hub
/// can't join it. Picking it fills the name and asks for the password, if it has one.
fn network_row(
    index: usize,
    row: &wifi_scan::Network,
    shown: String,
    hub_is_on_it: bool,
    chosen: bool,
    cx: &mut Context<Setup>,
) -> impl IntoElement {
    let joinable = row.security.joinable();
    let ssid = row.ssid.clone();
    let open = row.security == wifi_scan::Security::Open;
    let tag = if hub_is_on_it {
        Some("Your Hub is on it")
    } else if row.current {
        Some("This computer's network")
    } else {
        None
    };
    let right = match row.security.why_not() {
        Some(why) => why.to_owned(),
        None if open => format!("{} · no password", row.signal()),
        None => row.signal().to_owned(),
    };
    list_row(("network", index), shown.clone(), chosen)
        .children(android_node(
            &format!("{shown}. {right}"),
            if !joinable {
                AndroidRole::Disabled
            } else if chosen {
                AndroidRole::Selected
            } else {
                AndroidRole::Button
            },
        ))
        .when(joinable, |row| {
            row.focusable().tab_stop(true).cursor_pointer()
        })
        .when(joinable, |row| {
            row.hover(|style| style.bg(theme::primary_container()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.wifi.typing = false;
                    this.wifi.open_network = open;
                    this.wifi.form_error = None;
                    this.wifi
                        .ssid
                        .update(cx, |field, cx| field.set_text(&ssid, cx));
                    if !open {
                        window.focus(&this.wifi.password.read(cx).focus_handle(cx), cx);
                    }
                    cx.notify();
                }))
        })
        .child(radio_mark(chosen))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if joinable {
                            theme::text()
                        } else {
                            theme::text_variant()
                        })
                        .truncate()
                        .child(shown),
                )
                .when_some(tag, |column, tag| {
                    column.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme::primary())
                            .child(tag),
                    )
                }),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(13.0))
                .text_color(if joinable {
                    theme::text_variant()
                } else {
                    theme::warning()
                })
                .child(right),
        )
}

/// An error message from `hng-core` as a sentence: a capital first, a full stop last.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let mut out: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => return String::new(),
    };
    if !out.ends_with('.') {
        out.push('.');
    }
    out
}

/// The details of a Hub found: what it runs and its network.
fn found_card(status: &HubStatus) -> impl IntoElement {
    let system = match &status.system {
        System::HarmonyNg => "Harmony-NG".to_owned(),
        System::Stock { version, .. } => match version {
            Some(v) => format!("Logitech firmware {v}"),
            None => "Logitech firmware".to_owned(),
        },
        System::Unknown => "Not recognised".to_owned(),
    };
    let mut rows = vec![("System", system)];
    #[cfg(desktop_owner)]
    if let System::Stock { skin, .. } = status.system {
        rows.push((
            "Model",
            match skin {
                Some(n) => format!("{} · skin {n}", status.model.name()),
                None => status.model.name().into(),
            },
        ));
    }
    match &status.wifi {
        Some(wifi) => {
            let network = match &wifi.network {
                Some(name) => shown_network(name),
                None => "not set up".to_owned(),
            };
            rows.push(("Wi-Fi", network));
            rows.push((
                "Address",
                wifi.address
                    .clone()
                    .filter(|_| wifi.is_connected())
                    .unwrap_or_else(|| "none yet".to_owned()),
            ));
        }
        None => rows.push(("Wi-Fi", "not reported".to_owned())),
    }
    if let Some(key) = status.ssh_key {
        rows.push(("SSH key", if key { "installed" } else { "none" }.to_owned()));
    }
    details_card(rows)
}

/// Label and value rows on a card.
fn details_card(rows: Vec<(&'static str, String)>) -> impl IntoElement {
    let count = rows.len();
    div()
        .flex()
        .flex_col()
        .rounded(px(theme::RADIUS_CARD))
        .bg(theme::card())
        .border_1()
        .border_color(theme::border_subtle())
        .children(
            rows.into_iter()
                .enumerate()
                .map(move |(i, (label, value))| {
                    let row = div()
                        .children(android_node(
                            &format!("{label}. {value}"),
                            AndroidRole::Text,
                        ))
                        .flex()
                        .justify_between()
                        .items_center()
                        .gap_4()
                        .px(px(20.0))
                        .py(px(14.0))
                        .child(
                            div()
                                .flex_none()
                                .text_color(theme::text_variant())
                                .child(label),
                        )
                        // a long value (the web UI's address) wraps inside the card
                        .child(
                            div()
                                .min_w(px(0.0))
                                .text_right()
                                .font_weight(FontWeight::MEDIUM)
                                .child(value),
                        );
                    if i + 1 < count {
                        row.border_b_1().border_color(theme::divider())
                    } else {
                        row
                    }
                }),
        )
}

/// Something went wrong: a title and what to do.
fn problem_card(title: String, detail: String) -> impl IntoElement {
    div()
        .children(android_node(
            &format!("{title}. {detail}"),
            AndroidRole::Text,
        ))
        .flex()
        .flex_col()
        .gap_2()
        .p(px(16.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::power_container())
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::error())
                .child(title),
        )
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .child(detail),
        )
}

fn field_label(text: &'static str) -> impl IntoElement {
    div()
        .text_size(px(13.0))
        .text_color(theme::text_variant())
        .mb(px(-4.0))
        .child(text)
}

/// A pill with a dot: state as text and colour, never colour alone.
fn status_chip(colour: Rgba, label: &str, pulsing: bool) -> impl IntoElement {
    let dot = div().size(px(8.0)).rounded_full().bg(colour);
    let dot = if pulsing {
        dot.with_animation(
            "chip-dot",
            Animation::new(Duration::from_millis(1200))
                .repeat()
                .with_easing(ease_in_out),
            |dot, delta| dot.opacity(0.35 + 0.65 * (1.0 - (2.0 * delta - 1.0).abs())),
        )
        .into_any_element()
    } else {
        dot.into_any_element()
    };
    div()
        .children(android_node(label, AndroidRole::Text))
        .flex()
        .items_center()
        .gap_2()
        .self_start()
        .px(px(12.0))
        .py(px(6.0))
        .rounded_full()
        .bg(theme::running())
        .border_1()
        .border_color(Rgba { a: 0.30, ..colour })
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .child(dot)
        .child(label.to_owned())
}

/// An on/off switch with its label; the whole row toggles it.
fn switch(
    id: &'static str,
    label: &'static str,
    on: bool,
    cx: &mut Context<Setup>,
    on_toggle: impl Fn(&mut Setup, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(label)
        .children(android_node(
            label,
            if on {
                AndroidRole::SwitchOn
            } else {
                AndroidRole::SwitchOff
            },
        ))
        .when(cfg!(target_os = "android"), |v| v.min_h(px(48.)))
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .focusable()
        .tab_stop(true)
        .flex()
        .items_center()
        .gap_3()
        .py(px(8.0))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_toggle(this, cx)))
        .child(
            div()
                .flex_none()
                .w(px(40.0))
                .h(px(24.0))
                .p(px(3.0))
                .rounded_full()
                .flex()
                .when(on, |track| track.justify_end())
                .bg(if on {
                    theme::primary()
                } else {
                    theme::key_raised()
                })
                .child(div().size(px(18.0)).rounded_full().bg(if on {
                    theme::on_primary()
                } else {
                    theme::text_variant()
                })),
        )
        .child(label)
}

// Keep keyboard focus visible against both the cyan and the dark buttons.
fn button_focus(style: gpui::StyleRefinement) -> gpui::StyleRefinement {
    style.bg(theme::text()).text_color(theme::canvas())
}

fn primary_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Window, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    let button = div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Button)
        .aria_label(label)
        .children(android_node(
            label,
            if enabled {
                AndroidRole::Button
            } else {
                AndroidRole::Disabled
            },
        ))
        .px(px(if cfg!(target_os = "android") {
            18.0
        } else {
            26.0
        }))
        .py(px(11.0))
        .rounded(px(theme::RADIUS_BUTTON))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label);
    if enabled {
        button
            .focusable()
            .tab_stop(true)
            .focus(button_focus)
            .bg(theme::primary())
            .text_color(theme::on_primary())
            .cursor_pointer()
            .hover(|style| style.bg(theme::primary_hover()))
            .on_click(cx.listener(move |this, _, window, cx| on_press(this, window, cx)))
    } else {
        button
            .bg(theme::key_raised())
            .text_color(theme::text_variant())
    }
}

fn secondary_button(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Window, &mut Context<Setup>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Button)
        .aria_label(label)
        .children(android_node(label, AndroidRole::Button))
        .focusable()
        .tab_stop(true)
        .focus(button_focus)
        .flex_none()
        .px(px(if cfg!(target_os = "android") {
            16.0
        } else {
            22.0
        }))
        .py(px(11.0))
        .rounded(px(theme::RADIUS_BUTTON))
        .bg(theme::key())
        .border_1()
        .border_color(theme::border_subtle())
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(theme::key_raised())
                .border_color(theme::border_hover())
        })
        .on_click(cx.listener(move |this, _, window, cx| on_press(this, window, cx)))
        .child(label)
}

#[cfg(target_os = "android")]
pub fn bind_keys(cx: &mut App) {
    text_field::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new("enter", Submit, Some("TextField")),
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
}

/// Dark or light, as the system is. `HNG_LOOK=dark` or `light` settles it for screenshots, with the
/// simulated Hub only.
#[cfg(any(windows, target_os = "linux"))]
fn follow_system_look(backend: Backend, window: &mut Window, cx: &mut Context<Setup>) {
    use hng_desktop::theme;
    use gpui::WindowAppearance::{Light, VibrantLight};
    let forced = std::env::var("HNG_LOOK")
        .ok()
        .filter(|_| backend == Backend::Simulated);
    if let Some(look) = forced {
        return theme::set_light(look.eq_ignore_ascii_case("light"));
    }
    theme::set_light(matches!(window.appearance(), Light | VibrantLight));
    cx.observe_window_appearance(window, |_, window, cx| {
        theme::set_light(matches!(window.appearance(), Light | VibrantLight));
        cx.notify();
    })
    .detach();
}

#[cfg(not(target_os = "android"))]
fn main() {
    if std::env::args_os().any(|arg| arg == "--version") {
        println!("Harmony-NG Setup {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::args_os().any(|arg| arg == "--help" || arg == "-h") {
            println!("harmony-ng-setup [--preview | --check-usb | --check-remote-usb | --check-bundle | --version]");
            return;
        }
        if std::env::args_os().any(|arg| arg == "--check-remote-usb") {
            std::process::exit(linux::cli(linux::DeviceKind::Remote));
        }
        if std::env::args_os().any(|arg| arg == "--check-usb") {
            std::process::exit(linux::cli(linux::DeviceKind::Hub));
        }
    }
    #[cfg(target_os = "macos")]
    if std::env::args_os().any(|arg| arg == "--check-usb") {
        match hng_core::usb::device::matching_interfaces() {
            Ok(count) => println!("Matching Harmony Hub HID interfaces: {count}"),
            Err(_) => {
                eprintln!("macOS HID enumeration failed.");
                std::process::exit(1);
            }
        }
        return;
    }
    // Packaging smoke test. Only accept the adjacent payload, never a checkout or the CWD.
    if std::env::args_os().any(|arg| arg == "--check-bundle") {
        if std::env::args_os().any(|arg| arg == "--require-owner-setup")
            && !cfg!(all(
                desktop_owner,
                feature = "owner-setup",
                not(feature = "upgrade-only"),
                remote_photos
            ))
        {
            eprintln!("Expected owner-key Setup with bundled remote artwork.");
            std::process::exit(1);
        }
        if std::env::args_os().any(|arg| arg == "--require-unified-setup")
            && !cfg!(all(
                desktop_owner,
                factory_install,
                not(feature = "owner-setup"),
                not(feature = "upgrade-only"),
                remote_photos
            ))
        {
            eprintln!("Expected unified Setup with factory first-install and bundled remote artwork.");
            std::process::exit(1);
        }
        if std::env::args_os().any(|arg| arg == "--require-stock-hub")
            && cfg!(any(feature = "upgrade-only", feature = "owner-setup"))
        {
            eprintln!("This build excludes factory access provisioning.");
            std::process::exit(1);
        }
        if std::env::args_os().any(|arg| arg == "--require-upgrade-only")
            && !cfg!(feature = "upgrade-only")
        {
            std::process::exit(1);
        }
        let result = std::env::current_exe()
            .ok()
            .and_then(|exe| hng_core::hub::backup::packaged_folder(exe.parent()?))
            .ok_or_else(|| "Missing Hub files".to_owned())
            .and_then(|folder| {
                hng_core::hub::preflight::validate_files(&folder)?;
                install::verify_bundle(&folder)?;
                #[cfg(desktop_owner)]
                hng_core::hub::stock_export::temporary::verify_bundle(
                    &folder.join("tools/bin/busybox"),
                )
                .map_err(|error| error.to_string())?;
                let full = std::env::args_os().any(|arg| arg == "--require-stock-remote");
                if cfg!(feature = "existing-hub") {
                    return if full {
                        Err("Remote software installation is disabled".into())
                    } else {
                        Ok(())
                    };
                }
                if full && handset::updates_only() {
                    return Err("Stock remote installation is disabled".into());
                }
                handset::run(&folder, if full { "bundle-full" } else { "bundle" }, "", None).map(|_| ())
            });
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(target_os = "macos")]
    if Backend::from_env() == Backend::Usb {
        hng_core::usb::device::initialize_on_main_thread();
    }
    #[cfg(target_os = "macos")]
    macos::find_folder_when_translocated();
    #[cfg(not(target_os = "linux"))]
    match hng_core::hub::backup::harmony_folder() {
        Some(folder) => eprintln!("Harmony-NG folder: {}", folder.display()),
        None => eprintln!("Harmony-NG folder: not found"),
    }
    application().run(|cx: &mut App| {
        hng_desktop::motion::follow_system(cx);
        text_field::bind_keys(cx);
        #[cfg(target_os = "macos")]
        macos::menus(cx);
        cx.bind_keys([
            // Enter in a text field sends the form; on a focused button it presses the button
            KeyBinding::new("enter", Submit, Some("TextField")),
            KeyBinding::new("tab", FocusNext, None),
            KeyBinding::new("shift-tab", FocusPrevious, None),
        ]);
        // Leave room for the taskbar and window chrome on smaller laptop displays.
        let max_height = if cfg!(target_os = "macos") {
            900.0
        } else {
            760.0
        };
        let height = cx
            .primary_display()
            .map(|d| {
                (f32::from(d.visible_bounds().size.height) - 64.0).clamp(MIN_WINDOW.1, max_height)
            })
            .unwrap_or(640.0);
        let bounds = Bounds::centered(None, size(px(904.0), px(height)), cx);
        cx.open_window(
            WindowOptions {
                #[cfg(target_os = "linux")]
                app_id: Some("harmony-ng-setup".into()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(MIN_WINDOW.0), px(MIN_WINDOW.1))),
                titlebar: Some(TitlebarOptions {
                    title: Some(
                        if Backend::from_env() == Backend::Simulated {
                            "Harmony-NG Setup Preview"
                        } else {
                            "Harmony-NG Setup"
                        }
                        .into(),
                    ),
                    appears_transparent: window_frame::OWN_BAR,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Setup::new(window, cx)),
        )
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
