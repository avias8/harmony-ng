//! One verified Hub, followed by optional Matter and remote work.
//! Nested screens keep their own step numbers. The progress bar follows the guide.
use super::*;
use crate::maintain::{self, HubInfo, Job, Target};
use hng_core::hub::{remotes::Model, system::Mode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Stage {
    Matter = 2,
    Remotes = 3,
    Summary = 4,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    #[default]
    Skipped,
    Unconfirmed,
    Installed,
    Paired,
}

impl Home {
    pub fn checked(ready: bool, homes: Option<u32>) -> Self {
        match (ready, homes) {
            (true, Some(1..)) => Self::Paired,
            (true, Some(0)) => Self::Installed,
            _ => Self::Unconfirmed,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Skipped => "Skipped",
            Self::Unconfirmed => "Connection unconfirmed",
            Self::Installed => "Installed · pairing unconfirmed",
            Self::Paired => "Home pairing saved",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Network {
    Idle,
    Needed,
    Form,
    Joining,
}

pub struct Guide {
    pub(super) network: Network,
    pub stage: Stage,
    pub target: Target,
    pub home: Home,
    pub updated: Vec<String>,
    pub heard: bool,
    pub attempted: bool,
}

impl Guide {
    fn new(info: &HubInfo, installed: &install::Installed) -> Option<Self> {
        let version = installed.version.as_deref()?;
        if installed.address != info.address
            || version.strip_prefix('v').unwrap_or(version) != info.destination()
        {
            return None;
        }
        Some(Self {
            network: Network::Idle,
            stage: Stage::Matter,
            target: Target {
                online: info.online.clone(),
                #[cfg(desktop_owner)]
                access: info.access.clone(),
                address: info.address.clone(),
                unit: info.unit,
                job: Job::Update,
            },
            home: Home::Skipped,
            updated: vec![],
            heard: false,
            attempted: false,
        })
    }

    fn remote_label(&self) -> String {
        if self.updated.is_empty() {
            return if self.attempted {
                "Update unconfirmed"
            } else {
                "No USB update"
            }
            .into();
        }
        self.updated.join(", ")
    }
}

impl InstallStep {
    // Re-checking a Hub after a network timeout must not run the write phases again.
    pub(super) fn retry_check_only(&self) -> bool {
        self.stop.is_some()
            && self.list == maintain::UPDATE
            && self.phases.len() == maintain::UPDATE.len()
            && matches!(self.phases.last(), Some(PhaseState::Failed))
            && self.phases[..self.phases.len() - 1]
                .iter()
                .all(|p| matches!(p, PhaseState::Done(_)))
    }
}

fn item(
    number: &'static str,
    heading: &'static str,
    detail: impl Into<SharedString>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .p_3()
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::card())
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(32.))
                .flex_none()
                .rounded_full()
                .bg(theme::primary_container())
                .text_color(theme::primary())
                .font_weight(FontWeight::MEDIUM)
                .child(number),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap_1()
                .child(div().font_weight(FontWeight::MEDIUM).child(heading))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(theme::text_variant())
                        .child(detail.into()),
                ),
        )
}

impl Setup {
    pub(super) fn update_before(
        &self,
        info: &HubInfo,
        back: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let version = info.destination();
        let current = info.version.as_deref().unwrap_or("Unknown");
        let issue: Option<SharedString> = match info.mode {
            Mode::Stock=>Some("This Hub runs Logitech software. Return to the start screen and choose Set up Hub.".into()),
            Mode::OldLayout=>Some("This Hub uses the older partition layout. This guided upgrade cannot migrate it.".into()),
            Mode::Current=>info.upgrade_issue(self.backend,self.maintain.release.as_deref())
                .map(SharedString::from)
                .or_else(|| info.no_room.clone().map(SharedString::from)),
        };
        let newer = issue.as_deref() == Some(maintain::NEWER_THAN_BUNDLE);
        let current_stable = newer && info.matches_stable();
        let versions = if current_stable {
            format!("{}  ·  Harmony-NG {current}", info.address)
        } else if issue.is_some() || cfg!(target_os = "android") {
            format!("Hub {current}  ·  Setup includes {version}")
        } else {
            format!("{}  ·  {}  →  avias8 {}", info.address, current, version)
        };
        let mut body = div().flex().flex_col().gap_2();
        if let Some(name) = self.selected_hub_name(Flow::Update, &info.address) {
            body = body.child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            );
        }
        body = body.child(status_chip(
            if current_stable {
                theme::live()
            } else {
                theme::primary()
            },
            &versions,
            false,
        ));
        if let Some(reason) = issue.clone() {
            let (color, title, detail): (_, _, SharedString) = if current_stable {
                (
                    theme::live(),
                    "No update needed",
                    "No firmware was changed. Choose Manage to set up Matter, devices or remotes."
                        .into(),
                )
            } else if let Some(latest) = info.stable_version.as_ref().filter(|_| newer) {
                (theme::primary(), "Keeping your installed version",
                    format!("The latest stable version is {latest}. Setup can’t offer a compatible upgrade for this Hub. Check Software update in the Hub’s settings.").into())
            } else if newer {
                (
                    theme::warning(),
                    "Couldn’t confirm the latest version",
                    reason,
                )
            } else {
                (theme::warning(), "Upgrade unavailable", reason)
            };
            body = body.child(notice_card(color, title, detail));
        } else {
            body = body
                .child(item(
                    "1",
                    "Back up and upgrade",
                    "Save settings on this device. Keep your devices and activities.",
                ))
                .child(item(
                    "2",
                    "Connect your home",
                    "Add Matter to your home app or keep your existing pairing.",
                ))
                .child(item(
                    "3",
                    "Match your remotes",
                    "This step leaves touchscreens as they are. You can check them next.",
                ));
        }
        if info.bluetooth_files_missing() && !cfg!(feature = "existing-hub") {
            body = body.child(notice_card(
                theme::warning(),
                "Bluetooth can’t start on this Hub",
                "Settings files from the Logitech firmware are missing, and an upgrade doesn’t have them. Use Recover on the start screen to put them back from the backup of your first install.",
            ));
        }
        if let Some(health) = &info.health {
            body = body.child(self.hub_details(health, cx));
        }
        step_layout(
            self.narrow,
            hub_illustration(if current_stable { HubLook::Live } else { HubLook::Idle }),
            if current_stable {
                "Your Hub is up to date"
            } else if issue.is_some() {
                "Check Hub compatibility"
            } else {
                "Upgrade to Harmony-NG by avias8"
            },
            if current_stable {
                "Your Hub reports the same version as the latest signed release.".to_owned()
            } else if issue.is_some() || cfg!(target_os = "android") {
                format!("Selected Hub · {}", info.address)
            } else {
                match info.online.as_ref() {
                    Some(_) if cfg!(all(windows,feature="owner-setup")) && info.address=="192.168.7.1" =>
                        format!("This PC downloads and verifies signed {version}, then sends it through USB. Keep the Hub connected through restart. No Hub Wi-Fi needed."),
                    Some(o) if o.bridge => format!("Setup installs {} first, then the Hub downloads signed stable {version}. Keep it online through both restarts.",install::preview_version()),
                    Some(_) => format!("The Hub will download and verify signed stable {version}. Plugins may pause briefly. Keep the Hub online through restart."),
                    None if self.backend != crate::detect::Backend::Simulated && !cfg!(target_os = "android") =>
                        format!("Latest release unconfirmed. Offline files install {version} only. Reconnect and select the Hub again to check for updates."),
                    None => "Using the verified files included with Setup.".to_owned(),
                }
            },
            body,
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap_1()
                .when(issue.is_none(), |v| {
                    v.child(
                        div().text_color(theme::warning()).text_size(px(13.)).child(
                            "Keep the Hub powered and this device awake during the restart.",
                        ),
                    )
                })
                .child(footer(
                    back,
                    if current_stable {
                        div().flex().gap_2()
                            .child(secondary_button("manage-current", "Manage", cx, |this, _, cx| {
                                this.go_start(cx);
                                this.managing = true;
                            }))
                            .child(primary_button("finish-check", "Done", true, cx, |this, _, cx| {
                                this.go_start(cx);
                            }))
                            .into_any_element()
                    } else if newer && info.stable_version.is_none() {
                        primary_button("check-release", "Check again", true, cx, |this, _, cx| {
                            this.review_update_again(cx);
                        }).into_any_element()
                    } else if issue.is_some() {
                        primary_button("close-review", "Back to start", true, cx, |this, _, cx| {
                            this.go_start(cx);
                        }).into_any_element()
                    } else {
                        primary_button("upgrade-start", "Back up and upgrade", true, cx, |this, _, cx| {
                            this.start_job(cx);
                        }).into_any_element()
                    },
                )),
        )
        .into_any_element()
    }

    /// What the Hub reported, and the summary to share. Closed until asked for.
    fn hub_details(
        &self,
        health: &hng_core::hub::readiness::Snapshot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = health.text(env!("CARGO_PKG_VERSION"));
        let open = self.maintain.details;
        let mut view = div().flex().flex_col().gap_2().child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(secondary_button(
                    "hub-details",
                    if open { "Hide Hub details" } else { "View Hub details" },
                    cx,
                    |this, _, cx| {
                        this.maintain.details = !this.maintain.details;
                        cx.notify();
                    },
                ))
                .child(secondary_button(
                    "hub-copy-diagnostic",
                    "Copy diagnostic details",
                    cx,
                    move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                    },
                )),
        );
        if open {
            let mut rows = div().flex().flex_col().gap_1().text_size(px(13.));
            for (label, value) in health.rows() {
                rows = rows.child(
                    div()
                        .flex()
                        .justify_between()
                        .gap_4()
                        .child(div().text_color(theme::text_variant()).child(label))
                        .child(value),
                );
            }
            view = view.child(rows);
        }
        view.into_any_element()
    }

    pub(super) fn enter_upgrade(&mut self, cx: &mut Context<Self>) {
        let m = &self.maintain;
        self.upgrade = m
            .info
            .as_ref()
            .zip(m.run.installed.as_ref())
            .filter(|_| m.job == Some(Job::Update) && !m.run.running && m.run.stop.is_none())
            .and_then(|(info, installed)| Guide::new(info, installed));
        if self.upgrade.is_none() {
            self.maintain.run.stop=Some(install::Stop::new("Upgrade couldn’t be verified",
                "Check the selected Hub and the version it reports. Setup has stopped before Matter and remote setup."));
            self.step = flows::WORK;
        } else {
            self.plugins.session = None;
            self.remotes.session = None;
            self.step = flows::FINISHED;
        }
        cx.notify();
    }

    pub(super) fn guide_to(&mut self, stage: Stage, cx: &mut Context<Self>) {
        self.clear_upgrade_wifi(cx);
        let Some(g) = &mut self.upgrade else { return };
        g.network = Network::Idle;
        g.stage = stage;
        self.leave_form(cx);
        self.plugins.close_matter();
        self.plugins.password.update(cx, |f, cx| f.set_text("", cx));
        self.plugins.confirm.update(cx, |f, cx| f.set_text("", cx));
        self.plugins.after_install = false;
        self.plugins.matter_direct = false;
        self.plugins.resume_devices = false;
        self.remotes.stop();
        self.remotes.after_install = false;
        self.flow = Some(Flow::Update);
        self.step = stage as usize;
        cx.notify();
    }

    fn guide_open_home(&mut self, cx: &mut Context<Self>) {
        let Some(g) = &self.upgrade else { return };
        let address = g.target.address.clone();
        self.plugins_for(&address, true, cx);
    }

    pub(super) fn guide_open_remotes(&mut self, cx: &mut Context<Self>) {
        let Some(g) = &self.upgrade else { return };
        let address = g.target.address.clone();
        self.flow = Some(Flow::Remotes);
        self.step = flows::HUB;
        self.maintain
            .address
            .update(cx, |field, cx| field.set_text(&address, cx));
        self.look_for_remotes(cx);
    }

    pub(super) fn clear_upgrade_wifi(&mut self, cx: &mut Context<Self>) {
        if !self
            .upgrade
            .as_ref()
            .is_some_and(|g| g.network != Network::Idle)
        {
            return;
        }
        self.wifi._scan = None;
        self.wifi.nearby = Nearby::NotLooked;
        self.wifi.attempt = Attempt::None;
        self.wifi.open_network = false;
        self.wifi.show_password = false;
        self.wifi.typing = false;
        self.wifi.form_error = None;
        self.wifi.ssid.update(cx, |f, cx| f.set_text("", cx));
        self.wifi.password.update(cx, |f, cx| {
            f.set_text("", cx);
            f.set_masked(true, cx);
        });
    }

    fn join_upgrade_wifi(&mut self, cx: &mut Context<Self>) {
        let Some(g) = self.upgrade.as_ref().filter(|g| {
            g.network == Network::Form
                && maintain::usb_address(&g.target.address)
                && self.backend == Backend::Usb
        }) else {
            return;
        };
        let target = g.target.clone();
        let Some(unit) = target.unit else { return };
        let ssid = self.wifi.ssid.read(cx).text().to_owned();
        let password = self.wifi.password.read(cx).text();
        let credentials = if self.wifi.open_network {
            Credentials::new(&ssid, "", Encryption::Open)
        } else {
            Credentials::new(&ssid, password, Encryption::Wpa2Psk)
        };
        let credentials = match credentials {
            Ok(c) => c,
            Err(e) => {
                self.wifi.form_error = Some(sentence(&e.to_string()));
                cx.notify();
                return;
            }
        };
        self.wifi.password.update(cx, |f, cx| f.set_text("", cx));
        self.wifi.form_error = None;
        if let Some(g) = &mut self.upgrade {
            g.network = Network::Joining;
        }
        let attempt = self.login.attempt.clone();
        self._work = vec![cx.spawn(async move |this, cx| {
            let fence = attempt.clone();
            let address = target.address.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    #[cfg(all(windows, feature = "owner-setup"))]
                    {
                        hng_core::hub::wifi::join(unit, &credentials, || {
                            fence.active()
                                && maintain::verify_fork(&target).is_ok()
                                && fence.active()
                        })
                    }
                    #[cfg(not(all(windows, feature = "owner-setup")))]
                    {
                        let _ = (unit, credentials, fence);
                        Err::<(), _>("Use the Hub web interface to configure Wi-Fi.")
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                if !this.login.attempt.current(&attempt)
                    || !this
                        .upgrade
                        .as_ref()
                        .is_some_and(|g| g.network == Network::Joining)
                {
                    return;
                }
                match result {
                    Ok(()) => {
                        this.clear_upgrade_wifi(cx);
                        this.open_windows_hub(address, cx);
                    }
                    Err(message) => {
                        if let Some(g) = &mut this.upgrade {
                            g.network = Network::Form;
                        }
                        this.wifi.form_error = Some(message.to_owned());
                        cx.notify();
                    }
                }
            })
            .ok();
        })];
        cx.notify();
    }

    fn open_usb_network_settings(&mut self, cx: &mut Context<Self>) {
        let Some(g) = self.upgrade.as_ref().filter(|g| {
            maintain::usb_address(&g.target.address)
                && self.backend == Backend::Usb
                && g.network == Network::Needed
        }) else {
            return;
        };
        let target = g.target.clone();
        let attempt = self.login.attempt.clone();
        self._work = vec![cx.spawn(async move |this, cx| {
            let checked = cx
                .background_executor()
                .spawn(async move { maintain::verify_fork(&target) })
                .await;
            this.update(cx, |this, cx| {
                if !this.login.attempt.current(&attempt)
                    || !this
                        .upgrade
                        .as_ref()
                        .is_some_and(|g| g.network == Network::Needed)
                {
                    return;
                }
                match checked {
                    Ok(()) => hng_desktop::platform_actions::open(
                        cx,
                        "http://192.168.7.1:8089/#/settings/network",
                    ),
                    Err(e) => {
                        this.wifi.form_error = Some(e.detail);
                        cx.notify();
                    }
                }
            })
            .ok();
        })];
    }

    fn upgrade_network(
        &self,
        state: Network,
        home: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let joining = state == Network::Joining;
        let form = state == Network::Form;
        let mut content = div().flex().flex_col().gap_3();
        if form {
            content = content.child(self.wifi_form(window, cx));
        } else if joining {
            content = content.child(status_chip(
                theme::primary(),
                "Testing Wi-Fi on your Hub…",
                true,
            ));
        } else {
            content = content.child(notice_card(theme::live(), "Hub upgrade complete",
                "Keep the USB cable connected. If the Hub is already online, check that this PC is on the same network and Hub discovery is enabled."))
                .child(div().flex().flex_wrap().gap_2().child(secondary_button("guide-wifi", "Set up Wi-Fi", cx, |this, window, cx| {
                    this.clear_upgrade_wifi(cx);
                    if let Some(g) = &mut this.upgrade { g.network = Network::Form; }
                    this.look_around(cx);
                    this.focus_wifi_form(window, cx);
                    cx.notify();
                })).child(secondary_button("guide-network-web", "Open network settings", cx,
                    |this, _, cx| this.open_usb_network_settings(cx))));
            if let Some(message) = &self.wifi.form_error {
                content = content.child(notice_card(
                    theme::warning(),
                    "Check USB connection",
                    message.clone(),
                ));
            }
        }
        let back = (!joining).then(|| {
            div()
                .flex()
                .gap_2()
                .child(secondary_button(
                    "guide-network-back",
                    "Back",
                    cx,
                    move |this, _, cx| {
                        if form {
                            this.clear_upgrade_wifi(cx);
                            if let Some(g) = &mut this.upgrade {
                                g.network = Network::Needed;
                            }
                            cx.notify();
                        } else {
                            this.guide_to(if home { Stage::Matter } else { Stage::Remotes }, cx);
                        }
                    },
                ))
                .child(secondary_button(
                    "guide-network-skip",
                    "Skip for now",
                    cx,
                    move |this, _, cx| {
                        this.guide_to(if home { Stage::Remotes } else { Stage::Summary }, cx);
                    },
                ))
                .into_any_element()
        });
        step_layout(self.narrow, hub_illustration(HubLook::Live),
            if joining { "Connecting your Hub" } else if form { "Set up Hub Wi-Fi" } else { "Connect your Hub to your network" },
            if form { "Choose a 2.4 GHz network. Setup sends the settings to your verified Hub over USB." }
            else if joining { "Setup will look for this same Hub on your home network." }
            else if home { "Matter needs a home network. Set up Wi-Fi here or skip Matter and continue to remotes." }
            else { "Connect the Hub to pair or test buttons. You can finish now and come back later." },
            content, footer(back, primary_button("guide-network-continue",
                if joining { "Connecting…" } else if form { "Connect and continue" } else { "Check again" },
                !joining, cx, move |this, _, cx| {
                    if form { this.join_upgrade_wifi(cx); }
                    else if home { this.guide_open_home(cx); }
                    else { this.guide_open_remotes(cx); }
                }))).into_any_element()
    }

    /// No editable address while continuing a verified upgrade.
    pub(super) fn upgrade_connect(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let home = self.flow == Some(Flow::Plugins);
        let (busy, problem) = if home {
            (self.plugins.busy.is_some(), self.plugins.problem.as_ref())
        } else {
            (self.remotes.busy.is_some(), self.remotes.problem.as_ref())
        };
        let Some(g) = &self.upgrade else {
            return div().into_any_element();
        };
        if g.network != Network::Idle {
            return self.upgrade_network(g.network, home, window, cx);
        }
        let mut body = div().flex().flex_col().gap_2();
        if let Some(problem) = problem {
            body = body.child(problem_card(problem.title.clone(), problem.detail.clone()));
        }
        let back = (!busy).then(|| {
            secondary_button("upgrade-return", "Back", cx, move |this, _, cx| {
                this.guide_to(if home { Stage::Matter } else { Stage::Remotes }, cx)
            })
            .into_any_element()
        });
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Searching),
            if home {
                "Checking Matter"
            } else {
                "Checking remotes"
            },
            if maintain::usb_address(&g.target.address) {
                "Checking your upgraded USB Hub on the home network.".to_owned()
            } else {
                format!("Using your upgraded Hub at {}", g.target.address)
            },
            body,
            footer(
                back,
                primary_button(
                    "upgrade-retry",
                    if busy { "Connecting…" } else { "Try again" },
                    !busy,
                    cx,
                    move |this, _, cx| {
                        if home {
                            this.guide_open_home(cx)
                        } else {
                            this.guide_open_remotes(cx)
                        }
                    },
                ),
            ),
        )
        .into_any_element()
    }

    pub(super) fn upgrade_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(g) = self.upgrade.as_ref() else {
            return div().into_any_element();
        };
        let version = g.target.online.as_ref().map_or(install::preview_version(),|o|o.release.version());
        let chip = status_chip(
            theme::live(),
            &format!("avias8 {} verified  ·  {}", version, g.target.address),
            false,
        );
        let body = div().flex().flex_col().gap_3().child(chip);
        match g.stage {
            Stage::Matter=> step_layout(self.narrow,hub_illustration(HubLook::Live),
                "Connect your smart home",
                "Your Hub is backed up and upgraded. Connect Apple Home, Google Home or Home Assistant. Alexa support is experimental.",
                body.child(item("1","Review what you’ll share","Sign in to this Hub and check the activity names before adding them to your home."))
                    .child(item("2","Add your Hub once","Setup checks the bridge and shows a QR code when it’s ready. Existing home pairings can stay in place.")),
                footer(Some(secondary_button("upgrade-skip-home","Skip for now",cx,
                    |this,_,cx|this.guide_to(Stage::Remotes,cx)).into_any_element()),
                    primary_button("upgrade-home","Set up Matter",true,cx,|this,_,cx|this.guide_open_home(cx)))).into_any_element(),
            Stage::Remotes=>{
                let updated=!g.updated.is_empty();
                let back=secondary_button("upgrade-home-back","Back",cx,|this,_,cx|this.guide_to(Stage::Matter,cx));
                step_layout(self.narrow,remote_art::remote_image(Model::Ultimate,330.,|_|false,0.,false),
                    "Match your remote to your Hub",
                    if cfg!(feature = "existing-hub") {
                        "Test a button on your paired remote. You can add another remote here."
                    } else {
                        "Choose your remote type. If you have more than one touchscreen, update them one at a time."
                    },
                    body.when(updated,|b|b.child(status_chip(theme::live(),&g.remote_label(),false)))
                        .when(!cfg!(feature = "existing-hub"), |view| {
                            view.child(flows::action_row(
                                "upgrade-usb",
                                "Touchscreen with Harmony-NG",
                                if cfg!(target_os = "android") {
                                    format!("Back up and install avias8 {} over USB Ethernet with your existing owner key.", install::remote_version())
                                } else {
                                    "Check for signed stable touchscreen firmware over USB. Use the computer with the remote owner key.".to_owned()
                                },
                                cx,
                                |this, _, cx| this.open_handset(cx),
                            ))
                        })
                        .child(flows::action_row("upgrade-test","Pair or test buttons",
                            "Companion and Smart Control need no software update. Test a button before pairing again.",cx,
                            |this,_,cx|this.guide_open_remotes(cx))),
                    footer(Some(back.into_any_element()),secondary_button("upgrade-summary",if updated {"Review upgrade"}else{"Skip for now"},cx,
                        |this,_,cx|this.guide_to(Stage::Summary,cx)))).into_any_element()
            }
            Stage::Summary=>step_layout(self.narrow,hub_illustration(HubLook::Live),"Your Hub is upgraded",
                "You can return to Matter or Remotes from Manage a Hub at any time.",
                body.child(details_card(vec![
                    ("Hub settings",if cfg!(target_os = "android") { "Backed up in this app" } else { "Backed up on this computer" }.into()),
                    ("Matter",g.home.label().into()),
                    ("Remote software",if cfg!(feature = "existing-hub") {"Unchanged".into()} else {g.remote_label()}),
                    ("Button test",if g.heard {"Button received"}else{"Not confirmed"}.into())]))
                    .child(div().flex().flex_wrap().gap_2()
                        .child(secondary_button("revisit-home","Matter",cx,|this,_,cx|this.guide_to(Stage::Matter,cx)))
                        .child(secondary_button("revisit-remote","Remotes",cx,|this,_,cx|this.guide_to(Stage::Remotes,cx)))),
                footer(None,primary_button("upgrade-finish","Finish",true,cx,|this,_,cx|this.go_start(cx)))).into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maintain::UPDATE;
    #[test]
    fn upgrade_guide_is_bound_to_the_hub_and_version() {
        let address = "192.168.1.50";
        let info = HubInfo {
            bridge_ready: false,
            stable_version: None,
            online: None,
            #[cfg(desktop_owner)]
            access: None,
            address: address.into(),
            unit: None,
            tag: String::new(),
            mode: Mode::Current,
            platform: "v4".into(),
            kernel: String::new(),
            version: Some("4.0.0".into()),
            health: None,
            no_room: None,
        };
        let mut result = install::check_simulated(address).installed.unwrap();
        let mut guide = Guide::new(&info, &result).unwrap();
        assert_eq!(guide.stage, Stage::Matter);
        assert_eq!(guide.target.address, address);
        assert_eq!(guide.home, Home::Skipped);
        assert!(!guide.heard);
        assert_eq!(guide.remote_label(), "No USB update");
        guide.attempted = true;
        assert_eq!(guide.remote_label(), "Update unconfirmed");
        result.address = "192.168.1.51".into();
        assert!(Guide::new(&info, &result).is_none());
        result.address = address.into();
        result.version = Some("4.0.0".into());
        assert!(Guide::new(&info, &result).is_none());
        result.version = None;
        assert!(Guide::new(&info, &result).is_none());
    }

    #[test]
    fn skipping_network_setup_can_finish_without_another_upgrade() {
        let mut app = gpui::TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |this, w, cx| {
            this.upgrade = Some(Guide {
                stage: Stage::Matter,
                target: Target {
                    online: None,
                    #[cfg(desktop_owner)]
                    access: None,
                    address: "192.168.7.1".into(),
                    unit: None,
                    job: Job::Update,
                },
                network: Network::Needed,
                home: Home::Skipped,
                updated: Vec::new(),
                heard: false,
                attempted: false,
            });
            this.flow = Some(Flow::Plugins);
            this.step = flows::HUB;
            let _ = this.upgrade_connect(w, cx);
            this.upgrade.as_mut().unwrap().network = Network::Form;
            let _ = this.upgrade_connect(w, cx);
            this.guide_to(Stage::Remotes, cx);
            assert_eq!(this.step, Stage::Remotes as usize);
            this.guide_to(Stage::Summary, cx);
            assert_eq!(this.step, Stage::Summary as usize);
            assert!(!this.maintain.run.running);
        })
        .unwrap();
    }

    #[test]
    fn saved_home_needs_a_successful_read() {
        assert_eq!(Home::checked(true, Some(2)), Home::Paired);
        assert_eq!(Home::checked(true, Some(0)), Home::Installed);
        assert_eq!(Home::checked(true, None), Home::Unconfirmed);
        assert_eq!(Home::checked(false, Some(1)), Home::Unconfirmed);
    }

    #[test]
    fn only_a_failed_final_check_can_resume_without_the_write_phases() {
        let mut run = InstallStep {
            list: &UPDATE,
            phases: vec![PhaseState::Done("ok".into()); UPDATE.len()],
            stop: Some(install::Stop::new("timeout", "")),
            ..Default::default()
        };
        assert!(!run.retry_check_only());
        *run.phases.last_mut().unwrap() = PhaseState::Failed;
        assert!(run.retry_check_only());
        run.phases[1] = PhaseState::Failed;
        assert!(!run.retry_check_only());
        run.phases.clear();
        assert!(!run.retry_check_only());
    }
}
