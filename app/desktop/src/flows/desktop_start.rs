//! Desktop home page. Discovery suggests a task only. The selected flow owns all
//! access checks, model verification, backups and confirmation before writing.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteUsb {
    Hid,
    Network,
    NeedsSetup(&'static str),
}

#[derive(Default)]
pub(crate) struct StartScan {
    task: Option<Task<()>>,
    found: Option<Vec<FoundHub>>,
    unit: Option<UnitId>,
    stable_version: Option<String>,
    remote: Option<RemoteUsb>,
}

fn remote_usb_row_copy(remote: RemoteUsb) -> Option<(&'static str, &'static str)> {
    match remote {
        RemoteUsb::Hid if !handset::updates_only() => Some((
            "Set up touchscreen remote",
            "USB · Logitech touchscreen detected — click to check model and start setup.",
        )),
        RemoteUsb::Hid => None,
        RemoteUsb::Network => Some((
            "Check connected touchscreen remote",
            "USB network ready — click to check software, move to Linux 6.18, or update.",
        )),
        RemoteUsb::NeedsSetup("address") => Some((
            "Finish touchscreen USB connection",
            "USB remote detected — set its local USB network address to continue.",
        )),
        RemoteUsb::NeedsSetup("driver") => Some((
            "Finish touchscreen USB connection",
            "USB remote detected — check its USB network driver to continue.",
        )),
        RemoteUsb::NeedsSetup(_) => Some((
            "Finish touchscreen USB connection",
            "USB remote detected — another network is using 192.168.2.x.",
        )),
    }
}

impl StartScan {
    pub(crate) fn idle(&self) -> bool {
        self.task.is_none() && self.found.is_none()
    }
}

#[derive(Debug, PartialEq, Eq)]
enum UsbAction {
    Install,
    Update,
    Check(&'static str),
}

fn usb_action(hub: &HubStatus) -> UsbAction {
    match hub.system {
        System::HarmonyNg => UsbAction::Update,
        System::Stock { .. } => {
            // In unified Setup (`factory_install`), an older official stock firmware
            // (e.g. 4.15.330) can enter the install flow so stock_fw_ui updates it first.
            if cfg!(factory_install)
                && hub.standard_stock_hub()
                && matches!(
                    &hub.system,
                    System::Stock {
                        skin: Some(skin),
                        version: Some(_),
                    } if hng_core::stock_fw::known_newest_firmware(*skin).is_some()
                )
            {
                return UsbAction::Install;
            }
            match owner_files::issue(hub) {
                Some(message) => UsbAction::Check(message),
                None => UsbAction::Install,
            }
        }
        System::Unknown => UsbAction::Check(
            "Wait for the Hub to finish starting, then reconnect the USB data cable.",
        ),
    }
}

fn normalize_version(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed.strip_prefix('v').unwrap_or(trimmed)
}

fn is_up_to_date(hub_version: Option<&str>, stable_version: Option<&str>) -> bool {
    let (Some(hub), Some(latest)) = (hub_version, stable_version) else {
        return false;
    };
    let hub = normalize_version(hub);
    let latest = normalize_version(latest);
    !hub.is_empty() && !latest.is_empty() && hub == latest
}

fn hub_card_presentation(
    row: &HubChoice,
    stable_version: Option<&str>,
) -> (&'static str, String, String, bool) {
    if is_up_to_date(row.version.as_deref(), stable_version) {
        (
            "manage",
            format!("Manage {}", row.name),
            format!("Up to date · {}", row.detail),
            true,
        )
    } else {
        (
            "upgrade",
            format!("Update {}", row.name),
            row.detail.clone(),
            false,
        )
    }
}

fn install_subtitle(hub: &HubStatus) -> &'static str {
    if !cfg!(factory_install) {
        return "USB · Logitech firmware detected. Setup will check your existing owner access before installation.";
    }
    if let System::Stock {
        skin: Some(skin),
        version: Some(current),
    } = &hub.system
    {
        if hng_core::stock_fw::known_newest_firmware(*skin)
            .is_some_and(|newest| current.trim() != newest)
        {
            return "USB · Older Logitech software detected. Setup will help update it first, then guide you through installing Harmony-NG.";
        }
    }
    "USB · Logitech Hub detected. Setup will back up your settings before installing Harmony-NG."
}

impl Setup {
    pub(super) fn apply_start_demo(&mut self, state: &str) {
        let make_stock = |version: &str| {
            let mut hub = detect::simulated_hub(Some("Living Room".into()));
            hub.unit = UnitId::from_serial("20200101000000-123456");
            hub.system = System::Stock {
                skin: Some(97),
                version: Some(version.into()),
            };
            hub
        };
        let make_lan = |name: &str, id: &str, last: u8, version: &str| FoundHub {
            name: name.to_owned(),
            id: id.to_owned(),
            address: std::net::Ipv4Addr::new(192, 168, 1, last),
            version: Some(version.to_owned()),
            auth: true,
            ram: None,
        };
        match state {
            "start-factory" => {
                self.detection = Detection::Found(make_stock("4.15.600"));
                self.start_scan.found = Some(vec![]);
                self.start_scan.stable_version = None;
                self.start_scan.remote = None;
            }
            "start-older-stock" => {
                self.detection = Detection::Found(make_stock("4.15.330"));
                self.start_scan.found = Some(vec![]);
                self.start_scan.stable_version = None;
                self.start_scan.remote = None;
            }
            "start-up-to-date" => {
                self.detection = Detection::Looking;
                self.start_scan.found = Some(vec![make_lan(
                    "Living Room",
                    "20200101000000-123456",
                    50,
                    "4.1.2",
                )]);
                self.start_scan.stable_version = Some("4.1.2".into());
                self.start_scan.remote = None;
            }
            "start-mixed" => {
                self.detection = Detection::Found(make_stock("4.15.600"));
                self.start_scan.found = Some(vec![make_lan(
                    "Theatre",
                    "20200101000000-654321",
                    51,
                    "4.0.0",
                )]);
                self.start_scan.stable_version = None;
                self.start_scan.remote = None;
            }
            "start-remote-usb" => {
                self.detection = Detection::Looking;
                self.start_scan.found = Some(vec![]);
                self.start_scan.stable_version = None;
                self.start_scan.remote = Some(RemoteUsb::Hid);
            }
            _ => {}
        }
    }

    pub(crate) fn scan_start(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend;
        // Drop the previous task on refresh or hotplug. This scan does not open
        // an owner session, change trust records or select a Hub for the user.
        self.start_scan = StartScan::default();
        self.start_scan.task = Some(cx.spawn(async move |this, cx| {
            let (found, unit, stable_version, remote) = cx
                .background_executor()
                .spawn(async move {
                    let mut found = backend.find_hubs();
                    if backend == Backend::Simulated {
                        for hub in &mut found {
                            hub.version = Some("4.0.0".into());
                        }
                    }
                    let direct = found
                        .iter()
                        .any(|h| h.address == hng_core::remote::usb_net::HUB_IP);
                    let unit = if backend == Backend::Usb && direct {
                        detect::usb_unit()
                    } else {
                        None
                    };
                    let stable_version = if backend == Backend::Usb {
                        hng_core::release::stable::Stable::latest()
                            .ok()
                            .filter(|r| r.hub_ready())
                            .map(|r| r.version().to_owned())
                    } else {
                        None
                    };
                    let remote = if backend == Backend::Usb && !cfg!(feature = "existing-hub") {
                        use hng_core::remote::usb_net::{detect_usb_state, UsbLinkState};
                        match detect_usb_state() {
                            Ok(UsbLinkState::Hid) => Some(RemoteUsb::Hid),
                            Ok(UsbLinkState::Ethernet { .. }) => Some(RemoteUsb::Network),
                            Err(code @ ("address" | "driver" | "conflict")) => {
                                Some(RemoteUsb::NeedsSetup(code))
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    (found, unit, stable_version, remote)
                })
                .await;
            this.update(cx, |this, cx| {
                this.start_scan.found = Some(found);
                this.start_scan.unit = unit;
                this.start_scan.stable_version = stable_version;
                this.start_scan.remote = remote;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn start_updates(&self) -> Vec<HubChoice> {
        let Some(found) = self.start_scan.found.as_deref() else {
            return vec![];
        };
        hub_choices(
            found,
            self.found(),
            self.start_scan.unit,
            Flow::Update,
            &self.ram,
        )
        .into_iter()
        .filter(|row| row.usable)
        .collect()
    }

    fn choose_install(&mut self, shown: &HubStatus, window: &mut Window, cx: &mut Context<Self>) {
        if self.found() == Some(shown) && usb_action(shown) == UsbAction::Install {
            self.begin(Flow::Install, window, cx);
        }
    }

    pub(super) fn start_hub_list(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut body = div().flex().flex_col().gap_2();
        let choices = self.start_updates();
        let has_usb = !matches!(self.detection, Detection::Looking);
        match &self.detection {
            Detection::Found(hub) => match usb_action(hub) {
                UsbAction::Install => {
                    let shown = hub.clone();
                    body = body.child(action_row(
                            "install",
                            "Install Harmony-NG",
                            install_subtitle(&shown),
                            cx,
                            move |this, window, cx| this.choose_install(&shown, window, cx),
                        ));
                }
                UsbAction::Update => {
                    let direct = choices.iter().any(|row| {
                        maintain::usb_address(&row.address)
                            || hub.wifi.as_ref().and_then(|w| w.address.as_ref())
                                == Some(&row.address)
                    });
                    if !direct && self.start_scan.found.is_some() {
                        body = body.child(notice_card(theme::warning(),
                                "Harmony-NG detected on USB",
                                "The update connection isn’t ready. Check the USB network adapter or data cable, then choose Look again."));
                    }
                }
                UsbAction::Check(message) => {
                    body = body.child(notice_card(theme::warning(), "Check the USB Hub", message));
                }
            },
            Detection::Problem { title, detail } => {
                body = body.child(notice_card(theme::warning(), *title, detail.clone()));
            }
            Detection::Looking => {}
        }
        if self.start_scan.found.is_none() {
            body = body.child(div().flex().child(status_chip(
                theme::primary(),
                "Looking for USB and LAN Hubs…",
                true,
            )));
        } else if !has_usb && choices.is_empty() && self.start_scan.remote.is_none() {
            body = body.child(notice_card(
                theme::primary(), "No Hub found yet",
                "Plug in a micro-USB data cable, or join the same Wi-Fi network as your Hub. For a Pro 2400 or a manual address, choose Other connections.",
            ));
        }
        if !cfg!(feature = "existing-hub") {
            if let Some(remote) = self.start_scan.remote {
                if let Some((title, subtitle)) = remote_usb_row_copy(remote) {
                    body = body.child(action_row(
                        "start-remote",
                        title,
                        subtitle,
                        cx,
                        |this, _, cx| {
                            this.open_handset(cx);
                            this.run_handset(cx);
                        },
                    ));
                } else {
                    body = body.child(notice_card(
                        theme::warning(),
                        "Touchscreen remote on Logitech software",
                        "This build updates Harmony-NG touchscreens only. Keep stock remotes on Logitech software or use unified Setup.",
                    ));
                }
            }
        }
        let stable_version = self.start_scan.stable_version.as_deref();
        for (index, row) in choices.into_iter().enumerate() {
            let (icon, title, detail, up_to_date) = hub_card_presentation(&row, stable_version);
            body = body.child(div().id(("start-hub", index)).child(action_row(
                icon,
                title,
                detail,
                cx,
                move |this, window, cx| {
                    if row.refreshed_address(&this.start_updates()).is_some() {
                        if up_to_date {
                            this.managed_hub = Some(row.clone());
                            this.managing = true;
                            cx.notify();
                        } else {
                            this.begin_for(Flow::Update, Some(row.clone()), window, cx);
                        }
                    }
                },
            )));
        }
        body.child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(secondary_button(
                    "start-refresh",
                    "Look again",
                    cx,
                    |this, _, cx| this.scan_start(cx),
                ))
                .child(secondary_button(
                    "start-other",
                    "Other connections",
                    cx,
                    |this, _, cx| {
                        this.start_choice = Some(Flow::Install);
                        this.start_scan = Default::default();
                        cx.notify();
                    },
                )),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock() -> HubStatus {
        let mut hub = detect::simulated_hub(Some("Home".into()));
        hub.unit = UnitId::from_serial("20200101000000-123456");
        hub
    }

    fn network(last: u8) -> FoundHub {
        FoundHub {
            name: "Theatre".to_owned(),
            id: "20200101000000-654321".to_owned(),
            address: std::net::Ipv4Addr::new(192, 168, 1, last),
            version: Some("4.1.2".into()),
            auth: true,
            ram: None,
        }
    }

    #[test]
    fn hub_card_shows_manage_when_up_to_date_and_update_when_behind() {
        let mut choice = hub_choices(
            &[network(51)],
            None,
            None,
            Flow::Update,
            &Default::default(),
        )
        .remove(0);

        // Offline (no confirmed signed stable release): always offer Update.
        choice.version = Some("4.1.0".into());
        let (icon, title, _, up_to_date) = hub_card_presentation(&choice, None);
        assert_eq!(icon, "upgrade");
        assert_eq!(title, "Update Theatre");
        assert!(!up_to_date);

        // Exact signed stable match (with or without leading 'v'): offer Manage.
        choice.version = Some("4.1.2".into());
        let (icon, title, detail, up_to_date) = hub_card_presentation(&choice, Some("4.1.2"));
        assert_eq!(icon, "manage");
        assert_eq!(title, "Manage Theatre");
        assert!(detail.starts_with("Up to date · "));
        assert!(up_to_date);

        choice.version = Some("v4.1.2".into());
        assert!(hub_card_presentation(&choice, Some("4.1.2")).3);

        // Older than signed stable: offer Update (never falsely mark 4.0.8 up to date).
        choice.version = Some("4.0.8".into());
        let (icon, title, _, up_to_date) = hub_card_presentation(&choice, Some("4.1.2"));
        assert_eq!(icon, "upgrade");
        assert_eq!(title, "Update Theatre");
        assert!(!up_to_date);

        choice.version = None;
        assert!(!hub_card_presentation(&choice, Some("4.1.2")).3);
    }

    #[test]
    fn start_demo_modes_populate_device_matrix() {
        let mut app = gpui::TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |view, _, _| {
            view.apply_start_demo("start-factory");
            assert_eq!(view.start_updates().len(), 0);
            assert!(matches!(view.detection, Detection::Found(_)));

            view.apply_start_demo("start-older-stock");
            if let Detection::Found(hub) = &view.detection {
                assert_eq!(
                    hub.system,
                    System::Stock {
                        skin: Some(97),
                        version: Some("4.15.330".into()),
                    }
                );
            } else {
                panic!("expected older stock Hub");
            }

            view.apply_start_demo("start-up-to-date");
            let list = view.start_updates();
            assert_eq!(list.len(), 1);
            assert_eq!(view.start_scan.stable_version.as_deref(), Some("4.1.2"));
            assert!(
                hub_card_presentation(&list[0], view.start_scan.stable_version.as_deref()).3
            );

            view.apply_start_demo("start-mixed");
            assert!(matches!(view.detection, Detection::Found(_)));
            assert_eq!(view.start_updates().len(), 1);
            assert_eq!(view.start_updates()[0].name, "Theatre");
        })
        .unwrap();
    }

    #[test]
    fn start_demo_and_copy_handle_proactive_usb_remote_detection() {
        let mut app = gpui::TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |view, _, _| {
            view.apply_start_demo("start-remote-usb");
            assert_eq!(view.start_scan.remote, Some(RemoteUsb::Hid));
        })
        .unwrap();

        let hid = remote_usb_row_copy(RemoteUsb::Hid);
        if handset::updates_only() {
            assert!(hid.is_none());
        } else {
            assert_eq!(hid.unwrap().0, "Set up touchscreen remote");
        }
        assert_eq!(
            remote_usb_row_copy(RemoteUsb::Network).unwrap().0,
            "Check connected touchscreen remote"
        );
        for code in ["address", "driver", "conflict"] {
            assert_eq!(
                remote_usb_row_copy(RemoteUsb::NeedsSetup(code)).unwrap().0,
                "Finish touchscreen USB connection"
            );
        }
    }

    #[test]
    fn only_recognized_stock_offers_setup() {
        let mut hub = stock();
        assert_eq!(usb_action(&hub), UsbAction::Install);
        hub.unit = None;
        assert!(matches!(usb_action(&hub), UsbAction::Check(_)));
        hub = stock();
        for (skin, version) in [(115, "4.15.600"), (97, "4.0.0")] {
            hub.system = System::Stock {
                skin: Some(skin),
                version: Some(version.into()),
            };
            if cfg!(factory_install) && skin == 97 {
                // Unified Setup accepts older official stock firmware so stock_fw_ui can update it first.
                assert_eq!(usb_action(&hub), UsbAction::Install);
            } else {
                assert!(matches!(usb_action(&hub), UsbAction::Check(_)));
            }
        }
        hub.system = System::Unknown;
        assert!(matches!(usb_action(&hub), UsbAction::Check(_)));
        hub.system = System::HarmonyNg;
        assert_eq!(usb_action(&hub), UsbAction::Update);
    }

    #[test]
    fn install_subtitle_explains_older_stock_firmware_without_jargon() {
        let mut hub = stock();
        let current = install_subtitle(&hub);
        assert!(!current.contains("SSH"));
        if cfg!(factory_install) {
            assert!(current.contains("back up your settings"));
            hub.system = System::Stock {
                skin: Some(97),
                version: Some("4.15.330".into()),
            };
            let older = install_subtitle(&hub);
            assert!(older.contains("Older Logitech software"));
            assert!(!older.contains("SSH"));
        }
    }

    #[test]
    fn mixed_hubs_keep_their_own_action_and_unknown_usb_is_not_an_update() {
        let mut app = gpui::TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |view, _, _| {
            view.start_scan.found = Some(vec![network(50), network(51)]);
            let mut hub = stock();
            for system in [hub.system.clone(), System::Unknown, System::HarmonyNg] {
                hub.system = system;
                view.detection = Detection::Found(hub.clone());
                let list = view.start_updates();
                assert!(list.iter().any(|c| c.address == "192.168.1.51"));
                assert_eq!(
                    list.iter().any(|c| c.address == "192.168.1.50"),
                    hub.system == System::HarmonyNg
                );
                assert!(view.flow.is_none());
                assert!(!view.maintain.run.running);
            }
        })
        .unwrap();
    }

    #[test]
    fn selection_does_not_follow_a_replacement_or_fallback_to_another_hub() {
        let list = hub_choices(
            &[network(51)],
            None,
            None,
            Flow::Update,
            &Default::default(),
        );
        let selected = &list[0];
        assert_eq!(selected.refreshed_address(&list), Some("192.168.1.51"));
        assert_eq!(selected.refreshed_address(&[]), None);
        let mut other = network(51);
        other.id = "20200101000000-123456".into();
        for rows in [
            vec![network(52)],
            vec![network(51), network(51)],
            vec![other],
        ] {
            let next = hub_choices(&rows, None, None, Flow::Update, &Default::default());
            assert_eq!(selected.refreshed_address(&next), None);
        }
    }

    #[test]
    fn changed_usb_hub_cannot_start_the_previous_install() {
        let mut app = gpui::TestAppContext::single();
        let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
        win.update(&mut app, |view, window, cx| {
            let selected = stock();
            let mut replacement = stock();
            replacement.unit = UnitId::from_serial("20200101000000-654321");
            view.detection = Detection::Found(replacement);
            view.choose_install(&selected, window, cx);
            assert!(view.flow.is_none());
            view.detection = Detection::Found(selected.clone());
            view.choose_install(&selected, window, cx);
            assert_eq!(view.flow, Some(Flow::Install));
            assert_eq!(view.step, CONNECT);
            assert!(view.stock_backup.is_none());
            assert!(!view.maintain.run.running);
        })
        .unwrap();
    }
}
