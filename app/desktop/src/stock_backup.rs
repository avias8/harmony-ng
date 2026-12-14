//! Standalone stock backup. No installer phases or firmware writes.
use super::*;
use hng_core::hub::backup::Backup;

#[derive(Clone)]
pub(super) struct Choice {
    model: String,
    target: install::Target,
}

impl Choice {
    fn from_status(hub: &HubStatus, backend: Backend) -> Option<Self> {
        let System::Stock { version, .. } = &hub.system else {
            return None;
        };
        if backend == Backend::Usb
            && (hub.unit.is_none() || (cfg!(target_os = "linux") && !hub.standard_stock_hub()))
        {
            return None;
        }
        let address = hub
            .wifi
            .as_ref()
            .filter(|wifi| wifi.is_connected())?
            .address
            .clone()?;
        Some(Self {
            model: format!(
                "{} · Logitech {}",
                hub.model.name(),
                version.as_deref().unwrap_or("firmware")
            ),
            target: install::Target {
                unit: hub.unit,
                address,
                old_setup: OldSetup::Keep,
                resume: false,
            },
        })
    }
}

pub(super) enum Page {
    Choose,
    Review(Choice),
    Copying(Arc<Mutex<String>>),
    Failed(install::Stop),
    Saved(Backup),
    Preview,
}

impl Setup {
    pub(super) fn backup_choice(&self) -> Option<Choice> {
        if cfg!(feature = "upgrade-only") || self.install.running || self.missing_stock_key {
            return None;
        }
        Choice::from_status(self.found()?, self.backend)
    }

    pub(super) fn backup_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        secondary_button("backup-only", "Back up only", cx, |this, _, cx| {
            this.open_stock_backup(cx)
        })
    }

    fn open_stock_backup(&mut self, cx: &mut Context<Self>) {
        if cfg!(feature = "upgrade-only") || self.install.running || self.stock_backup.is_some() {
            return;
        }
        self.missing_stock_key = self.backend == Backend::Usb && !install::has_owner_key();
        self.looking_since = Some(Instant::now());
        self.stock_backup = Some(self.backup_choice().map_or(Page::Choose, Page::Review));
        cx.notify();
    }

    pub(super) fn copying_stock(&self) -> bool {
        matches!(self.stock_backup, Some(Page::Copying(_)))
    }

    fn start_stock_copy(&mut self, cx: &mut Context<Self>) {
        let Some(Page::Review(choice)) = &self.stock_backup else {
            return;
        };
        let target = choice.target.clone();
        let backend = self.backend;
        let progress = Arc::new(Mutex::new("Checking your Hub".to_owned()));
        self.stock_backup = Some(Page::Copying(progress.clone()));
        cx.notify();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            if !this
                .update(cx, |this, cx| {
                    if !this.copying_stock() {
                        return false;
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false)
            {
                return;
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let next = match backend {
                Backend::Simulated => {
                    cx.background_executor()
                        .timer(Duration::from_millis(750))
                        .await;
                    Page::Preview
                }
                Backend::Usb => {
                    let shared = progress.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            install::backup_only(&target, &mut |words| {
                                *shared.lock().unwrap_or_else(|e| e.into_inner()) = words;
                            })
                        })
                        .await;
                    match result {
                        Ok(saved) => Page::Saved(saved),
                        Err(error) => Page::Failed(error),
                    }
                }
            };
            let _ = this.update(cx, |this, cx| {
                if matches!(&this.stock_backup, Some(Page::Copying(p)) if Arc::ptr_eq(p, &progress))
                {
                    this.stock_backup = Some(next);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn stock_backup_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let back = |cx: &mut Context<Self>| {
            Some(
                secondary_button("backup-back", "Back", cx, |this, _, cx| this.go_start(cx))
                    .into_any_element(),
            )
        };
        let done = |cx: &mut Context<Self>| {
            primary_button("backup-finish", "Done", true, cx, |this, _, cx| {
                this.go_start(cx)
            })
        };
        match self.stock_backup.as_ref().expect("backup page") {
            Page::Choose => {
                let choice = self.backup_choice();
                let help = if self.missing_stock_key {
                    "Use the computer that already has the Hub’s Harmony owner key. Then return to the start screen and try again."
                } else if self.found().is_none() {
                    "Connect one Logitech Hub with a USB data cable. Leave it powered and connected to your network."
                } else if !matches!(self.found().map(|h| &h.system), Some(System::Stock { .. })) {
                    "This option needs Logitech firmware. For Harmony-NG, use Manage a Hub."
                } else if !self.on_wifi() {
                    "The Hub needs a local network address. Return to Set up Hub to check Wi-Fi first."
                } else if choice.is_none() {
                    "Setup could not confirm this Hub’s identity. Reconnect the USB data cable and try again."
                } else {
                    "Check the Hub and its network address before continuing."
                };
                step_layout(self.narrow, hub_illustration(HubLook::Searching), "Back up only", help,
                    self.detection_view(),
                    footer(back(cx), primary_button("backup-review", "Review backup", choice.is_some(), cx,
                        move |this, _, cx| {
                            if matches!(this.stock_backup, Some(Page::Choose)) {
                                this.stock_backup = choice.clone().map(Page::Review).or(Some(Page::Choose));
                                cx.notify();
                            }
                        }))).into_any_element()
            }
            Page::Review(choice) => {
                let compact = self.remotes.viewport_h < 690.0;
                let privacy = || notice_card(
                    theme::warning(),
                    "Keep the backup private",
                    "It can contain Wi-Fi and account data. Setup may use a temporary copy tool in Hub memory.",
                );
                let details = div().flex().flex_col().gap_3()
                    .child(notice_card(
                        theme::primary(),
                        format!("{} · {}", choice.model, choice.target.address),
                        if compact {
                            "Setup checks the Hub identity and owner key, then saves /cache and /data to a dated file. Older backups stay in place."
                        } else {
                            "Setup checks the USB identity and your existing owner key."
                        },
                    ))
                    .when(!compact, |v| v.child(notice_card(
                        theme::live(),
                        "What gets saved",
                        "A dated copy of /cache and /data. Existing backups are kept. Firmware images are separate.",
                    )))
                    .when(!compact, |v| v.child(privacy()));
                let actions = div().flex_none().flex().flex_col()
                    .when(compact, |v| v.pt_2().child(privacy()))
                    .child(footer(back(cx), primary_button(
                        "backup-confirm", "Save backup", true, cx,
                        |this, _, cx| this.start_stock_copy(cx),
                    )));
                step_layout(
                    self.narrow || compact, hub_illustration(HubLook::Idle),
                    "Back up your Logitech settings?",
                    "Your Hub stays on Logitech firmware.",
                    details, actions,
                ).into_any_element()
            }
            Page::Copying(progress) => {
                let label = progress.lock().unwrap_or_else(|e| e.into_inner()).clone();
                step_layout(self.narrow, hub_illustration(HubLook::Saving),
                    "Backing up your Hub", "Keep the Hub connected and this window open.",
                    status_chip(theme::primary(), &label, true), div()).into_any_element()
            }
            Page::Failed(stop) => step_layout(
                self.narrow, hub_illustration(HubLook::Stopped),
                "Backup not confirmed", "Leave the Hub on Logitech firmware until a backup checks out.",
                problem_card(stop.title.clone(), stop.detail.clone()),
                footer(back(cx), primary_button("backup-again", "Check Hub again", true, cx,
                    |this, _, cx| {
                        if matches!(this.stock_backup, Some(Page::Failed(_))) {
                            this.detection = Detection::Looking;
                            this.stock_backup = None;
                            this.open_stock_backup(cx);
                        }
                    }))).into_any_element(),
            Page::Saved(saved) => {
                let path = saved.path.clone();
                step_layout(self.narrow, hub_illustration(HubLook::Live),
                    "Backup saved and checked", "Your Hub is still on Logitech firmware. Keep a second copy somewhere private.",
                    div().flex().flex_col().gap_3()
                        .child(notice_card(theme::live(), "Read back /cache and /data",
                            format!("{} entries  ·  {:.1} MiB", saved.entries, saved.bytes as f64 / 1_048_576.0)))
                        .child(notice_card(theme::primary(), "Dated archive",
                            path.file_name().unwrap_or_default().to_string_lossy().into_owned())),
                    footer(Some(secondary_button("backup-folder","Show file",cx,
                        move |_, _, cx| cx.reveal_path(&path)).into_any_element()), done(cx))).into_any_element()
            }
            Page::Preview => step_layout(self.narrow, hub_illustration(HubLook::Live),
                "Backup preview complete", "This was a simulated Hub. No files were saved.",
                notice_card(theme::primary(), "On a real Hub",
                    "Setup reads back /cache and /data before showing the dated file. Installation stays separate."),
                footer(None, done(cx))).into_any_element(),
        }
    }
}

#[cfg(all(test, not(feature = "upgrade-only")))]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use hng_core::hub::unit_id::UnitId;

    #[test]
    fn a_real_choice_requires_a_stock_identity_and_an_address() {
        let mut hub = detect::simulated_hub(Some("Example".into()));
        // A simulated Hub with no serial must never be usable as a physical target.
        assert!(Choice::from_status(&hub, Backend::Usb).is_none());
        hub.unit = UnitId::from_serial("12345678901234-123456");
        let selected = Choice::from_status(&hub, Backend::Usb).unwrap();
        assert_eq!(selected.target.unit, hub.unit);
        assert!(!selected.target.resume);
        hub.wifi.as_mut().unwrap().address = None;
        assert!(Choice::from_status(&hub, Backend::Usb).is_none());
        hub.wifi = detect::simulated_hub(Some("Other".into())).wifi;
        for system in [System::Unknown, System::HarmonyNg] {
            hub.system = system;
            assert!(Choice::from_status(&hub, Backend::Usb).is_none());
        }
    }

    #[test]
    fn preview_confirmation_cannot_fall_through_to_install_or_claim_a_saved_file() {
        let mut app = TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |this, w, cx| {
            this.detection = Detection::Found(detect::simulated_hub(Some("Example".into())));
            this.open_stock_backup(cx);
            assert!(matches!(this.stock_backup, Some(Page::Review(_))));
            assert!(!this.looks_on_usb());
            this.on_submit(&Submit, w, cx);
            assert!(matches!(this.stock_backup, Some(Page::Review(_))));
            this.start_stock_copy(cx);
            let Some(Page::Copying(first)) = this.stock_backup.as_ref() else {
                panic!("no progress screen")
            };
            let first = first.clone();
            this.start_stock_copy(cx);
            this.go_start(cx);
            this.start_install(cx);
            assert!(matches!(&this.stock_backup, Some(Page::Copying(p)) if Arc::ptr_eq(p, &first)));
            assert!(!this.install.running && this.install.installed.is_none());
        })
        .unwrap();
        app.run_until_parked();
        app.executor().advance_clock(Duration::from_secs(1));
        app.run_until_parked();
        win.update(&mut app, |this, _, cx| {
            assert!(matches!(this.stock_backup, Some(Page::Preview)));
            assert!(!this.install.running && this.install.installed.is_none());
            this.go_start(cx);
            assert!(this.stock_backup.is_none() && this.flow.is_none());
        })
        .unwrap();
    }

    #[test]
    fn disconnect_and_failed_copy_offer_no_install_transition() {
        let mut app = TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |this, _, cx| {
            this.detection = Detection::Found(detect::simulated_hub(None));
            this.open_stock_backup(cx);
            assert!(this.backup_choice().is_none());
            assert!(matches!(this.stock_backup, Some(Page::Choose)));
            assert!(this.looks_on_usb());
            this.detection = Detection::Found(detect::simulated_hub(Some("Example".into())));
            this.missing_stock_key = true;
            assert!(this.backup_choice().is_none());
            this.missing_stock_key = false;
            this.old_setup = Some(OldSetup::Keep);
            this.flow = Some(Flow::Install);
            this.step = INSTALL;
            assert!(this.install_target().is_some());
            this.stock_backup = Some(Page::Failed(install::identity_stop()));
            this.start_stock_copy(cx);
            this.start_install(cx);
            assert!(matches!(this.stock_backup, Some(Page::Failed(_))));
            assert!(!this.install.running);
            this.go_start(cx);
            assert!(this.flow.is_none() && this.stock_backup.is_none());
        })
        .unwrap();
    }
}
