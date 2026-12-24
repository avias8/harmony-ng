//! The start screen, and the update and recovery screens (`docs/APP_TOOLS_DESIGN.md` 8.2, 8.3
//! and the Start screen of section 9): which Hub, what to do to it, the phases running, done.
//! The work is `maintain.rs`; the look is the install's (`main.rs`).

use super::*;
use crate::maintain::{self, BackupChoice, HubInfo, Job};
use hng_core::hub::account;
use hng_core::hub::find::FoundHub;
use hng_core::hub::reset_auth::ResetAction;
use hng_core::hub::system::Mode;
use hng_core::hub::unit_id::UnitId;

#[cfg(desktop_owner)]
mod desktop_start;
#[cfg(desktop_owner)]
pub(super) use desktop_start::StartScan;

/// The steps of the update and the recovery.
pub const HUB: usize = 0;
pub const WORK: usize = 1;
pub const FINISHED: usize = 2;
pub const UPDATE_STEPS: [&str; 5] = ["Hub", "Upgrade", "Matter", "Remotes", "Done"];
pub const RECOVER_STEPS: [&str; 3] = ["Hub", "Recover", "Done"];

/// What the app does: the start screen asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Install,
    Update,
    Recover,
    /// The plugin library (`plugins.rs`).
    Plugins,
    /// The remotes screen (`remotes.rs`).
    Remotes,
}

impl Flow {
    pub fn title(self) -> &'static str {
        match self {
            Self::Install => "Set up your Harmony Hub",
            Self::Update => "Upgrade Harmony-NG",
            Self::Recover => "Recover your Hub",
            Self::Plugins => text::FLOW_TITLE,
            Self::Remotes => "Remote management",
        }
    }

    pub fn steps(self) -> &'static [&'static str] {
        match self {
            Self::Install => &STEPS,
            Self::Update => &UPDATE_STEPS,
            Self::Recover => &RECOVER_STEPS,
            Self::Plugins => &crate::plugins::PLUGIN_STEPS,
            Self::Remotes => &crate::remotes::REMOTE_STEPS,
        }
    }
}

/// The ways to recover a Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// A setup backup back on a Hub that runs Harmony-NG.
    SetupBackup,
    /// The Logitech firmware back, from the switch's partitions.
    LogitechFirmware,
    /// The Logitech setup back, on a Hub on the Logitech firmware.
    LogitechSetup,
    /// Reset or turn off web UI sign-in over SSH (`hub_user.sh`).
    ResetLogin,
    /// The Bluetooth settings files back, from the system saved at the install.
    Bluetooth,
}

pub struct MaintainStep {
    pub address: Entity<TextField>,
    /// A manual address belongs to the user. A scan must never replace it.
    manual_address: bool,
    /// The Harmony-NG Hubs that answered on the network; `None` while the app asks.
    pub nearby: Option<Vec<FoundHub>>,
    usb_unit: Option<UnitId>,
    #[cfg(desktop_owner)]
    pub(super) usb_identity: Option<hng_core::hub_ssh::UsbIdentity>,
    #[cfg(desktop_owner)]
    pub(super) usb_approval: Option<owner_files::usb::Approval>,
    /// The question on the network, while it runs.
    pub finding: Option<Task<()>>,
    pub looking: bool,
    /// Why the look at the Hub failed.
    pub problem: Option<install::Stop>,
    pub info: Option<HubInfo>,
    /// The Hub's figures are shown under the update's summary.
    pub details: bool,
    /// The release this app brings.
    pub release: Option<String>,
    pub recovery: Option<Recovery>,
    pub setup_backups: Vec<BackupChoice>,
    pub switch_backups: Vec<BackupChoice>,
    pub stock_backups: Vec<BackupChoice>,
    pub bluetooth_backups: Vec<BackupChoice>,
    /// Why the `root.bin` the owner chose cannot be used.
    pub bluetooth_problem: Option<String>,
    /// The backup chosen in the recovery's list.
    pub picked: usize,
    /// The setup restore puts the network settings back too.
    pub network: bool,
    pub reset_disable: bool,
    pub reset_user: Entity<TextField>,
    pub reset_password: Entity<TextField>,
    pub reset_confirm: Entity<TextField>,
    pub reset_problem: Option<&'static str>,
    pub run: InstallStep,
    /// The job that ran (or runs).
    pub job: Option<Job>,
}

impl MaintainStep {
    pub fn new(cx: &mut Context<Setup>) -> Self {
        let address = cx.new(|cx| TextField::new("Address", "For example 192.168.1.50", cx));
        if USB_PICKER {
            let mut previous = String::new();
            cx.observe(&address, move |view, field, cx| {
                let value = field.read(cx).text().trim();
                if previous != value {
                    previous = value.to_owned();
                    if view.step == HUB && view.maintain.manual_address {
                        view.clear_picker_problem();
                    }
                    cx.notify();
                }
            })
            .detach();
        }
        Self {
            address,
            manual_address: false,
            nearby: None,
            usb_unit: None,
            #[cfg(desktop_owner)]
            usb_identity: None,
            #[cfg(desktop_owner)]
            usb_approval: None,
            finding: None,
            looking: false,
            problem: None,
            info: None,
            details: false,
            release: None,
            recovery: None,
            setup_backups: Vec::new(),
            switch_backups: Vec::new(),
            stock_backups: Vec::new(),
            bluetooth_backups: Vec::new(),
            bluetooth_problem: None,
            picked: 0,
            network: false,
            reset_disable: true,
            reset_user: cx.new(|cx| {
                let mut field = TextField::new("Admin username", text::USER_NAME_HINT, cx);
                field.set_text(account::DEFAULT_USER, cx);
                field
            }),
            reset_password: cx
                .new(|cx| TextField::new("New Hub password", text::PASSWORD_HINT, cx).password()),
            reset_confirm: cx.new(|cx| {
                TextField::new("Confirm new Hub password", text::PASSWORD_AGAIN_HINT, cx).password()
            }),
            reset_problem: None,
            run: InstallStep::default(),
            job: None,
        }
    }

    /// The recoveries this Hub can have, with the backups this computer holds for it.
    pub fn recoveries(&self) -> Vec<Recovery> {
        let Some(info) = &self.info else {
            return Vec::new();
        };
        let mut found = Vec::new();
        // First: it is what is wrong with this Hub. Offered without a backup too, to choose one.
        if info.bluetooth_files_missing() {
            found.push(Recovery::Bluetooth);
        }
        if info.mode == Mode::Current && info.runs_harmony_ng() && !self.setup_backups.is_empty() {
            found.push(Recovery::SetupBackup);
        }
        if info.mode == Mode::Current && !self.switch_backups.is_empty() {
            found.push(Recovery::LogitechFirmware);
        }
        if info.mode == Mode::Stock && !self.stock_backups.is_empty() {
            found.push(Recovery::LogitechSetup);
        }
        if info.mode == Mode::Current && info.runs_harmony_ng() {
            found.push(Recovery::ResetLogin);
        }
        found
    }

    fn backups(&self, recovery: Recovery) -> &[BackupChoice] {
        match recovery {
            Recovery::SetupBackup => &self.setup_backups,
            Recovery::LogitechFirmware => &self.switch_backups,
            Recovery::LogitechSetup => &self.stock_backups,
            Recovery::ResetLogin => &[],
            Recovery::Bluetooth => &self.bluetooth_backups,
        }
    }

    /// The job the screen is set to run.
    pub fn job(&self, flow: Flow) -> Option<Job> {
        match flow {
            Flow::Update => (self.info.as_ref()?.mode == Mode::Current).then_some(Job::Update),
            Flow::Recover => {
                let recovery = self.recovery?;
                if recovery == Recovery::ResetLogin {
                    return Some(Job::ResetLogin {
                        action: ResetAction::DisableAuth,
                    });
                }
                let backup = self.backups(recovery).get(self.picked)?.path.clone();
                Some(match recovery {
                    Recovery::SetupBackup => Job::RestoreSetup {
                        backup,
                        network: self.network,
                    },
                    Recovery::LogitechFirmware => Job::Rollback { backup },
                    Recovery::LogitechSetup => Job::RestoreStock { backup },
                    Recovery::Bluetooth => Job::Bluetooth { backup },
                    Recovery::ResetLogin => unreachable!(),
                })
            }
            Flow::Install | Flow::Plugins | Flow::Remotes => None,
        }
    }
}

impl Setup {
    /// Back to the start screen; what the flows found is kept for a second visit.
    pub fn go_start(&mut self, cx: &mut Context<Self>) {
        if self.copying_stock() || self.stock_fw_unsettled() {
            return;
        }
        #[cfg(desktop_owner)]
        {
            self.start_choice = None;
            self.start_scan = Default::default();
            self.managed_hub = None;
            self.maintain.usb_identity = None;
        }
        self.stock_backup = None;
        self.stock_fw = None;
        self.lan_install = None;
        self.lan_stock = None;
        self.backup_approval = None;
        self.backup_rehearsal = None;
        #[cfg(desktop_pick)]
        self.owner_pick.reset();
        #[cfg(target_os = "android")]
        {
            self.mobile.review_recovery = false;
            self.mobile.recovery_message = None;
            self.maintain
                .reset_password
                .update(cx, |field, cx| field.set_text("", cx));
            self.maintain
                .reset_confirm
                .update(cx, |field, cx| field.set_text("", cx));
        }
        self.disconnect_accounts(cx);
        self.maintain.finding = None;
        self.clear_upgrade_wifi(cx);
        if self.upgrade.take().is_some() {
            self.plugins.session = None;
            self.remotes.session = None;
        }
        self.flow = None;
        #[cfg(desktop_owner)]
        self.reset_owner(cx);
        self.remote_review = Default::default();
        self.step = 0;
        self.plugins.after_install = false;
        self.plugins.resume_devices = false;
        self.plugins.matter_direct = false;
        self.plugins.close_matter();
        self.close_device();
        self.close_connect_app();
        self.remotes.stop();
        self.remotes.after_install = false;
        cx.notify();
    }

    pub fn begin(&mut self, flow: Flow, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_for(flow, None, window, cx);
    }

    fn begin_for(
        &mut self,
        flow: Flow,
        selected: Option<HubChoice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        #[cfg(desktop_owner)]
        {
            self.start_scan = Default::default();
            self.managed_hub = None;
        }
        #[cfg(target_os = "android")]
        {
            self.mobile.recovery_message = None;
            self.mobile.review_recovery = false;
        }
        self.gear = None;
        self.gear_start = false;
        self.gear_demo = None;
        #[cfg(desktop_pick)]
        self.owner_pick.reset();
        if (cfg!(feature = "upgrade-only") && flow == Flow::Install)
            || (cfg!(feature = "existing-hub") && flow == Flow::Recover)
        {
            return;
        }
        self.disconnect_accounts(cx);
        self.flow = Some(flow);
        self.step = 0;
        self.maintain.nearby = None;
        #[cfg(desktop_owner)]
        if matches!(flow, Flow::Update | Flow::Recover) {
            self.reset_owner(cx);
            self.maintain.info = None;
            self.maintain.problem = None;
            self.maintain.looking = false;
        }
        if flow == Flow::Update {
            self.upgrade = None;
            self.managing = false;
            self.maintain.problem = None;
            self.maintain.info = None;
            self.maintain.looking = false;
        }
        if flow == Flow::Update || (USB_PICKER && flow != Flow::Install) {
            self.maintain.manual_address = false;
            self.maintain
                .address
                .update(cx, |field, cx| field.set_text("", cx));
        }
        if flow == Flow::Install {
            #[cfg(all(target_os = "linux", not(desktop_owner)))]
            {
                self.detection = Detection::Looking;
            }
            self.looking_since = Some(Instant::now());
            self.install = InstallStep::default();
            self.install_unit = None;
            self.lan_install = None;
            self.lan_stock = None;
            self.stock_backup = None;
            self.stock_fw = None;
            self.backup_approval = None;
            self.backup_rehearsal = None;
            #[cfg(desktop_owner)]
            self.reset_owner(cx);
            #[cfg(not(any(target_os = "android", desktop_owner)))]
            {
                self.missing_stock_key = cfg!(feature = "owner-setup")
                    && self.backend == Backend::Usb
                    && !install::has_owner_key();
            }
            self.old_setup = None;
        } else {
            self.find_hubs_for(selected, cx);
            if USB_PICKER {
                window.focus(&self.focus, cx);
            } else {
                window.focus(&self.maintain.address.read(cx).focus_handle(cx), cx);
            }
        }
        cx.notify();
    }

    /// Keep the discovery name for display only. Connections always use the selected address
    /// and the existing identity checks, even if two Hubs have the same name.
    pub(super) fn selected_hub_name(&self, flow: Flow, address: &str) -> Option<String> {
        let m = &self.maintain;
        let rows = m.nearby.as_deref()?;
        let choices = hub_choices(rows, self.found(), m.usb_unit, flow, &self.ram);
        choices
            .into_iter()
            .find(|c| c.usable && c.address == address && !c.name.trim().is_empty())
            .map(|c| c.name)
    }

    fn clear_picker_problem(&mut self) {
        match self.flow {
            Some(Flow::Update | Flow::Recover) => self.maintain.problem = None,
            Some(Flow::Plugins) => self.plugins.problem = None,
            Some(Flow::Remotes) => self.remotes.problem = None,
            _ => {}
        }
    }

    fn select_hub_address(&mut self, address: &str, manual: bool, cx: &mut Context<Self>) {
        self.maintain.manual_address = manual;
        self.clear_picker_problem();
        self.maintain
            .address
            .update(cx, |f, cx| f.set_text(address, cx));
        cx.notify();
    }

    /// Asks the network for its Harmony-NG Hubs, off the UI thread (about a second and a half).
    pub fn find_hubs(&mut self, cx: &mut Context<Self>) {
        self.find_hubs_for(None, cx);
    }

    fn find_hubs_for(&mut self, selected: Option<HubChoice>, cx: &mut Context<Self>) {
        #[cfg(desktop_owner)]
        let owner = {
            self.maintain.usb_approval = None;
            (
                self.owner.key.clone(),
                self.owner.hosts.clone(),
                self.owner.generation.clone(),
            )
        };
        #[cfg(desktop_owner)]
        {
            self.maintain.usb_identity = None;
        }
        let initial = self.maintain.nearby.take().is_none();
        let flow = self.flow;
        let backend = self.backend;
        self.maintain.finding = Some(cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { backend.find_hubs() })
                .await;
            #[cfg(desktop_owner)]
            let (usb_identity, usb_unit, live_usb, approval) = if backend == Backend::Usb
                && found
                    .iter()
                    .any(|h| h.address == hng_core::remote::usb_net::HUB_IP)
            {
                cx.background_executor()
                    .spawn(async move {
                        // Refresh the HID address after a network change. When
                        // sign-in is enabled the status API may be unavailable.
                        let identity = hng_core::hub_ssh::UsbIdentity::read();
                        let unit = detect::usb_unit();
                        let approval = identity.as_ref().and_then(|id| {
                            if owner.0.is_none() {
                                let defaults = owner_files::Choices::management();
                                return owner_files::usb::lookup(
                                    id,
                                    defaults.key.as_deref()?,
                                    defaults.hosts.as_deref(),
                                );
                            }
                            owner_files::usb::lookup(id, owner.0.as_deref()?, owner.1.as_deref())
                        });
                        (identity, unit, Some(backend.look()), approval)
                    })
                    .await
            } else {
                let live = if backend == Backend::Usb && selected.is_some() {
                    Some(cx.background_executor().spawn(async move { backend.look() }).await)
                } else {
                    None
                };
                (None, None, live, None)
            };
            this.update(cx, |this, cx| {
                #[cfg(desktop_owner)]
                {
                    this.maintain.usb_identity = usb_identity;
                    if Arc::ptr_eq(&this.owner.generation, &owner.2) {
                        this.maintain.usb_approval = approval;
                    }
                    this.maintain.usb_unit = usb_unit;
                    if let Some(detection) = live_usb {
                        if selected.is_some() || matches!(detection, Detection::Found(_)) {
                            this.detection = detection;
                        }
                    }
                }
                let mut found = found;
                if backend == Backend::Simulated && this.flow == Some(Flow::Update) {
                    for hub in &mut found {
                        hub.version = Some("4.0.0".into());
                    }
                }
                if USB_PICKER
                    && this.flow == flow
                    && this.step == HUB
                    && !this.accounts.first
                    && !this.maintain.manual_address
                    && !this.maintain.looking
                    && this.plugins.busy.is_none()
                    && this.remotes.busy.is_none()
                {
                    if let Some(flow) = flow {
                        let choices = hub_choices(
                            &found,
                            this.found(),
                            this.maintain.usb_unit,
                            flow,
                            &this.ram,
                        );
                        let address = this.maintain.address.read(cx).text().trim();
                        if let Some(selected) = &selected {
                            // Resolve the selected endpoint again before offering the access check.
                            if address.is_empty() {
                                if let Some(next) = selected.refreshed_address(&choices) {
                                    this.select_hub_address(next, false, cx);
                                } else {
                                    this.maintain.problem = Some(install::Stop::new(
                                        "Your selection changed",
                                        "Setup couldn’t find the same Hub. Check its connection and choose the Hub again.",
                                    ));
                                }
                            }
                        } else if let Some(next) = suggested_address(&choices, address, initial) {
                            this.select_hub_address(next, false, cx);
                        }
                        if choices.is_empty() {
                            this.maintain.manual_address = true;
                        }
                    }
                }
                this.maintain.nearby = Some(found);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    #[cfg(target_os = "linux")]
    fn usb_diagnostics(&self, cx: &mut Context<Self>) -> impl IntoElement {
        action_row(
            "usb",
            "Check USB connection",
            "Test a Hub or touchscreen without changing settings or firmware.",
            cx,
            |this, _, cx| {
                this.usb_page = linux::UsbPage::Ready(linux::DeviceKind::Hub);
                cx.notify();
            },
        )
    }

    pub fn start_screen(&self, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(target_os = "android")]
        if !self.managing {
            return self.mobile_home(cx).into_any_element();
        }
        #[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
        if let Some(page) = &self.lan_backup {
            return page.view(self.narrow, cx);
        }
        // the start screen watches USB too (`looks_on_usb`): installing needs a Hub plugged in
        let look = match &self.detection {
            Detection::Looking => HubLook::Unplugged,
            Detection::Found(_) => HubLook::Live,
            Detection::Problem { .. } => HubLook::Idle,
        };
        let (heading, help) = match &self.detection {
            Detection::Found(status) => match status.system {
                System::Stock { .. } if cfg!(feature = "owner-setup") => (
                    "Set up your Logitech Hub",
                    "Back up settings before you decide whether to install. Your Hub must already accept your Harmony owner key.",
                ),
                System::Stock { .. } => ("Your Hub is connected", "Check Wi-Fi and choose which settings to keep. You’ll review everything before installation."),
                System::HarmonyNg => ("Your Hub runs Harmony-NG", "Upgrade your existing setup over Wi-Fi or manage this Hub."),
                System::Unknown => ("Check the USB connection", "Setup could not identify the firmware. Wait for the Hub to start, then reconnect the data cable."),
            },
            Detection::Looking if cfg!(feature = "owner-setup") => (
                "Set up or upgrade your Hub",
                "Connect a Logitech Hub with existing owner access by USB, or upgrade Harmony-NG over Wi-Fi. Both need your Hub’s owner key.",
            ),
            Detection::Looking => ("Set up or upgrade your Hub", "Connect a new Hub by USB, or upgrade an existing Harmony-NG Hub over Wi-Fi."),
            Detection::Problem { .. } => ("Check the USB connection", "Resolve the connection issue below. Setup will check again automatically."),
        };
        let (badge_color, badge_label, badge_pulsing) = match &self.detection {
            Detection::Found(_) => (theme::live(), "Connected via USB", false),
            #[cfg(desktop_owner)]
            Detection::Looking if self.start_choice.is_none() => {
                (theme::primary(), "USB optional", false)
            }
            Detection::Looking => (theme::primary(), "Waiting for USB", true),
            Detection::Problem { .. } => (theme::warning(), "USB needs attention", false),
        };
        let illustration = div()
            .flex_none()
            .w(px(276.0))
            .py(px(24.0))
            .px(px(20.0))
            .rounded(px(theme::RADIUS_CARD))
            .bg(theme::surface_elevated())
            .border_1()
            .border_color(theme::border_subtle())
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .child(hub_illustration(look))
            .child(
                div()
                    .text_size(px(17.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.found().map_or("Harmony Hub", |hub| hub.model.name())),
            )
            .child(div().flex().justify_center().child(status_chip(
                badge_color,
                badge_label,
                badge_pulsing,
            )));
        if self.managing {
            return self.management_screen(cx).into_any_element();
        }
        let manage = |this: &mut Setup, _: &mut Window, cx: &mut Context<Setup>| {
            #[cfg(desktop_owner)]
            {
                this.managed_hub = None;
            }
            this.managing = true;
            cx.notify();
        };
        #[cfg(desktop_owner)]
        if !cfg!(feature = "upgrade-only") {
            let panel = div().flex().flex_col().gap_3();

            match self.start_choice {
                Some(Flow::Install) => {
                    let body = panel
                        .child(action_row(
                            "start-manual-update",
                            "Update a Harmony-NG Hub",
                            "Look for connected Hubs again or enter an address.",
                            cx,
                            |v, w, cx| v.begin(Flow::Update, w, cx),
                        ))
                        .child(action_row(
                            "start-lan-install",
                            "Pro 2400 over LAN",
                            "Check the model and save Logitech settings before installing.",
                            cx,
                            |v, w, cx| v.start_lan_install(w, cx),
                        ))
                        .child(self.lan_button(cx));
                    #[cfg(target_os = "linux")]
                    let body = body.child(self.usb_diagnostics(cx));
                    return step_layout(
                        self.narrow,
                        illustration,
                        "Other connections",
                        "For a Logitech Hub on USB, connect its data cable and return to the Hub list.",
                        body,
                        div().flex().child(secondary_button(
                            "home-back", "Back", cx, |v, _, cx| {
                                v.start_choice = None;
                                cx.notify()
                            },
                        )),
                    ).into_any_element();
                }
                Some(Flow::Remotes) => {
                    let body = panel
                        .child(action_row(
                            "setup-remote",
                            "Touchscreen over USB",
                            if cfg!(factory_install) {
                                "Connect the remote directly to this computer to set it up, back it up or update it."
                            } else {
                                "Connect the remote directly to this computer to back up and update it."
                            },
                            cx,
                            |v, _, cx| v.open_handset(cx),
                        ))
                        .child(action_row(
                            "paired-remotes",
                            "Remotes paired to a Hub",
                            "Choose a USB or LAN Hub to check firmware and pairing.",
                            cx,
                            |v, w, cx| v.begin(Flow::Remotes, w, cx),
                        ));
                    return step_layout(
                        self.narrow,
                        illustration,
                        "Update a remote",
                        "Choose how your remote is connected.",
                        body,
                        div().flex().child(secondary_button(
                            "home-back",
                            "Back",
                            cx,
                            |v, _, cx| {
                                v.start_choice = None;
                                cx.notify()
                            },
                        )),
                    )
                    .into_any_element();
                }
                _ => {}
            }
            let body = self.start_hub_list(cx)
                .child(action_row(
                    "manage",
                    "Manage",
                    "Configure devices, activities, Matter and remotes, or restore a backup.",
                    cx,
                    manage,
                ))
                .child(action_row(
                    "remote-options",
                    if cfg!(factory_install) {
                        "Set up or update remote"
                    } else {
                        "Update remote"
                    },
                    if cfg!(factory_install) {
                        "Set up or update a touchscreen by USB, or check paired remotes."
                    } else {
                        "Update a touchscreen by USB or check paired remotes."
                    },
                    cx,
                    |v, _, cx| {
                        v.start_choice = Some(Flow::Remotes);
                        cx.notify()
                    },
                ));
            return step_layout(
                self.narrow,
                illustration,
                "Choose your Hub",
                "Setup checks for Logitech or Harmony-NG software. You’ll review any changes before they start.",
                body,
                div(),
            )
            .into_any_element();
        }
        #[cfg(target_os = "linux")]
        if matches!(self.usb_page, linux::UsbPage::Closed) {
            let install = !cfg!(feature = "upgrade-only");
            let remote = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                this.open_handset(cx);
            };
            let choices = div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .when(install, |v| {
                            v.child(primary_button(
                                "install",
                                "Install on a Hub",
                                true,
                                cx,
                                |this, window, cx| this.begin(Flow::Install, window, cx),
                            ))
                        })
                        .child(secondary_button(
                            "setup-remote",
                            if install && !cfg!(feature = "owner-setup") {
                                "Install on a remote"
                            } else {
                                "Update a remote"
                            },
                            cx,
                            remote,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(secondary_button("manage", "Manage a Hub", cx, manage))
                        .child(secondary_button(
                            "upgrade",
                            "Upgrade a Hub",
                            cx,
                            |this, window, cx| this.begin(Flow::Update, window, cx),
                        )),
                )
                .child(self.usb_diagnostics(cx));
            #[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
            let choices = choices.child(self.lan_button(cx));
            return step_layout(
                self.narrow,
                illustration,
                if install { "Set up a Hub or remote" } else { "Manage your Harmony-NG Hub" },
                if install && cfg!(feature = "owner-setup") {
                    match &self.detection {
                        Detection::Found(status) if matches!(status.system, System::Stock { .. }) =>
                            "Logitech Hub detected. To back up or install, choose the owner key and trusted hosts already in use for this Hub.",
                        Detection::Problem { detail, .. } => detail.as_str(),
                        Detection::Found(_) => help,
                        Detection::Looking => "Connect a Logitech Hub with existing owner access by USB, or manage Harmony-NG over Wi-Fi.",
                    }
                } else if install {
                    "Install Harmony-NG on a standard Logitech Hub or touchscreen remote. Manage existing Hubs on your local network."
                } else {
                    "Connect to an existing Harmony-NG Hub on this network."
                },
                choices,
                div(),
            ).into_any_element();
        }
        if cfg!(feature = "existing-hub") {
            return step_layout(
                self.narrow,
                hub_illustration(HubLook::Idle),
                "Your Harmony-NG Hub",
                "Use your local network to manage devices, remotes, sign-in and Matter.",
                div().flex().flex_col().gap_4()
                    .child(div().flex().child(primary_button(
                        "manage", "Manage a Hub", true, cx, manage,
                    )))
                    .child(div().text_color(theme::text_variant()).child(format!(
                        "Updating to {} requires the matching Hub files and your owner key. Setup backs up your settings first. Keep newer firmware in place.",
                        install::preview_version()
                    )))
                    .child(div().flex().child(secondary_button(
                        "upgrade", "Review update", cx,
                        |this, window, cx| this.begin(Flow::Update, window, cx),
                    ))),
                div(),
            ).into_any_element();
        }
        if cfg!(feature = "upgrade-only") {
            return step_layout(
                self.narrow,
                hub_illustration(HubLook::Idle),
                "Upgrade your Harmony-NG Hub",
                "Use the computer with your owner key on the same Wi-Fi network as your Hub. Keep your devices and activities.",
                div().flex().flex_col().gap_4()
                    .child(div().text_color(theme::text_variant()).child("For Hubs and remotes already running Harmony-NG. This preview cannot convert Logitech devices."))
                    .child(div().flex().child(primary_button("upgrade", "Upgrade Harmony-NG", true, cx,
                        |this, window, cx| this.begin(Flow::Update, window, cx))))
                    .child(div().flex().flex_wrap().gap_2()
                        .child(secondary_button("manage", "Manage a Hub", cx, manage))
                        .child(secondary_button("setup-remote", "Update a remote", cx, |this, _, cx| this.open_handset(cx)))),
                div(),
            ).into_any_element();
        }
        let stock = matches!(
            self.found().map(|hub| &hub.system),
            Some(System::Stock { .. })
        );
        let upgrade = |this: &mut Setup, window: &mut Window, cx: &mut Context<Setup>| {
            this.begin(Flow::Update, window, cx)
        };
        let upgrade_card = div()
            .id("upgrade")
            .debug_selector(|| "upgrade".to_owned())
            .role(Role::Button)
            .aria_label("Upgrade Harmony-NG")
            .children(android_node("Upgrade Harmony-NG", AndroidRole::Button))
            .focusable()
            .tab_stop(true)
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .p(px(16.0))
            .rounded(px(theme::RADIUS_SMALL_CARD))
            .bg(if !stock {
                theme::primary_container()
            } else {
                theme::card()
            })
            .border_1()
            .border_color(if !stock {
                Rgba {
                    a: 0.45,
                    ..theme::primary()
                }
            } else {
                theme::border_subtle()
            })
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(theme::primary_container())
                    .border_color(theme::primary())
            })
            .on_click(cx.listener(move |this, _, window, cx| upgrade(this, window, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if !stock {
                                theme::on_primary_container()
                            } else {
                                theme::text()
                            })
                            .child("Upgrade Harmony-NG"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(19.0))
                            .text_color(theme::text_variant())
                            .child("Update an existing Harmony-NG Hub over your Wi-Fi network."),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded_full()
                    .bg(if !stock {
                        theme::primary()
                    } else {
                        theme::key_raised()
                    })
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if !stock {
                        theme::on_primary()
                    } else {
                        theme::text()
                    })
                    .child("Upgrade"),
            );
        let remote_label = if cfg!(feature = "owner-setup") {
            "Update a remote"
        } else {
            "Set up a remote"
        };
        let remote_detail = if cfg!(feature = "owner-setup") {
            "Update a Harmony-NG touchscreen over USB."
        } else {
            "Install or update touchscreen remotes over USB."
        };
        step_layout(
            self.narrow,
            illustration,
            heading,
            help,
            div()
                .flex()
                .flex_col()
                .gap_5()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(section_eyebrow("USB HUB"))
                        .child(self.usb_card(cx)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(section_eyebrow("NETWORK & REMOTES"))
                        .child(upgrade_card)
                        .map(|cards| {
                            #[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
                            let cards = cards
                                .child(div().flex().child(secondary_button(
                                    "start-lan-install",
                                    "Set up Hub over LAN (Pro 2400)",
                                    cx,
                                    |this, window, cx| this.start_lan_install(window, cx),
                                )))
                                .child(self.lan_button(cx));
                            cards
                        })
                        .child(
                            div()
                                .flex()
                                .gap_3()
                                .child(start_tile(
                                    "manage",
                                    "⚙".into_any_element(),
                                    "Manage a Hub",
                                    "Devices, remotes, Matter & sign-in.",
                                    cx,
                                    manage,
                                ))
                                .child(start_tile(
                                    "setup-remote",
                                    "◫".into_any_element(),
                                    remote_label,
                                    remote_detail,
                                    cx,
                                    |this, _, cx| this.open_handset(cx),
                                )),
                        ),
                ),
            div(),
        )
        .into_any_element()
    }

    fn management_screen(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |a: AnyElement, b: AnyElement| div().flex().gap_3().child(a).child(b);
        #[cfg(desktop_owner)]
        let selected = self.managed_hub.clone();
        #[cfg(not(desktop_owner))]
        let selected: Option<HubChoice> = None;
        let title = selected
            .as_ref()
            .map_or_else(|| "Manage an existing Hub".to_owned(), |hub| format!("Manage {}", hub.name));
        let subtitle = selected
            .as_ref()
            .map_or_else(
                || {
                    if cfg!(desktop_owner) {
                        "Choose a task, then select a USB or LAN Hub.".to_owned()
                    } else {
                        "Choose a task, then select a Harmony-NG Hub on your network.".to_owned()
                    }
                },
                |hub| format!("{} · Choose what to configure.", hub.detail),
            );
        let matter_hub = selected.clone();
        let devices_hub = selected.clone();
        let remotes_hub = selected.clone();
        let update_hub = selected.clone();
        let recover_hub = selected.clone();
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Idle),
            title,
            subtitle,
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(action_row(
                    "hub-access",
                    "Hub access",
                    if hng_desktop::account_form::supports_saved(account::App::Setup) {
                        "Set up sign-in, connect other apps or forget a Hub."
                    } else {
                        "Set up sign-in or connect other apps."
                    },
                    cx,
                    |this, window, cx| this.open_account(window, cx),
                ))
                .child(action_row(
                    "start-matter",
                    "Matter",
                    "Connect Apple Home, Google Home, Alexa or Home Assistant.",
                    cx,
                    move |this, window, cx| {
                        this.begin_for(Flow::Plugins, matter_hub.clone(), window, cx);
                        this.plugins.matter_direct = true;
                    },
                ))
                .when(cfg!(target_os = "android"), |body| {
                    body.child(action_row(
                        "android-plugins",
                        "More plugins",
                        "Browse the full library, configure plugins or remove them.",
                        cx,
                        |this, window, cx| this.begin(Flow::Plugins, window, cx),
                    ))
                    .child(action_row(
                        "android-handset",
                        "Update touchscreen",
                        "Check a Harmony-NG touchscreen over USB and back it up before updating.",
                        cx,
                        |this, _, cx| this.open_handset(cx),
                    ))
                })
                .child(row(
                    start_tile(
                        "start-plugins",
                        "+".into_any_element(),
                        "Devices",
                        "Add infrared devices and network plugins.",
                        cx,
                        move |this, window, cx| {
                            this.begin_for(Flow::Plugins, devices_hub.clone(), window, cx);
                            this.gear_start = true
                        },
                    )
                    .into_any_element(),
                    start_tile(
                        "start-remotes",
                        mini_remote(),
                        "Remotes",
                        "Pair remotes and test buttons.",
                        cx,
                        move |this, window, cx| {
                            this.begin_for(Flow::Remotes, remotes_hub.clone(), window, cx);
                            this.gear_start = true
                        },
                    )
                    .into_any_element(),
                ))
                .when(!cfg!(feature = "existing-hub"), |panel| {
                    panel.child(row(
                        start_tile(
                            "start-update",
                            "↑".into_any_element(),
                            if cfg!(target_os = "android") {
                                "Upgrade"
                            } else {
                                "Upgrade Harmony-NG"
                            },
                            "Hub, Matter and remotes.",
                            cx,
                            move |this, window, cx| {
                                this.begin_for(Flow::Update, update_hub.clone(), window, cx)
                            },
                        )
                        .into_any_element(),
                        start_tile(
                            "start-recover",
                            if cfg!(target_os = "android") {
                                hng_desktop::icons::glyph("Back", 0x65d7ff, 17.).into_any_element()
                            } else {
                                "↩".into_any_element()
                            },
                            "Recovery",
                            "Restore a backup or Logitech firmware.",
                            cx,
                            move |this, window, cx| {
                                this.begin_for(Flow::Recover, recover_hub.clone(), window, cx)
                            },
                        )
                        .into_any_element(),
                    ))
                }),
            div().flex().child(secondary_button(
                "back-to-setup",
                "Back",
                cx,
                |this, _, cx| {
                    #[cfg(desktop_owner)]
                    {
                        this.managed_hub = None;
                    }
                    this.managing = false;
                    cx.notify();
                },
            )),
        )
    }

    pub(super) fn usb_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (color, title, detail) = match &self.detection {
            Detection::Found(hub) => {
                let (color, title) = match &hub.system {
                    System::Stock { version, .. } => (theme::live(),version.as_ref()
                        .map(|v|format!("Logitech firmware {v}")).unwrap_or_else(||"Logitech firmware".to_owned())),
                    System::HarmonyNg => (theme::live(), "Harmony-NG installed".to_owned()),
                    System::Unknown => (theme::warning(), "Unknown firmware".to_owned()),
                };
                #[cfg(desktop_owner)]
                let detail = match hub.system {
                    System::HarmonyNg => "Choose Update or Manage on the main screen.".to_owned(),
                    System::Unknown => "Wait for the Hub to start or reconnect the USB data cable.".to_owned(),
                    System::Stock { .. } => self.hub_network().and_then(|w| w.address.as_deref())
                        .map_or_else(|| "Wi-Fi setup needed for installation".to_owned(), |address| format!("Wi-Fi connected  |  {address}")),
                };
                #[cfg(not(desktop_owner))]
                let detail = self.hub_network().and_then(|w|w.address.as_deref())
                    .map_or_else(||"Wi-Fi setup needed".to_owned(), |address|format!("Wi-Fi connected  ·  {address}"));
                (color,title,detail)
            },
            Detection::Looking if cfg!(target_os = "android") => (theme::primary(), "Connect a Hub over USB".to_owned(),
                "Use a USB host adapter and a micro-USB data cable. Power the Hub and allow access when prompted.".to_owned()),
            Detection::Looking => (theme::primary(), "Looking for your Hub…".to_owned(),
                "Allow a minute for startup. If the light is on but nothing appears, try another cable or USB port.".to_owned()),
            Detection::Problem{title,detail} => (theme::warning(),(*title).to_owned(),detail.clone()),
        };
        let can_start = matches!(
            self.found().map(|hub| &hub.system),
            Some(System::Stock { .. })
        );
        let pulsing = matches!(self.detection, Detection::Looking);
        let dot = div().flex_none().size(px(9.0)).rounded_full().bg(color);
        let dot = if pulsing {
            dot.with_animation(
                "usb-card-dot",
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
            .flex()
            .items_center()
            .gap_3()
            .p(px(18.0))
            .rounded(px(theme::RADIUS_SMALL_CARD))
            .bg(theme::card())
            .border_1()
            .border_color(Rgba { a: 0.40, ..color })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div().flex().items_center().gap_2().child(dot).child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(19.0))
                            .text_color(theme::text_variant())
                            .child(detail),
                    ),
            )
            .when(can_start, |card| {
                card.child(div().flex_none().child(primary_button(
                    "start-install",
                    "Set up Hub",
                    true,
                    cx,
                    |this, window, cx| this.begin(Flow::Install, window, cx),
                )))
            })
    }

    /// Which Hub: those this computer knows, or an address.
    pub fn hub_step(&self, flow: Flow, cx: &mut Context<Self>) -> impl IntoElement {
        let m = &self.maintain;
        let typed = m.address.read(cx).text().trim().to_owned();
        let (looking, problem) = if flow == Flow::Plugins {
            (self.plugins.busy.is_some(), self.plugins.problem.as_ref())
        } else if flow == Flow::Remotes {
            (self.remotes.busy.is_some(), self.remotes.problem.as_ref())
        } else {
            (m.looking, m.problem.as_ref())
        };
        let mut content = div().flex().flex_col().gap_2();
        let usb = match &self.detection {
            Detection::Found(status) => Some(status),
            _ => None,
        };
        let mut show_address = !USB_PICKER || m.manual_address;
        let invalid_address =
            USB_PICKER && !typed.is_empty() && hng_core::net::Host::parse(&typed).is_err();
        if USB_PICKER && looking {
            let name = self
                .selected_hub_name(flow, &typed)
                .unwrap_or_else(|| "Selected Hub".into());
            content = content
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .child(typed.clone());
        } else {
            match &m.nearby {
                None => {
                    content = content.child(div().flex().child(status_chip(
                        theme::primary(),
                        if cfg!(desktop_owner) {
                            "Looking for USB and LAN Hubs..."
                        } else {
                            "Looking for Hubs on your network…"
                        },
                        true,
                    )));
                }
                Some(found) => {
                    let choices = hub_choices(found, usb, m.usb_unit, flow, &self.ram);
                    if choices.is_empty() {
                        show_address = true;
                        let help = if USB_PICKER {
                            match usb.map(|hub| &hub.system) {
                                Some(System::Stock { .. }) if flow != Flow::Recover =>
                                    "Go back to install on the Logitech USB Hub, or enter another Hub’s address.",
                                Some(System::HarmonyNg) =>
                                    "The USB Hub hasn’t answered yet. Let it finish starting, check the data cable and choose Look again.",
                                _ => "Connect one Harmony-NG Hub with a USB data cable or join its home network. Check that the Hub has power, then choose Look again.",
                            }
                        } else {
                            "Check that the Hub has power and is on the same network as this computer, or type its address below."
                        };
                        content = content.child(notice_card(
                            theme::primary(),
                            "No available Hubs found",
                            help,
                        ));
                    } else {
                        show_address |= !typed.is_empty()
                            && !choices.iter().any(|c| c.usable && c.address == typed);
                        content = content.child(field_label(
                            if cfg!(desktop_owner) {
                                "USB and LAN Hubs"
                            } else {
                                "Hubs on your network"
                            },
                        ));
                        let mut group = choice_group();
                        for (i, choice) in choices.into_iter().enumerate() {
                            group = group.child(hub_row(i, choice, &typed, cx));
                        }
                        content = content.child(group);
                    }
                    let mut actions = div().flex().flex_wrap().gap_2().child(secondary_button(
                        "look-again",
                        "Look again",
                        cx,
                        move |this, _, cx| {
                            this.clear_picker_problem();
                            this.find_hubs(cx);
                        },
                    ));
                    if !show_address {
                        actions = actions.child(secondary_button(
                            "manual-address",
                            "Enter address",
                            cx,
                            |this, window, cx| {
                                this.select_hub_address("", true, cx);
                                window.focus(&this.maintain.address.read(cx).focus_handle(cx), cx);
                            },
                        ));
                    }
                    content = content.child(actions);
                }
            }
            if show_address {
                content = content
                    .child(field_label("Hub address"))
                    .child(m.address.clone());
                if invalid_address {
                    content = content.child(notice_card(
                        theme::warning(),
                        "Enter just the Hub address",
                        "Use an address like 192.168.1.50 or harmony-hub.local. Leave out http://, the port and the page name.",
                    ));
                }
            }
        }
        if matches!(flow, Flow::Plugins | Flow::Remotes)
            && ((!USB_PICKER && looking) || self.accounts.first)
        {
            // Do not leave the address editable while restoring a grant or
            // while continuing an installation bound to the USB identity.
            content = div()
                .flex()
                .flex_col()
                .gap_2()
                .child(field_label("Selected Hub"))
                .child(typed.clone());
        }
        #[cfg(desktop_owner)]
        let needs_files =
            matches!(flow, Flow::Update | Flow::Recover) && self.backend == Backend::Usb;
        #[cfg(not(desktop_owner))]
        let needs_files = false;
        #[cfg(desktop_pick)]
        if matches!(flow, Flow::Update | Flow::Recover) && !looking {
            content = content.child(self.owner_pick_row(owner_pick::PickFor::Hub(None), cx));
        }
        let usb_review =
            cfg!(desktop_owner) && needs_files && typed == "192.168.7.1";
        #[cfg(desktop_owner)]
        let remembered = usb_review && m.usb_approval.is_some();
        #[cfg(not(desktop_owner))]
        let remembered = false;
        #[cfg(desktop_owner)]
        let fingerprint = m
            .usb_identity
            .as_ref()
            .filter(|_| usb_review)
            .map(|id| id.fingerprint());
        #[cfg(not(desktop_owner))]
        let fingerprint: Option<String> = None;
        #[cfg(desktop_owner)]
        let usb_ready = fingerprint.is_some() && self.owner.key.is_some();
        #[cfg(not(desktop_owner))]
        let usb_ready = false;
        if usb_review && !remembered && !looking && m.nearby.is_some() {
            content = content.child(match fingerprint.as_ref() {
                Some(pin) if usb_ready => notice_card(
                    theme::primary(),
                    "Remember this USB Hub on this computer?",
                    format!("Confirm only for a Hub you connected directly. Setup will verify its identity each time. SSH host key\n{pin}"),
                ).into_any_element(),
                Some(_) => div().into_any_element(),
                None => problem_card(
                    "Couldn’t identify the USB Hub".into(),
                    "Connect one Hub with a data cable, then choose Look again.".into(),
                ).into_any_element(),
            });
        }
        #[cfg(desktop_owner)]
        if needs_files && !looking && !invalid_address && (!USB_PICKER || !typed.is_empty()) {
            content = content.child(self.owner_controls(cx));
        }
        if self.accounts.manage {
            content = content.child(self.saved_hubs(cx));
        }
        if looking {
            let label = if flow == Flow::Update {
                "Checking Hub access and software…"
            } else {
                "Checking Hub access…"
            };
            content = content.child(status_chip(theme::primary(), label, true));
        } else if let Some(stop) = problem.filter(|_| !invalid_address) {
            let (title, detail) = picker_problem(stop, USB_PICKER && !usb_review);
            content = div()
                .flex()
                .flex_col()
                .gap_2()
                .child(problem_card(title, detail))
                .child(content);
        }
        step_layout(
            self.narrow,
            hub_illustration(if looking {
                HubLook::Searching
            } else if problem.is_some() {
                HubLook::Stopped
            } else if m.info.is_some() {
                HubLook::Live
            } else {
                HubLook::Idle
            }),
            match flow {
                Flow::Update if USB_PICKER && looking => "Checking for updates".into(),
                _ if USB_PICKER && looking => "Connecting to your Hub".into(),
                Flow::Update if USB_PICKER && !typed.is_empty() && !m.manual_address => {
                    "Review your Hub".into()
                }
                Flow::Update => "Choose a Hub to update".into(),
                Flow::Plugins if self.accounts.open() => "Choose a Hub for sign-in".into(),
                Flow::Plugins if self.plugins.matter_direct => {
                    "Which Hub should connect to your home?".into()
                }
                Flow::Plugins if cfg!(desktop_owner) && self.gear_start => {
                    "Choose a Hub to configure".into()
                }
                Flow::Plugins => text::which_hub(Device::Computer).title,
                Flow::Remotes => hng_core::hub::remotes::text::HUB_QUESTION.into(),
                _ => "Which Hub needs help?".into(),
            },
            if USB_PICKER && looking && flow == Flow::Update {
                "Keep your Hub connected. You’ll review any update before it starts.".into()
            } else if USB_PICKER && looking {
                "Keep your Hub connected while Setup checks your access.".into()
            } else if USB_PICKER && flow == Flow::Update {
                "USB uses this computer’s internet connection. You’ll review the update before anything is installed.".into()
            } else if cfg!(desktop_owner) {
                "Choose a connected USB Hub or a Hub on your local network.".into()
            } else if flow == Flow::Update {
                "Use the computer with your Hub’s owner key on the same Wi-Fi network. Setup will check your version before making changes.".into()
            } else if self.accounts.open() {
                "Use your local Hub account. Each app can have its own access.".into()
            } else if flow == Flow::Plugins {
                text::which_hub(Device::Computer).detail
            } else if flow == Flow::Remotes {
                "A Hub that runs Harmony-NG, on the same network as this computer.".into()
            } else {
                "It must be on the same network as this computer, and this computer must have \
                 installed Harmony-NG on it (or have its key)."
                    .into()
            },
            content,
            footer(
                Some(
                    secondary_button(
                        "back",
                        if self.accounts.first {
                            "Skip for now"
                        } else {
                            "Back"
                        },
                        cx,
                        |this, _, cx| {
                            if this.accounts.first {
                                this.finish_account(cx);
                                return;
                            }
                            if this.flow == Some(Flow::Update) && this.maintain.looking {
                                // This screen only checks access. Discard delayed results on Back.
                                this.maintain.looking = false;
                            }
                            if this.plugins.after_install && this.flow == Some(Flow::Plugins) {
                                this.leave_optional(false, cx);
                            } else {
                                this.go_start(cx);
                            }
                        },
                    )
                    .into_any_element(),
                ),
                primary_button(
                    "continue",
                    if looking {
                        "Checking…"
                    } else if usb_review && !remembered && usb_ready {
                        "Trust and remember USB Hub"
                    } else if flow == Flow::Update {
                        "Check for updates"
                    } else {
                        "Continue"
                    },
                    !typed.is_empty()
                        && !invalid_address
                        && !looking
                        && if usb_review {
                            usb_ready
                        } else {
                            !(needs_files && self.missing_stock_key)
                        },
                    cx,
                    move |this, _, cx| {
                        this.review_hub(
                            if remembered {
                                None
                            } else {
                                fingerprint.as_deref()
                            },
                            cx,
                        )
                    },
                ),
            ),
        )
    }

    /// Looks at the Hub off the UI thread; then the next step, or why not.
    pub fn look_at_hub(&mut self, cx: &mut Context<Self>) {
        self.review_hub(None, cx);
    }

    fn review_hub(&mut self, _shown: Option<&str>, cx: &mut Context<Self>) {
        if USB_PICKER && hng_core::net::Host::parse(self.maintain.address.read(cx).text()).is_err()
        {
            return;
        }
        if self.flow == Some(Flow::Plugins) {
            self.look_for_plugins(cx);
            return;
        }
        if self.flow == Some(Flow::Remotes) {
            self.look_for_remotes(cx);
            return;
        }
        let address = self.maintain.address.read(cx).text().trim().to_owned();
        #[cfg(desktop_owner)]
        if self.backend == Backend::Usb
            && self.missing_stock_key
            && !(cfg!(desktop_owner) && address == "192.168.7.1")
        {
            return;
        }
        if address.is_empty() || self.maintain.looking {
            return;
        }
        // Enter in the address field and automatic retries cannot grant USB trust.
        #[cfg(desktop_owner)]
        if self.backend == Backend::Usb && address == "192.168.7.1" {
            let current = self
                .maintain
                .usb_identity
                .as_ref()
                .map(|id| id.fingerprint());
            if current.is_none()
                || self.owner.key.is_none()
                || (self.maintain.usb_approval.is_none() && current.as_deref() != _shown)
            {
                cx.notify();
                return;
            }
        }
        self.maintain.looking = true;
        self.maintain.problem = None;
        let backend = self.backend;
        let flow = self.flow;
        let requested = address.clone();
        #[cfg(desktop_owner)]
        let owner = self.owner.key.clone().zip(self.owner.hosts.clone());
        #[cfg(desktop_owner)]
        let generation = self.owner.generation.clone();
        #[cfg(not(desktop_owner))]
        let chosen: Option<std::path::PathBuf> = {
            #[cfg(desktop_pick)]
            {
                self.owner_pick
                    .key
                    .clone()
                    .filter(|_| backend != Backend::Simulated)
            }
            #[cfg(not(desktop_pick))]
            None
        };
        #[cfg(desktop_owner)]
        let usb = if backend == Backend::Usb && address == "192.168.7.1" {
            Some((
                self.maintain.usb_identity.clone(),
                self.owner.key.clone(),
                self.owner.hosts.clone(),
                self.maintain.usb_approval.clone(),
            ))
        } else {
            None
        };
        let task = cx.spawn(async move |this, cx| {
            #[cfg(desktop_owner)]
            let refresh = usb.clone().filter(|(_, _, _, saved)| saved.is_none());
            let found = cx
                .background_executor()
                .spawn(async move {
                    #[cfg(desktop_owner)]
                    let access = owner
                        .filter(|_| {
                            backend == Backend::Usb
                                && !(cfg!(desktop_owner)
                                    && address == "192.168.7.1")
                        })
                        .map(|(key, hosts)| install::selected_ssh(key, hosts))
                        .transpose()?;
                    #[cfg(desktop_owner)]
                    let access = if let Some((identity, key, hosts, approval)) = &usb {
                        let id = identity.as_ref().ok_or_else(install::identity_stop)?;
                        let selected = install::confirmed_usb(
                            id,
                            key.clone().ok_or_else(install::identity_stop)?,
                            hosts.as_deref(),
                        )?;
                        if let Some(saved) = approval {
                            saved.check(id, selected.owner_revision(), hosts.as_deref())?;
                        }
                        Some(selected)
                    } else {
                        access
                    };
                    maintain::look(
                        backend,
                        &address,
                        #[cfg(desktop_owner)]
                        access,
                        #[cfg(not(desktop_owner))]
                        chosen,
                    )
                    .and_then(|mut info| {
                        #[cfg(desktop_owner)]
                        if let Some((Some(id), _, hosts, approval)) = &usb {
                            let unit = info.unit.ok_or_else(install::identity_stop)?;
                            if let Some(saved) = approval {
                                if !saved.matches(unit) {
                                    return Err(install::identity_stop());
                                }
                            } else if let Some(access) = &info.access {
                                owner_files::usb::remember(
                                    id,
                                    access.owner_revision(),
                                    hosts.as_deref(),
                                    unit,
                                );
                            }
                        }
                        if flow == Some(Flow::Update)
                            && backend != Backend::Simulated
                            && !cfg!(target_os = "android")
                        {
                            info.check_stable()?;
                        }
                        let lists = (
                            maintain::setup_backups(backend, &info),
                            maintain::switch_backups(backend, &info),
                            maintain::stock_backups(backend, &info),
                            maintain::bluetooth_backups(backend, &info),
                            maintain::release_version(backend),
                        );
                        Ok((info, lists))
                    })
                })
                .await;
            // The identity check can succeed before the release check fails.
            // A retry may reuse only the persisted approval, never a button click.
            #[cfg(desktop_owner)]
            let remembered = if let Some((Some(id), Some(key), hosts, _)) = refresh {
                cx.background_executor()
                    .spawn(async move { owner_files::usb::lookup(&id, &key, hosts.as_deref()) })
                    .await
            } else {
                None
            };
            this.update(cx, |this, cx| {
                #[cfg(desktop_owner)]
                if !Arc::ptr_eq(&generation, &this.owner.generation) {
                    return;
                }
                if this.flow != flow || this.backend != backend || !this.maintain.looking {
                    return;
                }
                if this.maintain.address.read(cx).text().trim() != requested {
                    this.maintain.looking = false;
                    cx.notify();
                    return;
                }
                #[cfg(desktop_owner)]
                if remembered.is_some() {
                    this.maintain.usb_approval = remembered;
                }
                this.hub_found(found, cx);
            })
            .ok();
        });
        self._work = vec![task];
        cx.notify();
    }

    #[allow(clippy::type_complexity)]
    pub fn hub_found(
        &mut self,
        found: Result<
            (
                HubInfo,
                (
                    Vec<BackupChoice>,
                    Vec<BackupChoice>,
                    Vec<BackupChoice>,
                    Vec<BackupChoice>,
                    Option<String>,
                ),
            ),
            install::Stop,
        >,
        cx: &mut Context<Self>,
    ) {
        let m = &mut self.maintain;
        m.looking = false;
        match found {
            Ok((info, (setup, switch, stock, bluetooth, release))) => {
                #[cfg(target_os = "android")]
                {
                    self.mobile.recovery_message = None;
                    self.mobile.review_recovery = false;
                }
                m.info = Some(info);
                m.setup_backups = setup;
                m.switch_backups = switch;
                m.stock_backups = stock;
                m.bluetooth_backups = bluetooth;
                m.bluetooth_problem = None;
                m.release = release;
                m.run = InstallStep::default();
                m.job = None;
                m.picked = 0;
                m.reset_problem = None;
                m.recovery = m.recoveries().first().copied();
                self.step = WORK;
            }
            Err(stop) => m.problem = Some(stop),
        }
        cx.notify();
    }

    /// Runs the job's phases one after the other, off the UI thread; stops at the first that
    /// fails.
    pub fn start_job(&mut self, cx: &mut Context<Self>) {
        let Some(flow) = self.flow else {
            return;
        };
        let (Some(info), Some(mut job)) = (self.maintain.info.clone(), self.maintain.job(flow))
        else {
            return;
        };
        #[cfg(target_os = "android")]
        if self.mobile.busy {
            return;
        }
        if self.maintain.run.running || self.step != WORK || self.upgrade.is_some() {
            return;
        }
        if matches!(job, Job::ResetLogin { .. }) {
            self.maintain.reset_problem = None;
            if !self.maintain.reset_disable {
                let username = self.maintain.reset_user.read(cx).text().trim().to_owned();
                let password = self.maintain.reset_password.read(cx).text().to_owned();
                let confirm = self.maintain.reset_confirm.read(cx).text().to_owned();
                if let Err(err) = account::check_new_account(&username, &password, &confirm) {
                    self.maintain.reset_problem = Some(err.message());
                    cx.notify();
                    return;
                }
                job = Job::ResetLogin {
                    action: ResetAction::set_admin(username, password),
                };
            }
        }
        if job == Job::Update
            && info
                .upgrade_issue(self.backend, self.maintain.release.as_deref())
                .is_some()
        {
            return;
        }
        let list = job.phases();
        let check_only = job == Job::Update && self.maintain.run.retry_check_only();
        let from = if check_only { list.len() - 1 } else { 0 };
        let phases = if check_only {
            self.maintain.run.phases.clone()
        } else {
            vec![PhaseState::Pending; list.len()]
        };
        let doing = Arc::new(Mutex::new(None));
        self.maintain.run = InstallStep {
            list,
            phases,
            running: true,
            doing: doing.clone(),
            ..InstallStep::default()
        };
        // The progress and result screens need only the account name. Keep
        // the password with the in-flight operation, never the UI history.
        self.maintain.job = Some(match &job {
            Job::ResetLogin {
                action: ResetAction::SetAdmin { username, .. },
            } => Job::ResetLogin {
                action: ResetAction::set_admin(username.clone(), String::new()),
            },
            other => other.clone(),
        });
        let target = maintain::Target {
            online: info.online.clone(),
            #[cfg(desktop_owner)]
            access: info.access,
            unit: info.unit,
            address: info.address,
            job,
        };
        let backend = self.backend;
        let tick = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let running = this.update(cx, |this, cx| {
                cx.notify();
                this.maintain.run.running
            });
            if !matches!(running, Ok(true)) {
                return;
            }
        });
        let task = cx.spawn(async move |this, cx| {
            for (i, phase) in list.iter().copied().enumerate().skip(from) {
                let started = this.update(cx, |this, cx| {
                    this.maintain.run.phases[i] = PhaseState::Running;
                    cx.notify();
                });
                if started.is_err() {
                    return;
                }
                let on = target.clone();
                let shared = doing.clone();
                *shared.lock().unwrap_or_else(|e| e.into_inner()) = None;
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        maintain::run(backend, phase, &on, &mut |words| {
                            *shared.lock().unwrap_or_else(|e| e.into_inner()) = Some(words)
                        })
                    })
                    .await;
                let go_on = this.update(cx, |this, cx| {
                    cx.notify();
                    let run = &mut this.maintain.run;
                    match result {
                        Ok(ran) => {
                            run.phases[i] = PhaseState::Done(ran.summary);
                            run.unconfirmed |= ran.unconfirmed;
                            if ran.installed.is_some() {
                                run.installed = ran.installed;
                            }
                            true
                        }
                        Err(stop) => {
                            run.phases[i] = PhaseState::Failed;
                            run.stop = Some(stop);
                            run.running = false;
                            false
                        }
                    }
                });
                if !matches!(go_on, Ok(true)) {
                    return;
                }
            }
            this.update(cx, |this, cx| {
                this.maintain.run.running = false;
                if matches!(this.maintain.job, Some(Job::ResetLogin { .. })) {
                    this.maintain
                        .reset_password
                        .update(cx, |f, cx| f.set_text("", cx));
                    this.maintain
                        .reset_confirm
                        .update(cx, |f, cx| f.set_text("", cx));
                }
                if flow == Flow::Update {
                    this.enter_upgrade(cx);
                } else {
                    this.step = FINISHED;
                }
                cx.notify();
            })
            .ok();
        });
        self._work = vec![task, tick];
        cx.notify();
    }

    /// Start a fresh read-only review. Any write still needs a separate confirmation.
    pub(super) fn review_update_again(&mut self, cx: &mut Context<Self>) {
        if self.flow != Some(Flow::Update) || self.step != WORK || self.maintain.run.running {
            return;
        }
        self.step = HUB;
        self.maintain.info = None;
        self.maintain.job = None;
        self.maintain.run = InstallStep::default();
        self.look_at_hub(cx);
        // A first USB approval may still be needed on the picker.
        cx.notify();
    }

    pub fn work_step(&self, flow: Flow, cx: &mut Context<Self>) -> AnyElement {
        let m = &self.maintain;
        let back = |cx: &mut Context<Self>| {
            Some(
                secondary_button("back", "Back", cx, |this, window, cx| {
                    this.step = HUB;
                    let field = this.maintain.address.read(cx).focus_handle(cx);
                    window.focus(&field, cx);
                    cx.notify();
                })
                .into_any_element(),
            )
        };
        let job = m.job.clone().or_else(|| m.job(flow));
        let busy_title = match &job {
            Some(Job::Update) => "Updating your Hub",
            Some(Job::RestoreSetup { .. }) => "Putting the setup back",
            Some(Job::Rollback { .. }) => "Going back to the Logitech firmware",
            Some(Job::RestoreStock { .. }) => "Putting the Logitech setup back",
            Some(Job::ResetLogin { .. }) => "Resetting Hub web UI sign-in",
            Some(Job::Bluetooth { .. }) => "Putting the Bluetooth settings back",
            None => "Working",
        };

        if m.run.running {
            let rollback = matches!(job, Some(Job::Rollback { .. }));
            return step_layout(
                self.narrow,
                hub_illustration(m.run.look()),
                busy_title,
                if rollback {
                    "This takes about 20 minutes. Keep the Hub plugged in and powered, and this \
                     window open: the Hub's flash is being written."
                } else {
                    "Keep the Hub plugged in and this window open. Each step is checked before \
                     the next one starts."
                },
                phase_list(&m.run, false),
                footer(
                    None,
                    primary_button("continue", "Continue", false, cx, |_, _, _| {}),
                ),
            )
            .into_any_element();
        }

        if let Some(stop) = &m.run.stop {
            return step_layout(
                self.narrow,
                hub_illustration(if stop.urgent {
                    HubLook::Urgent
                } else {
                    HubLook::Stopped
                }),
                match flow {
                    Flow::Update => "The update stopped",
                    _ => "The recovery stopped",
                },
                if stop.urgent {
                    "The Hub may be writing its flash. Keep it plugged in and powered."
                } else if flow == Flow::Update && m.run.retry_check_only() {
                    "The update was sent. Check again to confirm the restart without reinstalling or repeating the backup."
                } else if flow == Flow::Update {
                    "Review the Hub again to check what’s installed. Setup will ask before making further changes."
                } else {
                    "The steps after the one marked did not run."
                },
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(stop_card(stop, cx))
                    .child(phase_list(&m.run, true)),
                footer(
                    back(cx),
                    primary_button(
                        "try-again",
                        if flow == Flow::Update && m.run.retry_check_only() {
                            "Check again"
                        } else if flow == Flow::Update || cfg!(target_os = "android") && flow == Flow::Recover {
                            "Review again"
                        } else {
                            "Try again"
                        },
                        true,
                        cx,
                        |this, _, cx| {
                            if this.flow == Some(Flow::Update) && !this.maintain.run.retry_check_only() {
                                this.review_update_again(cx);
                            } else if cfg!(target_os = "android") && this.flow == Some(Flow::Recover) {
                                this.maintain.run = InstallStep::default();
                                this.maintain.job = None;
                                cx.notify();
                            } else {
                                this.start_job(cx);
                            }
                        },
                    ),
                ),
            )
            .into_any_element();
        }

        let Some(info) = &m.info else {
            return div().into_any_element();
        };
        let preview = InstallStep {
            list: job.as_ref().map_or(&maintain::UPDATE[..], Job::phases),
            ..InstallStep::default()
        };
        match flow {
            Flow::Update => self.update_before(info, back(cx), cx),
            _ => self.recover_before(info, &preview, back(cx), cx),
        }
    }

    fn recover_before(
        &self,
        info: &HubInfo,
        preview: &InstallStep,
        back: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = &self.maintain;
        #[cfg(target_os = "android")]
        if self.mobile.review_recovery {
            if let Some(selection) = m.job(Flow::Recover) {
                return self.confirm_recovery(info, selection, cx);
            }
        }
        let recoveries = m.recoveries();
        let mut content = div().flex().flex_col().gap_3();
        #[cfg(target_os = "android")]
        if (self.backend == Backend::Usb || cfg!(feature = "lab"))
            && info.mode == Mode::Stock
            && info.unit.is_some()
        {
            content = content.child(secondary_button(
                "settings-load",
                "Import verified settings ZIP",
                cx,
                |this, _, cx| this.import_settings(cx),
            ));
            if let Some(message) = self.mobile.recovery_message {
                content = content.child(
                    div()
                        .text_color(theme::text_variant())
                        .children(android_node(message, AndroidRole::Text))
                        .child(message),
                );
            }
        }
        if recoveries.is_empty() {
            content = content.child(problem_card(
                "No verified backups found for this Hub".to_owned(),
                match info.mode {
                    _ if cfg!(target_os = "android") => {
                        "Only backups in this app that match the selected Hub can be restored."
                    }
                    _ if cfg!(target_os = "linux") => {
                        "Setup looks in your private Harmony-NG state folder, normally ~/.local/state/harmony-ng/backups. Only matching backups are shown."
                    }
                    Mode::Stock => {
                        "Older backups without a Hub ID are kept on disk but cannot be selected here. To install Harmony-NG, go back to the start."
                    }
                    _ => {
                        "Check the release folder used for installation. Only backups that match this Hub are offered."
                    }
                }
                .to_owned(),
            ));
        }
        let mut ways = choice_group();
        for recovery in &recoveries {
            let (id, title, detail) = match recovery {
                Recovery::SetupBackup => (
                    "recover-setup",
                    "Put back a backup of its setup",
                    "Its devices, activities, remotes and Bluetooth pairings as they were. \
                     Harmony-NG itself stays as it is.",
                ),
                Recovery::LogitechFirmware => (
                    "recover-firmware",
                    "Go back to the Logitech firmware",
                    "Writes back the system saved when Harmony-NG was installed. What changed \
                     since is lost.",
                ),
                Recovery::LogitechSetup => (
                    "recover-stock",
                    "Put back its Logitech setup",
                    "The devices and activities saved from Logitech's app, on the Logitech \
                     firmware.",
                ),
                Recovery::ResetLogin => (
                    "recover-reset-login",
                    "Reset Hub web UI sign-in over SSH",
                    "Locked out after setting a password? Turn sign-in off or set a new admin \
                     account and password over SSH.",
                ),
                Recovery::Bluetooth => (
                    "recover-bluetooth",
                    "Put back its Bluetooth settings files",
                    "Bluetooth can't start: files from the Logitech firmware are missing, as after \
                     a factory reset. Copies them from the system saved when Harmony-NG was \
                     installed. Nothing else changes.",
                ),
            };
            let chosen = m.recovery == Some(*recovery);
            let pick = *recovery;
            ways = ways.child(choice_row(id, title, detail, chosen, cx, move |this, _| {
                if pick != Recovery::LogitechSetup || !cfg!(target_os = "android") {
                    this.maintain.picked = 0;
                }
                this.maintain.recovery = Some(pick);
                this.maintain.reset_problem = None;
            }));
        }
        if let Some(problem) = m
            .bluetooth_problem
            .clone()
            .filter(|_| m.recovery == Some(Recovery::Bluetooth))
        {
            content = content.child(problem_card(
                "This backup cannot be used".to_owned(),
                problem,
            ));
        }
        if !recoveries.is_empty() {
            content = content.child(ways);
        }
        if let Some(recovery) = m.recovery {
            if recovery == Recovery::ResetLogin {
                content = content.child(field_label("What should Setup do?")).child(
                    choice_group()
                        .child(choice_row(
                            "reset-disable-auth",
                            "Turn sign-in off",
                            "Disables web UI sign-in while keeping existing accounts, so you \
                                 can create or update your admin account in Setup or the web UI.",
                            m.reset_disable,
                            cx,
                            |this, _| {
                                this.maintain.reset_disable = true;
                                this.maintain.reset_problem = None;
                            },
                        ))
                        .child(choice_row(
                            "reset-set-admin",
                            "Set a new admin password",
                            "Creates or updates the chosen admin account over SSH and keeps \
                                 sign-in on.",
                            !m.reset_disable,
                            cx,
                            |this, _| {
                                this.maintain.reset_disable = false;
                                this.maintain.reset_problem = None;
                            },
                        )),
                );
                if !m.reset_disable {
                    if let Some(problem) = m.reset_problem {
                        content = content.child(problem_card(
                            "Check the new account".to_owned(),
                            problem.to_owned(),
                        ));
                    }
                    content = content
                        .child(field_label("Admin username"))
                        .child(m.reset_user.clone())
                        .child(hng_desktop::account_form::info(
                            "Use admin or an email address (letters, digits, . _ @ + -, up to 63 characters).",
                        ))
                        .child(field_label("New Hub password"))
                        .child(m.reset_password.clone())
                        .child(field_label("Confirm new Hub password"))
                        .child(m.reset_confirm.clone());
                }
            } else {
                let backups = m.backups(recovery);
                content = content.child(field_label(match recovery {
                    Recovery::Bluetooth if backups.is_empty() => "",
                    Recovery::SetupBackup => "Which backup?",
                    Recovery::LogitechFirmware | Recovery::Bluetooth => {
                        "The system saved at the install"
                    }
                    Recovery::LogitechSetup => "Which stock backup?",
                    Recovery::ResetLogin => "",
                }));
                let mut list = choice_group();
                for (i, backup) in backups.iter().enumerate() {
                    list = list.child(choice_row(
                        ("backup", i),
                        backup.label.clone(),
                        if i == 0 && recovery != Recovery::Bluetooth {
                            "The newest."
                        } else {
                            ""
                        },
                        m.picked == i,
                        cx,
                        move |this, _| this.maintain.picked = i,
                    ));
                }
                if !backups.is_empty() {
                    content = content.child(list);
                }
                content = match recovery {
                    Recovery::SetupBackup => content.child(switch(
                        "restore-network",
                        "Also put back its network settings",
                        m.network,
                        cx,
                        |this, cx| {
                            this.maintain.network = !this.maintain.network;
                            cx.notify();
                        },
                    )),
                    Recovery::LogitechFirmware => content.child(notice_card(
                        theme::warning(),
                        "About 20 minutes; keep the power on",
                        "The Hub writes its whole flash. Plug it into a laptop on battery or a power \
                         bank: a lost power while it writes leaves a Hub that needs a serial cable.",
                    )),
                    Recovery::LogitechSetup => content.child(notice_card(
                        theme::warning(),
                        "The Hub's present setup goes",
                        "What is on it now is replaced by the backup, and the Hub restarts. Its SSH \
                         server stays, so Harmony-NG can be installed again from this app.",
                    )),
                    Recovery::ResetLogin => content,
                    Recovery::Bluetooth => self.bluetooth_choice(content, cx),
                };
            }
        }
        let job = m.job(Flow::Recover);
        #[cfg(target_os = "android")]
        let job = if self.backend == Backend::Usb && info.unit.is_none() {
            content = content.child(problem_card(
                "Hub identity unavailable".into(),
                "Reconnect with the existing owner key before starting recovery.".into(),
            ));
            None
        } else if self.mobile.busy {
            None
        } else {
            job
        };
        // No saved system found: the way on is to choose it, not a button that does nothing.
        let choose = cfg!(not(target_os = "android"))
            && m.recovery == Some(Recovery::Bluetooth)
            && m.bluetooth_backups.is_empty();
        let start_label = match m.recovery {
            Some(Recovery::LogitechFirmware) => "Go back",
            Some(Recovery::ResetLogin) if m.reset_disable => "Turn sign-in off",
            Some(Recovery::ResetLogin) => "Reset sign-in",
            _ if choose => "Choose root.bin…",
            _ => "Put it back",
        };
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Idle),
            if cfg!(target_os = "android") {
                "Recover this Hub"
            } else {
                "How should your Hub be recovered?"
            },
            match &info.version {
                version if cfg!(target_os = "android") => {
                    let system = match version {
                        Some(v) => format!("Harmony-NG {v}"),
                        None if info.mode == Mode::Stock => "Logitech firmware".into(),
                        None => format!("Linux {}", info.kernel_shown()),
                    };
                    format!(
                        "{} · {system}. Choose a backup for this Hub from app storage.",
                        info.address
                    )
                }
                Some(v) => format!(
                    "The Hub at {} runs Harmony-NG {v}. The backups are those in the backups \
                     folder of this computer.",
                    info.address
                ),
                None => format!(
                    "The Hub at {} runs {}. The backups are those in the backups folder of this \
                     computer.",
                    info.address,
                    if info.mode == Mode::Stock {
                        "the Logitech firmware".to_owned()
                    } else {
                        format!("Linux {}", info.kernel_shown())
                    }
                ),
            },
            content.when(job.is_some(), |c| c.child(phase_list(preview, false))),
            footer(
                back,
                primary_button(
                    "start",
                    start_label,
                    job.is_some() || choose,
                    cx,
                    move |this, _, cx| {
                        #[cfg(target_os = "android")]
                        if !this.mobile.busy {
                            this.mobile.review_recovery = true;
                            cx.notify();
                        }
                        #[cfg(not(target_os = "android"))]
                        if choose {
                            this.choose_bluetooth_backup(cx)
                        } else {
                            this.start_job(cx)
                        }
                    },
                ),
            ),
        )
        .into_any_element()
    }

    /// Where the backup can be when it is not in this Setup's folder, and the way to choose it.
    fn bluetooth_choice(&self, content: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        let m = &self.maintain;
        let content = content.when(m.bluetooth_backups.is_empty(), |c| {
            c.child(notice_card(
                theme::primary(),
                "No saved system was found for this Hub",
                if cfg!(target_os = "android") {
                    "Use Setup on the computer that first installed Harmony-NG."
                } else {
                    "Choose root.bin from the first install. It is in the folder you installed \
                         from, under backups, in the folder named after the Hub's address and date."
                },
            ))
        });
        #[cfg(not(target_os = "android"))]
        let content = content.when(!m.bluetooth_backups.is_empty(), |c| {
            c.child(div().flex().child(secondary_button(
                "bluetooth-choose",
                "Choose another root.bin…",
                cx,
                |this, _, cx| this.choose_bluetooth_backup(cx),
            )))
        });
        #[cfg(target_os = "android")]
        let _ = cx;
        content
    }

    #[cfg(not(target_os = "android"))]
    fn choose_bluetooth_backup(&mut self, cx: &mut Context<Self>) {
        if self.backend == Backend::Simulated {
            return;
        }
        let address = self.maintain.info.as_ref().map(|i| i.address.clone());
        let choice = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Use this backup".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = choice.await else {
                return;
            };
            let [path] = paths.as_slice() else {
                return;
            };
            let path = path.clone();
            let checked = cx
                .background_executor()
                .spawn(async move { maintain::chosen_bluetooth_backup(path) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let m = &mut this.maintain;
                // Another Hub or another screen since: the choice was not for it.
                if this.flow != Some(Flow::Recover)
                    || this.step != WORK
                    || m.run.running
                    || m.recovery != Some(Recovery::Bluetooth)
                    || m.info.as_ref().map(|i| &i.address) != address.as_ref()
                {
                    return;
                }
                match checked {
                    Ok(backup) => {
                        m.bluetooth_backups.retain(|b| b.path != backup.path);
                        m.bluetooth_backups.insert(0, backup);
                        m.picked = 0;
                        m.bluetooth_problem = None;
                    }
                    Err(problem) => m.bluetooth_problem = Some(problem),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Show the actual archive and effect before a recovery can change the
    /// Hub. Put Cancel under the previous action to make double taps safe.
    #[cfg(target_os = "android")]
    fn confirm_recovery(
        &self,
        info: &HubInfo,
        selection: Job,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (action, effect, file) = match &selection {
            Job::RestoreSetup { backup, network } => (
                "Confirm restore",
                if *network {
                    "Replace devices, activities, Bluetooth pairings and network settings, then restart the Hub."
                } else {
                    "Replace devices, activities and Bluetooth pairings, then restart the Hub. Keep its current network settings."
                },
                Some(backup),
            ),
            Job::RestoreStock { backup } => (
                "Confirm restore",
                "Replace the current Logitech settings with this backup and restart the Hub.",
                Some(backup),
            ),
            Job::Rollback { backup } => (
                "Restore firmware",
                "Replace Harmony-NG with the saved Logitech system. This rewrites firmware and can take 20 minutes. Keep the Hub powered.",
                Some(backup),
            ),
            Job::ResetLogin { .. } if self.maintain.reset_disable => (
                "Disable sign-in",
                "Allow local network access without signing in. Existing accounts will remain on the Hub.",
                None,
            ),
            Job::ResetLogin { .. } => (
                "Set password",
                "Set the administrator password for the selected account and keep sign-in enabled.",
                None,
            ),
            Job::Bluetooth { backup } => (
                "Confirm restore",
                "Copy the missing Bluetooth settings files to the Hub. Nothing else changes.",
                Some(backup),
            ),
            Job::Update => unreachable!(),
        };
        let mut body = div().flex().flex_col().gap_3();
        if let Some(name) = file.and_then(|p| p.file_name()) {
            body = body.child(notice_card(
                theme::primary(),
                "Selected backup",
                super::stock_backup::wrapped_path(std::path::Path::new(name)),
            ));
        }
        body = body.child(notice_card(
            theme::warning(),
            "Check before continuing",
            effect,
        ));
        let address = info.address.clone();
        let unit = info.unit;
        let target = if self.backend == Backend::Simulated {
            format!("Simulated Hub at {address}. No physical device will change.")
        } else {
            format!("Selected Hub at {address}")
        };
        step_layout(
            true,
            div(),
            "Review recovery",
            target,
            body,
            footer(
                Some(
                    secondary_button("recovery-apply", action, cx, move |this, _, cx| {
                        let same = this
                            .maintain
                            .info
                            .as_ref()
                            .is_some_and(|h| h.address == address && h.unit == unit);
                        if this.mobile.review_recovery
                            && !this.mobile.busy
                            && same
                            && (unit.is_some() || this.backend == Backend::Simulated)
                            && this.maintain.job(Flow::Recover).as_ref() == Some(&selection)
                        {
                            this.mobile.review_recovery = false;
                            this.start_job(cx);
                        }
                        cx.notify();
                    })
                    .into_any_element(),
                ),
                primary_button("recovery-cancel", "Cancel", true, cx, |this, _, cx| {
                    this.mobile.review_recovery = false;
                    cx.notify();
                }),
            ),
        )
        .into_any_element()
    }

    pub fn finished_step(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let m = &self.maintain;
        let installed = m.run.installed.clone();
        let web_ui = installed.as_ref().and_then(|i| i.web_ui.clone());
        let address = m
            .info
            .as_ref()
            .map(|i| i.address.clone())
            .unwrap_or_default();
        let mut rows = vec![("Address", address)];
        if let Some(i) = &installed {
            rows.push((
                "Version",
                i.version.clone().unwrap_or_else(|| "unknown".to_owned()),
            ));
            if let Some(url) = &i.web_ui {
                rows.push(("Web UI", url.clone()));
            }
        }
        let backup_label = |path: &std::path::Path| {
            [
                &m.setup_backups,
                &m.switch_backups,
                &m.stock_backups,
                &m.bluetooth_backups,
            ]
            .iter()
            .flat_map(|l| l.iter())
            .find(|b| b.path == path)
            .map(|b| b.label.clone())
            .unwrap_or_else(|| path.display().to_string())
        };
        let (question, help) = match &m.job {
            Some(Job::Update) => (
                "Your Hub is up to date",
                "Its setup was backed up to this computer before the update.",
            ),
            Some(Job::RestoreSetup { backup, .. }) => {
                rows.push(("From the backup", backup_label(backup)));
                (
                    "Your Hub's setup is back",
                    if cfg!(target_os = "android") {
                        "The previous setup is backed up in this app. You can restore it to undo the change."
                    } else {
                        "The setup it had just before is backed up on this computer too: put that \
                         one back to undo this."
                    },
                )
            }
            Some(Job::Rollback { backup }) if m.run.unconfirmed => {
                rows.push(("From the backup", backup_label(backup)));
                (
                    "Keep your Hub plugged in",
                    "The Hub stopped answering, so Setup can't confirm that it runs the Logitech \
                     firmware again. It may still be writing: don't unplug it until Logitech's \
                     app finds it.",
                )
            }
            Some(Job::Rollback { backup }) => {
                rows.push(("From the backup", backup_label(backup)));
                (
                    "Your Hub runs the Logitech firmware again",
                    "Use it with Logitech's app. This app can install Harmony-NG on it again any \
                     time.",
                )
            }
            Some(Job::RestoreStock { backup }) => {
                rows.push(("From the backup", backup_label(backup)));
                (
                    "Your Hub's Logitech setup is back",
                    "The Hub restarts with it, which takes about a minute. Use it with \
                     Logitech's app.",
                )
            }
            Some(Job::ResetLogin {
                action: ResetAction::SetAdmin { username, .. },
            }) => {
                rows.push(("Admin account", username.trim().to_owned()));
                (
                    "Your Hub sign-in is reset",
                    "Sign in on the web UI or Setup using this admin account and your new \
                     password.",
                )
            }
            Some(Job::ResetLogin {
                action: ResetAction::DisableAuth,
            }) => (
                "Hub sign-in is turned off",
                "Existing account hashes remain saved. Turn sign-in back on in Setup or the \
                 web UI when ready.",
            ),
            Some(Job::Bluetooth { backup }) => {
                rows.push(("From the backup", backup_label(backup)));
                if let Some(PhaseState::Done(summary)) = m.run.phases.last() {
                    rows.push(("Result", summary.clone()));
                }
                (
                    "Your Hub's Bluetooth settings files are back",
                    "Keep this backup: a factory reset erases the files again.",
                )
            }
            None => ("Done", ""),
        };
        step_layout(
            self.narrow,
            hub_illustration(if m.run.unconfirmed {
                HubLook::Urgent
            } else {
                HubLook::Live
            }),
            question,
            help,
            details_card(rows),
            footer(
                Some(
                    secondary_button("to-start", "Start over", cx, |this, _, cx| {
                        this.go_start(cx)
                    })
                    .into_any_element(),
                ),
                primary_button(
                    "open-web-ui",
                    if self.backend == Backend::Simulated {
                        "Back to start"
                    } else {
                        "Open the web UI"
                    },
                    self.backend == Backend::Simulated || web_ui.is_some(),
                    cx,
                    move |this, _, cx| {
                        if this.backend == Backend::Simulated {
                            this.go_start(cx);
                        } else if let Some(url) = &web_ui {
                            hng_desktop::platform_actions::open(cx, url);
                        }
                    },
                ),
            ),
        )
    }

    /// `HNG_DEMO` states of the start, update and recovery screens, with the simulated Hub.
    pub fn open_flow_demo(&mut self, state: &str, window: &mut Window, cx: &mut Context<Self>) {
        if state.starts_with("plugins") {
            self.open_plugins_demo(state, window, cx);
            return;
        }
        if state.starts_with("remotes") {
            self.open_remotes_demo(state, window, cx);
            return;
        }
        if state.starts_with("start") {
            self.flow = None;
            #[cfg(desktop_owner)]
            if self.backend == Backend::Simulated {
                self.apply_start_demo(state);
            }
            return;
        }
        let flow = if state.starts_with("update") {
            Flow::Update
        } else {
            Flow::Recover
        };
        self.begin(flow, window, cx);
        if state.ends_with("-hub") {
            return;
        }
        let backend = self.backend;
        let found = maintain::look(
            backend,
            "192.168.1.50",
            #[cfg(desktop_owner)]
            None,
            #[cfg(not(desktop_owner))]
            None,
        )
        .map(|info| {
            let lists = (
                maintain::setup_backups(backend, &info),
                maintain::switch_backups(backend, &info),
                maintain::stock_backups(backend, &info),
                maintain::bluetooth_backups(backend, &info),
                maintain::release_version(backend),
            );
            (info, lists)
        });
        self.maintain
            .address
            .update(cx, |field, cx| field.set_text("192.168.1.50", cx));
        self.hub_found(found, cx);
        match state {
            "update-current" if backend == Backend::Simulated => {
                if let Some(info) = self.maintain.info.as_mut() {
                    info.version = Some("4.1.2".into());
                    info.health = Some(maintain::simulated_health("4.1.2", false));
                    info.stable_version = info.version.clone();
                    info.unit = UnitId::from_serial("20200101000000-123456");
                    info.platform = "v4-time64".into();
                }
            }
            "update-newer" if backend == Backend::Simulated => {
                if let Some(info) = self.maintain.info.as_mut() {
                    info.version = maintain::newer_preview_version();
                }
            }
            "update-details" => self.maintain.details = true,
            "update-no-room" if backend == Backend::Simulated => {
                if let Some(info) = self.maintain.info.as_mut() {
                    info.no_room = Some(
                        hng_core::hub::readiness::Blocked::Memory {
                            available_kb: 2_900,
                            needed_kb: hng_core::hub::readiness::MIN_MEMORY_KB,
                        }
                        .to_string()
                            + ".",
                    );
                }
            }
            "update-run" if self.backend == Backend::Simulated => self.start_job(cx),
            "recover-firmware" => self.maintain.recovery = Some(Recovery::LogitechFirmware),
            "recover-bluetooth" | "recover-bluetooth-none" if backend == Backend::Simulated => {
                let m = &mut self.maintain;
                if let Some(health) = m.info.as_mut().and_then(|i| i.health.as_mut()) {
                    health.bluetooth_files_missing = hng_core::hub::system::STOCK_FIRMWARE.to_vec();
                }
                if state.ends_with("-none") {
                    m.bluetooth_backups.clear();
                }
                m.recovery = m.recoveries().first().copied();
            }
            "update-running" | "update-restarting" | "update-stopped" | "recover-running" => {
                if state == "recover-running" {
                    self.maintain.recovery = Some(Recovery::LogitechFirmware);
                }
                let Some(job) = self.maintain.job(flow) else {
                    return;
                };
                let list = job.phases();
                let mut phases = vec![PhaseState::Pending; list.len()];
                phases[0] = PhaseState::Done("Harmony-NG 4.0.0 at 192.168.1.50".to_owned());
                if flow == Flow::Update {
                    phases[1] = PhaseState::Done("62 KB saved".to_owned());
                    phases[2] = PhaseState::Running;
                } else {
                    phases[1] = PhaseState::Running;
                }
                self.maintain.job = Some(job);
                if state == "update-stopped" {
                    phases[2] = PhaseState::Failed;
                    self.maintain.run = InstallStep {
                        list,
                        phases,
                        stop: Some(install::Stop::new(
                            "The Hub did not answer",
                            "It did not come back within ten minutes of its restart. Nothing \
                             else was changed.",
                        )),
                        ..InstallStep::default()
                    };
                    return;
                }
                self.maintain.run = InstallStep {
                    list,
                    phases,
                    running: true,
                    doing: Arc::new(Mutex::new(Some(
                        if state == "update-restarting" {
                            "the Hub starts its new system, a few minutes"
                        } else if flow == Flow::Update {
                            "writing the kernel: keep the power on"
                        } else {
                            "writing, about 15 minutes: keep the power on"
                        }
                        .to_owned(),
                    ))),
                    ..InstallStep::default()
                };
            }
            "update-done" | "update-matter" | "update-remotes" | "update-summary"
            | "update-bridge" | "update-qr" | "update-usb" | "recover-done" => {
                self.maintain.job = self.maintain.job(flow);
                if self
                    .maintain
                    .job
                    .as_ref()
                    .is_some_and(|j| j.phases().contains(&install::Phase::Check))
                {
                    self.maintain.run.installed =
                        install::check_simulated("192.168.1.50").installed;
                }
                if flow == Flow::Update {
                    self.enter_upgrade(cx);
                    if let Some(g) = &mut self.upgrade {
                        if matches!(state, "update-remotes" | "update-usb") {
                            g.stage = upgrade::Stage::Remotes;
                        }
                        if matches!(state, "update-summary" | "update-done") {
                            g.stage = upgrade::Stage::Summary;
                        }
                        if state == "update-done" {
                            g.updated.push("Ultimate".into());
                            g.heard = true;
                            g.home = upgrade::Home::Paired;
                        }
                    }
                    if matches!(state, "update-bridge" | "update-qr") {
                        self.open_plugins_demo(
                            if state == "update-bridge" {
                                "plugins-bridge"
                            } else {
                                "plugins-matter"
                            },
                            window,
                            cx,
                        );
                        self.plugins.after_install = true;
                    } else if state == "update-usb" {
                        self.handset_demo("handset-update");
                    }
                } else {
                    self.step = FINISHED;
                }
            }
            _ => {}
        }
    }
}

/// Answers of one question, on a card of their own.
fn choice_group() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p(px(6.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::key())
}

/// A choice on the start screen: a title, a line under it and an arrow.
pub(crate) fn action_row(
    id: &'static str,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Window, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    let title: SharedString = title.into();
    let detail: SharedString = detail.into();
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Button)
        .aria_label(title.clone())
        .children(android_node(&title, AndroidRole::Button))
        .focusable()
        .tab_stop(true)
        .flex()
        .items_center()
        .gap_4()
        .p(px(16.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::card())
        .border_1()
        .border_color(theme::border_subtle())
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(theme::primary_container())
                .border_color(theme::border_hover())
        })
        .on_click(cx.listener(move |this, _, window, cx| on_press(this, window, cx)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(theme::text_variant())
                        .child(detail),
                ),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(20.0))
                .text_color(theme::primary())
                .child("›"),
        )
}

const USB_PICKER: bool = cfg!(desktop_owner);

fn picker_problem(stop: &install::Stop, lan: bool) -> (String, String) {
    use stock_backup::Diagnostic;
    match stop.diagnostic {
        Diagnostic::TrustChanged if lan => (
            "This address may belong to another Hub".into(),
            "Setup stopped because the Hub’s identity changed. Check the selected Hub and its address. You can connect it directly by USB and choose Look again. Saved network trust was left unchanged.".into(),
        ),
        Diagnostic::TrustMissing if lan => (
            "This computer doesn’t recognize the Hub at this address".into(),
            "Connect the Hub directly by USB and choose Look again, or use Owner access options to select the original trusted hosts file.".into(),
        ),
        _ => (stop.title.clone(), stop.detail.clone()),
    }
}

/// Preselect only a single, unambiguous device. Never switch targets on refresh.
/// Selection alone does not connect, approve a key or start a job.
fn suggested_address<'a>(
    choices: &'a [HubChoice],
    current: &str,
    initial: bool,
) -> Option<&'a str> {
    if !current.is_empty() {
        return (!initial && !choices.iter().any(|c| c.usable && c.address == current))
            .then_some("");
    }
    match choices {
        [only] if only.usable && initial => Some(&only.address),
        _ => None,
    }
}

/// A Hub the "which Hub" step offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HubChoice {
    // A discovery hint only. Owner access still needs independent verification.
    unit: Option<UnitId>,
    pub address: String,
    pub name: String,
    pub detail: String,
    pub version: Option<String>,
    /// What this flow can do with it: a Hub on Logitech's firmware only takes a recovery.
    pub usable: bool,
}

impl HubChoice {
    fn refreshed_address<'a>(&self, choices: &'a [Self]) -> Option<&'a str> {
        let mut matches = choices.iter().filter(|row| row.address == self.address);
        let row = matches.next()?;
        (self.usable
            && row.usable
            && row.name == self.name
            && row.unit == self.unit
            && matches.next().is_none())
        .then_some(row.address.as_str())
    }
}

/// The Hubs to pick from: those that answered on the network, by name, and the one plugged in
/// by USB when it did not answer (Logitech's firmware never does).
pub(crate) fn hub_choices(
    found: &[FoundHub],
    usb: Option<&HubStatus>,
    usb_unit: Option<UnitId>,
    flow: Flow,
    history: &hng_core::hub::account::ram::Confirmed,
) -> Vec<HubChoice> {
    let usb_address = usb
        .and_then(|status| status.wifi.as_ref())
        .and_then(|wifi| wifi.address.clone());
    let direct = found
        .iter()
        .find(|h| maintain::usb_address(&h.address.to_string()));
    let conflicting_address = usb
        .filter(|s| USB_PICKER && s.system != System::HarmonyNg)
        .and_then(|_| usb_address.as_deref()?.parse::<std::net::Ipv4Addr>().ok());
    let paired = direct.and_then(|_| {
        found.iter().find(|h| {
            let ip = h.address.to_string();
            Some(h.address) != conflicting_address
                && !maintain::usb_address(&ip)
                && match usb_unit {
                    Some(unit) => UnitId::from_serial(&h.id) == Some(unit),
                    // An authenticated Hub may hide /api/status. Use only a
                    // live HID report of the LAN address for display grouping.
                    None => {
                        usb.is_some_and(|s| s.system == System::HarmonyNg)
                            && usb_address.as_deref() == Some(ip.as_str())
                    }
                }
        })
    });
    let mut choices: Vec<HubChoice> = found
        .iter()
        // A stock or unidentified USB Hub may still report a cached LAN address.
        // Never offer that address as a second, upgradable Hub.
        .filter(|h| Some(h.address) != conflicting_address)
        .filter(|h| !paired.is_some_and(|lan| lan.address == h.address))
        .map(|entry| {
            let combined = paired.filter(|_| direct.is_some_and(|h| h.address == entry.address));
            let hub = combined.unwrap_or(entry);
            let mut address = hub.address.to_string();
            let memory = hng_core::hub::account::ram::label(
                history.lookup(&hub.id, std::slice::from_ref(hub)),
            );
            let mut detail = match &hub.version {
                Some(version) => format!("Online · {memory} · Harmony-NG {version} · {address}"),
                None => format!("Online · {memory} · Harmony-NG · {address}"),
            };
            if cfg!(desktop_owner) {
                if hub.address == hng_core::remote::usb_net::HUB_IP {
                    detail = format!(
                        "USB  |  Harmony-NG {}  |  No Wi-Fi needed",
                        hub.version.as_deref().unwrap_or("")
                    );
                } else {
                    detail = detail.replacen("Online", "LAN", 1);
                }
            }
            if combined.is_some() {
                let via_usb = matches!(flow, Flow::Update | Flow::Recover);
                let route = if via_usb { "via USB" } else { "via LAN" };
                detail = format!(
                    "USB + LAN · {address} · {memory} · Harmony-NG {} · {route}",
                    hub.version.as_deref().unwrap_or("")
                );
                if via_usb {
                    address = entry.address.to_string();
                }
            } else if direct.is_none() && usb_address.as_deref() == Some(address.as_str()) {
                detail.push_str(" · plugged in here");
            }
            HubChoice {
                unit: if direct.is_some_and(|h| h.address == entry.address) {
                    usb_unit.or_else(|| UnitId::from_serial(&hub.id))
                } else {
                    UnitId::from_serial(&hub.id)
                },
                address,
                name: hub.name.clone(),
                detail,
                version: hub.version.clone(),
                usable: true,
            }
        })
        .collect();
    if let (Some(status), Some(address)) = (usb, usb_address) {
        if !(direct.is_some() && status.system == System::HarmonyNg)
            && !choices.iter().any(|c| c.address == address)
        {
            let stock = matches!(status.system, System::Stock { .. });
            let usable = flow == Flow::Recover
                || (!stock && (!USB_PICKER || status.system == System::HarmonyNg));
            choices.push(HubChoice {
                unit: status.unit,
                name: "The Hub plugged into this computer".to_owned(),
                detail: if USB_PICKER && status.system == System::Unknown {
                    format!("Firmware not identified · {address}")
                } else if stock && !usable {
                    format!("Logitech firmware · {address}: install Harmony-NG on it first")
                } else if stock {
                    format!("Logitech firmware · {address}")
                } else {
                    format!("Harmony-NG · {address}")
                },
                address,
                version: match &status.system {
                    System::Stock { version, .. } => version.clone(),
                    _ => None,
                },
                usable,
            });
        }
    }
    choices
}

/// One Hub of the list: picking it fills the address; one the flow can't use is greyed.
fn hub_row(
    index: usize,
    choice: HubChoice,
    typed: &str,
    cx: &mut Context<Setup>,
) -> impl IntoElement {
    let chosen = choice.usable && typed == choice.address;
    if !choice.usable {
        return div()
            .id(("hub", index))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .p(px(12.0))
            .pl(px(42.0))
            .rounded(px(theme::RADIUS_FIELD))
            .bg(theme::canvas())
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text_variant())
                    .child(choice.name),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(theme::warning())
                    .child(choice.detail),
            )
            .into_any_element();
    }
    let address = choice.address.clone();
    choice_row(
        ("hub", index),
        choice.name,
        choice.detail,
        chosen,
        cx,
        move |this, cx| {
            this.select_hub_address(&address, false, cx);
        },
    )
    .into_any_element()
}

/// A remote, drawn small: the sign of the remotes tile.
fn mini_remote() -> AnyElement {
    div()
        .w(px(9.0))
        .h(px(16.0))
        .rounded(px(3.0))
        .border(px(1.5))
        .border_color(theme::primary())
        .flex()
        .justify_center()
        .pt(px(2.5))
        .child(div().size(px(3.0)).rounded_full().bg(theme::primary()))
        .into_any_element()
}

/// One of the start screen's choices for a Hub on the network: a small tile with its sign.
fn start_tile(
    id: &'static str,
    sign: AnyElement,
    title: impl Into<SharedString>,
    detail: &'static str,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Window, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    let title: SharedString = title.into();
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Button)
        .aria_label(title.clone())
        .children(android_node(&title, AndroidRole::Button))
        .focusable()
        .tab_stop(true)
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(15.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::card())
        .border_1()
        .border_color(theme::border_subtle())
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(theme::primary_container())
                .border_color(theme::border_hover())
        })
        .on_click(cx.listener(move |this, _, window, cx| on_press(this, window, cx)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_none()
                        .size(px(28.0))
                        .rounded(px(8.0))
                        .bg(theme::running())
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(theme::primary())
                        .text_size(px(17.0))
                        .font_weight(FontWeight::BOLD)
                        .child(sign),
                )
                .child(div().min_w_0().font_weight(FontWeight::MEDIUM).child(title)),
        )
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(19.0))
                .text_color(theme::text_variant())
                .child(detail),
        )
}

#[cfg(test)]
mod hub_list_tests {
    use super::*;
    use hng_core::hub::status::Wifi;
    use std::net::Ipv4Addr;

    fn found(name: &str, last: u8) -> FoundHub {
        FoundHub {
            id: format!("unit-{last}"),
            name: name.to_owned(),
            address: Ipv4Addr::new(10, 0, 0, last),
            version: Some("4.0.0".to_owned()),
            auth: true,
            ram: hng_core::hub::account::mdns::RamHint::new(if last == 121 { 32 } else { 64 }, 120),
        }
    }

    fn on_usb(system: System, address: &str) -> HubStatus {
        let mut status = detect::simulated_hub(Some("Home".to_owned()));
        status.system = system;
        status.wifi = Some(Wifi {
            network: Some("Home".to_owned()),
            state: "connected".to_owned(),
            address: Some(address.to_owned()),
            last_error: None,
        });
        status
    }

    #[test]
    #[cfg(desktop_owner)]
    fn direct_usb_without_wifi_is_available_for_updates_and_configuration() {
        let mut usb = found("USB Hub", 1);
        usb.address = hng_core::remote::usb_net::HUB_IP;
        usb.id.clear();
        for flow in [Flow::Update, Flow::Plugins, Flow::Remotes] {
            let list = hub_choices(&[usb.clone(), found("Theatre Hub", 245)], None, None, flow, &Default::default());
            assert!(list[0].usable && list[0].detail.starts_with("USB"));
            assert_eq!(list[0].address, "192.168.7.1");
            assert_eq!(list[1].address, "10.0.0.245");
            assert!(list[1].detail.starts_with("LAN"));
        }
    }

    #[test]
    #[cfg(desktop_owner)]
    fn dual_connected_hub_is_one_choice_and_theatre_stays_separate() {
        let mut direct = found("USB Hub", 1);
        direct.address = hng_core::remote::usb_net::HUB_IP;
        direct.id.clear();
        let mut lan = found("Harmony Hub", 121);
        lan.id = "20200101000000-123456".into();
        let unit = UnitId::from_serial(&lan.id);
        let rows = [direct, lan, found("Theatre Hub", 245)];
        let usb = on_usb(System::HarmonyNg, "10.0.0.121");
        for flow in [Flow::Update, Flow::Plugins, Flow::Remotes] {
            for id in [unit, None] {
                let list = hub_choices(&rows, Some(&usb), id, flow, &Default::default());
                assert_eq!(list.len(), 2);
                assert_eq!(list[0].name, "Harmony Hub");
                assert!(list[0].detail.contains("USB + LAN"));
                assert_eq!(
                    list[0].address,
                    if flow == Flow::Update {
                        "192.168.7.1"
                    } else {
                        "10.0.0.121"
                    }
                );
                assert_eq!(list[1].name, "Theatre Hub");
            }
        }
        let other = UnitId::from_serial("20200101000000-123457");
        assert_eq!(
            hub_choices(&rows, Some(&usb), other, Flow::Update, &Default::default()).len(),
            3
        );
        assert_eq!(
            hub_choices(&rows, None, None, Flow::Update, &Default::default()).len(),
            3
        );
    }

    #[cfg(desktop_owner)]
    #[test]
    fn manual_input_dismisses_the_old_problem_and_invalid_submit_does_not_connect() {
        let mut app = gpui::TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |view, _, cx| {
            view.flow = Some(Flow::Update);
            view.step = HUB;
            view.maintain.nearby = Some(vec![found("Den", 4)]);
            view.select_hub_address("", true, cx);
            view.maintain.problem = Some(install::Stop::new("Previous Hub", "Old message"));
            view.maintain
                .address
                .update(cx, |f, cx| f.set_text("http://bad-address/", cx));
        })
        .unwrap();
        win.update(&mut app, |view, _, cx| {
            assert!(view.maintain.problem.is_none());
            view.look_at_hub(cx);
            assert!(!view.maintain.looking);
            let _ = view.hub_step(Flow::Update, cx);
            view.select_hub_address("10.0.0.4", false, cx);
            assert_eq!(
                view.selected_hub_name(Flow::Update, "10.0.0.4").as_deref(),
                Some("Den")
            );
            assert!(view.selected_hub_name(Flow::Update, "10.0.0.5").is_none());
            assert!(!view.maintain.manual_address);
            assert!(!view.maintain.looking);
            assert!(!view.maintain.run.running);
        })
        .unwrap();
    }

    #[test]
    fn suggest_only_a_single_usable_hub_and_never_switch_on_refresh() {
        let mut list = hub_choices(
            &[found("Den", 4)],
            None,
            None,
            Flow::Update,
            &Default::default(),
        );
        assert_eq!(suggested_address(&list, "", true), Some("10.0.0.4"));
        assert_eq!(suggested_address(&list, "10.0.0.5", true), None);
        assert_eq!(suggested_address(&list, "10.0.0.4", false), None);
        assert_eq!(suggested_address(&list, "10.0.0.5", false), Some(""));
        assert_eq!(suggested_address(&list, "", false), None);
        list.push(list[0].clone());
        assert_eq!(suggested_address(&list, "", true), None);
        list.pop();
        list[0].usable = false;
        assert_eq!(suggested_address(&list, "", true), None);
        assert_eq!(suggested_address(&[], "", true), None);
    }

    #[test]
    fn network_trust_problems_have_distinct_recovery_without_overriding_other_errors() {
        use stock_backup::Diagnostic;
        let mut stop = install::Stop::new("Original", "Detail");
        assert_eq!(picker_problem(&stop, true).0, "Original");
        stop.diagnostic = Diagnostic::TrustChanged;
        assert!(picker_problem(&stop, true).1.contains("identity changed"));
        assert_eq!(picker_problem(&stop, false).0, "Original");
        stop.diagnostic = Diagnostic::TrustMissing;
        assert!(picker_problem(&stop, true)
            .1
            .contains("Owner access options"));
    }

    #[test]
    fn network_hubs_are_named_and_the_usb_one_is_marked() {
        let usb = on_usb(System::HarmonyNg, "10.0.0.121");
        let list = hub_choices(
            &[found("Living Room", 121), found("Theatre Hub", 245)],
            Some(&usb),
            None,
            Flow::Plugins,
            &Default::default(),
        );
        assert_eq!(list.len(), 2);
        assert!(list[0].detail.contains("32 MB RAM"));
        assert!(list[1].detail.contains("64 MB RAM"));
        assert_eq!(list[0].name, "Living Room");
        assert!(list[0].detail.ends_with("plugged in here"));
        assert!(!list[1].detail.contains("plugged"));
    }

    #[cfg(desktop_owner)]
    #[test]
    fn conflicting_lan_advertisement_cannot_turn_a_stock_or_unknown_hub_into_an_update() {
        for system in [detect::simulated_hub(None).system, System::Unknown] {
            let usb = on_usb(system, "10.0.0.121");
            let list = hub_choices(
                &[found("Old name", 121), found("Theatre", 245)],
                Some(&usb),
                None,
                Flow::Update,
                &Default::default(),
            );
            assert_eq!(list.len(), 2);
            assert!(list[0].usable && list[0].name == "Theatre");
            assert!(!list[1].usable && list[1].address == "10.0.0.121");
        }
    }

    #[test]
    fn a_stock_hub_on_usb_is_offered_for_a_recovery_only() {
        let stock = System::Stock {
            version: Some("4.15.330".to_owned()),
            skin: Some(97),
        };
        let usb = on_usb(stock, "10.0.0.121");
        let plugins = hub_choices(&[], Some(&usb), None, Flow::Plugins, &Default::default());
        assert!(!plugins[0].usable);
        assert!(plugins[0].detail.contains("install Harmony-NG on it first"));
        assert!(hub_choices(&[], Some(&usb), None, Flow::Recover, &Default::default())[0].usable);
        assert!(hub_choices(&[], None, None, Flow::Plugins, &Default::default()).is_empty());
    }
}
