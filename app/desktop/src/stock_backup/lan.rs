//! Backup only. A LAN check never produces an installation approval.
use super::*;
use export::lan::Selection as LanSelection;

pub(crate) enum Page {
    Address(Entity<TextField>, Entity<TextField>),
    Busy(&'static str),
    Ready(LanSelection, Option<Box<ssh::Session>>),
    Saved(Receipt),
    Failed(Stop),
}

fn check(selection: LanSelection) -> Result<Page, Stop> {
    use hng_core::owner_key;
    let key = owner_key::ssh_dir()
        .and_then(|dir| owner_key::find(&dir))
        .ok()
        .flatten()
        .ok_or_else(|| {
            Stop::new(
                "No existing owner key",
                "Use the computer that already has owner access to this Hub.",
            )
        })?;
    let hosts = ssh::known_hosts_file()
        .filter(|p| p.is_file())
        .ok_or_else(|| {
            Stop::new(
                TRUST_MISSING,
                "Use the existing trusted hosts file for this Hub.",
            )
        })?;
    let host = install::host_at(&selection.ip().to_string())?;
    let mut session = ssh::Session::connect_trusted(&host, &key.private_path, &hosts)
        .map_err(|e| install::ssh_stop(&e))?;
    selection.check(&mut session).map_err(backup_problem)?;
    Ok(Page::Ready(selection, Some(Box::new(session))))
}

impl Setup {
    pub(crate) fn lan_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().child(secondary_button(
            "lan-backup",
            "Back up Logitech settings over LAN",
            cx,
            |this, window, cx| this.open_lan(window, cx),
        ))
    }

    pub(crate) fn open_lan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| TextField::new("Hub address", "192.168.1.50", cx));
        let serial = cx.new(|cx| {
            TextField::new("Factory serial", "14 digits, hyphen, 6 digits", cx).password()
        });
        if self.backend == Backend::Simulated {
            field.update(cx, |f, cx| f.set_text("192.168.1.50", cx));
            serial.update(cx, |f, cx| f.set_text("00000000000000-000001", cx));
        }
        window.focus(&field.read(cx).focus_handle(cx), cx);
        self.lan_backup = Some(Page::Address(field, serial));
        cx.notify();
    }

    fn lan_action(&mut self, model: Option<&'static str>, cx: &mut Context<Self>) {
        let simulated = self.backend == Backend::Simulated;
        let job = match (self.lan_backup.take(), model) {
            (Some(Page::Address(field, serial)), Some(model)) => {
                let selection = LanSelection::new(field.read(cx).text(),serial.read(cx).text(),model)
                    .ok_or_else(|| Stop::new("Check the Hub details","Use a private IPv4 address and the factory serial with 14 digits, a hyphen and 6 digits."));
                self.lan_backup = Some(Page::Busy("Checking trusted access and Hub identity…"));
                cx.background_executor().spawn(async move {
                    let selected = selection?;
                    if simulated {
                        if Some(selected)
                            != LanSelection::new("192.168.1.50", "00000000000000-000001", model)
                        {
                            return Err(backup_problem(export::Error::Identity));
                        }
                        return Ok(Page::Ready(selected, None));
                    }
                    check(selected)
                })
            }
            (Some(Page::Ready(selection, Some(mut session))), None) if !simulated => {
                self.lan_backup = Some(Page::Busy("Copying settings and verifying the archive…"));
                cx.background_executor().spawn(async move {
                    let receipt = selection
                        .save(&mut *session, &private_root()?, &mut |_| {})
                        .map_err(backup_problem)?;
                    Ok(Page::Saved(receipt))
                })
            }
            (Some(Page::Ready(_, None)), None) if simulated => {
                self.lan_backup = Some(Page::Busy("Verifying sample settings..."));
                cx.background_executor().spawn(async move {
                    #[cfg(test)]
                    let dir = fixture_dir();
                    #[cfg(not(test))]
                    let dir = std::env::temp_dir()
                        .join("Harmony-NG Preview")
                        .join("Simulated Hub");
                    let receipt = fixture::capture(fixture::Case::Good, &dir, &mut |_| {})
                        .map_err(backup_problem)?;
                    receipt.verify(fixture::unit()).map_err(backup_problem)?;
                    Ok(Page::Saved(receipt))
                })
            }
            (other, _) => {
                self.lan_backup = other;
                return;
            }
        };
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |view, cx| {
                view.lan_backup = Some(result.unwrap_or_else(|mut stop| {
                    if matches!(
                        stop.diagnostic,
                        Diagnostic::Export(export::Error::Connection)
                    ) {
                        stop.detail = "Check the network connection and try again.".into();
                    }
                    Page::Failed(stop)
                }));
                cx.notify();
            });
        })
        .detach();
    }
}

impl Page {
    pub(crate) fn busy(&self) -> bool {
        matches!(self, Self::Busy(_))
    }

    pub(crate) fn view(&self, narrow: bool, cx: &mut Context<Setup>) -> AnyElement {
        let content = div().flex().flex_col().gap_3();
        let content = match self {
            Self::Address(field,serial) => content.child(field_label("Hub IPv4 address")).child(field.clone())
                .child(field_label("Factory serial from your own records")).child(serial.clone())
                .child(field_label("Confirm your model to check access"))
                .child(div().flex().flex_wrap().gap_2()
                    .child(secondary_button("lan-standard","Standard Hub",cx,|this,_,cx| this.lan_action(Some("standard"),cx)))
                    .child(secondary_button("lan-pro","Pro 2400",cx,|this,_,cx| this.lan_action(Some("pro-2400"),cx)))) ,
            Self::Busy(label) => content.child(status_chip(theme::primary(),label,true)),
            Self::Ready(selection,..) => content.child(format!("Factory serial verified at {}. You selected {}. Keep the Hub idle during backup.",selection.ip(),selection.model()))
                .child(primary_button("lan-copy","Back up settings",true,cx,|this,_,cx|this.lan_action(None,cx))),
            Self::Saved(receipt) => {
                let path = receipt.path().to_owned();
                content.child("Backup and SHA-256 checksum verified. Keep these files private.")
                    .child(wrapped_path(&path))
                    .child(secondary_button("lan-show",reveal_label(),cx,move|_,_,cx|cx.reveal_path(&path)))
            }
            Self::Failed(stop) => content.child(problem_card(stop.title.clone(),stop.detail.clone())),
        };
        let back = div().flex().when(!self.busy(), |row| {
            row.child(secondary_button(
                "lan-back",
                "Back to start",
                cx,
                |this, _, cx| {
                    this.lan_backup = None;
                    cx.notify();
                },
            ))
        });
        step_layout(narrow,hub_illustration(if self.busy(){HubLook::Searching}else{HubLook::Idle}),
            "Back up Logitech settings over LAN",
            "Use a stock Hub on this network that already trusts this computer’s owner key. Setup requires a trusted SSH host record. This backup leaves firmware unchanged.",
            content,back).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[test]
    fn simulated_backup_never_grants_install_approval() {
        for model in ["standard", "pro-2400"] {
            let mut app = TestAppContext::single();
            let win = app.add_window(|w, cx| Setup::with_backend(Backend::Simulated, w, cx));
            win.update(&mut app, |this, w, cx| {
                this.open_on("lan-backup", w, cx);
                this.lan_action(Some(model), cx);
                assert!(!this.looks_on_usb());
            })
            .unwrap();
            app.run_until_parked();
            win.update(&mut app, |this, _, cx| {
                assert!(matches!(this.lan_backup, Some(Page::Ready(_, None))));
                this.lan_action(None, cx);
            })
            .unwrap();
            app.run_until_parked();
            win.update(&mut app, |this, _, _| {
                let Some(Page::Saved(receipt)) = &this.lan_backup else {
                    panic!("missing receipt")
                };
                receipt.verify(fixture::unit()).unwrap();
                assert!(this.backup_approval.is_none());
                assert!(!this.install.running);
            })
            .unwrap();
        }
    }
}
