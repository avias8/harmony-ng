//! Desktop home page. Discovery suggests a task only. The selected flow owns all
//! access checks, model verification, backups and confirmation before writing.
use super::*;

#[derive(Default)]
pub(crate) struct StartScan {
    task: Option<Task<()>>,
    found: Option<Vec<FoundHub>>,
    unit: Option<UnitId>,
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
        System::Stock { .. } => match owner_files::issue(hub) {
            Some(message) => UsbAction::Check(message),
            None => UsbAction::Install,
        },
        System::Unknown => UsbAction::Check(
            "Wait for the Hub to finish starting, then reconnect the USB data cable.",
        ),
    }
}

impl Setup {
    pub(crate) fn scan_start(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend;
        // Drop the previous task on refresh or hotplug. This scan does not open
        // an owner session, change trust records or select a Hub for the user.
        self.start_scan = StartScan::default();
        self.start_scan.task = Some(cx.spawn(async move |this, cx| {
            let (found, unit) = cx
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
                    (found, unit)
                })
                .await;
            this.update(cx, |this, cx| {
                this.start_scan.found = Some(found);
                this.start_scan.unit = unit;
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
                            "USB · Logitech firmware detected. Setup will check your existing owner access before installation.",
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
        } else if !has_usb && choices.is_empty() {
            body = body.child(notice_card(
                theme::primary(), "No Hub found yet",
                "Plug in a USB data cable or join the Hub’s network. For a Pro 2400 or a manual address, choose Other connections.",
            ));
        }
        for (index, row) in choices.into_iter().enumerate() {
            body = body.child(div().id(("start-hub", index)).child(action_row(
                "upgrade",
                format!("Update {}", row.name),
                row.detail.clone(),
                cx,
                move |this, window, cx| {
                    if row.refreshed_address(&this.start_updates()).is_some() {
                        this.begin_for(Flow::Update, Some(row.clone()), window, cx);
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
            assert!(matches!(usb_action(&hub), UsbAction::Check(_)));
        }
        hub.system = System::Unknown;
        assert!(matches!(usb_action(&hub), UsbAction::Check(_)));
        hub.system = System::HarmonyNg;
        assert_eq!(usb_action(&hub), UsbAction::Update);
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
