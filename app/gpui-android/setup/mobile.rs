//! Android landing page. Setup jobs continue through the shared desktop state machine.
use super::*;
use hng_android_platform::{Switch, interact, owner, usb};

#[derive(Default)]
pub(super) struct State {
    runtime: Option<Result<usize, &'static str>>,
    key: bool,
    busy: bool,
    notice: Option<String>,
}

impl State {
    pub(super) fn load(cx: &mut Context<Setup>) -> Self {
        cx.spawn(async move |view, cx| {
            let (runtime, key) = cx
                .background_spawn(async {
                    let runtime = owner::stage_runtime().and_then(|count| {
                        install::verify_update_bundle()
                            .map_err(|_| "Hub files failed verification. Reinstall Harmony-NG.")?;
                        Ok(count)
                    });
                    (runtime, install::has_owner_key())
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                this.mobile.runtime = Some(runtime);
                this.mobile.key = key;
                cx.notify();
            });
        })
        .detach();
        Self::default()
    }
}

impl Setup {
    pub(super) fn mobile_home(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lab = self.backend == Backend::Simulated;
        let state = &self.mobile;
        let mut content = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(flows::action_row(
                "manage",
                "Manage a Hub",
                "Connect over Wi-Fi for accounts, Matter, plugins and remotes.",
                cx,
                |this, _, cx| {
                    this.managing = true;
                    cx.notify();
                },
            ))
            .child(self.usb_card(cx));
        if matches!(
            self.detection,
            Detection::Problem {
                title: "USB permission needed",
                ..
            }
        ) {
            content = content.child(primary_button(
                "usb-request",
                "Allow USB",
                true,
                cx,
                |_, _, cx| {
                    cx.background_spawn(async { usb::request_permission() })
                        .detach();
                },
            ));
        }
        if !lab && !state.key {
            content = content.child(flows::action_row("owner", "Use an existing owner key",
                "For backup and upgrades, choose the Ed25519 key already authorized on your Hub. Android Keystore protects it on this device.", cx,
                |this, _, cx| this.import_key(cx)));
        }
        if let Some(notice) = &state.notice {
            content = content.child(
                div()
                    .text_color(theme::text_variant())
                    .child(notice.clone()),
            );
        }
        let runtime = match &state.runtime {
            Some(Ok(count)) => format!(
                "Hub {} · {count} files verified",
                install::preview_version()
            ),
            Some(Err(error)) => error.to_string(),
            None => "Checking bundled Hub files…".into(),
        };
        content = content.child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(primary_button(
                    "upgrade",
                    "Upgrade Harmony-NG",
                    !state.busy && (lab || state.key) && matches!(state.runtime, Some(Ok(_))),
                    cx,
                    |this, window, cx| this.begin(Flow::Update, window, cx),
                ))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme::text_variant())
                        .child(runtime),
                ),
        );
        step_layout(
            true,
            div(),
            if lab {
                "Setup rehearsal"
            } else {
                "Set up your Hub"
            },
            if lab {
                "Simulated Hubs only. No physical settings will change."
            } else {
                "Manage an existing Hub over Wi-Fi or connect a Logitech Hub to copy its settings."
            },
            content,
            secondary_button("companion", "Back to Companion", cx, |this, _, cx| {
                if !this.mobile.busy {
                    cx.emit(Switch);
                }
            }),
        )
    }

    fn import_key(&mut self, cx: &mut Context<Self>) {
        if self.mobile.busy || self.mobile.key || self.backend != Backend::Usb {
            return;
        }
        self.mobile.busy = true;
        self.mobile.notice =
            Some("Choose your private key in Android Files. The original stays in place.".into());
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = match interact("file:16384", "Owner key", &[]).await {
                Some(bytes) => Some(
                    cx.background_spawn(async move { owner::import_key(&bytes) })
                        .await,
                ),
                None => None,
            };
            let _ = view.update(cx, |this, cx| {
                this.mobile.busy = false;
                this.mobile.notice = result.map(|result| match result {
                    Ok(message) => {
                        this.mobile.key = true;
                        message
                    }
                    Err(message) => message.to_owned(),
                });
                cx.notify();
            });
        })
        .detach();
    }
}
