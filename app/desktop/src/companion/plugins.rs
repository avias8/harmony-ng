//! On-demand catalog and Matter commissioning. Every change is a single
//! confirmed POST bracketed by fresh inventory and administrator checks.
use super::*;
use hng_core::hub::plugins::{self as p, api as calls, matter, text, Entry, OnHub};
use ui::{
    button, card, icon_button, icon_tile, line, numbered, page_bar, segment, segments, small,
    stack, title, Style,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Install,
    Activate(p::BundledAction),
    Restart,
    Remove,
}
impl Change {
    fn label(self) -> &'static str {
        match self {
            Self::Install => "Install or update",
            Self::Activate(_) => "Enable plugin",
            Self::Restart => "Reopen pairing",
            Self::Remove => "Remove plugin",
        }
    }
}
use equipment::Catalog;

trait Options {
    fn choices(&self, e: &Entry) -> Vec<Change>;
}
impl Options for Catalog {
    fn choices(&self, e: &Entry) -> Vec<Change> {
        let mut actions = vec![];
        if e.protected_apple_tv() || self.installed.update_pending(e.id()) {
            return actions;
        }
        if let Some(a) = self
            .installed
            .bundled_action(e.id())
            .filter(|_| e.id() == p::PS3_BD_REMOTE_ID)
        {
            actions.push(Change::Activate(a))
        } else if e.can_install()
            && !self.installed.advice(e).blocked
            && e.offer
                .as_ref()
                .is_some_and(|o| self.installed.check_space(o).is_ok())
        {
            actions.push(Change::Install)
        }
        if let Some(installed) = &e.installed {
            if e.id() == matter::MATTER_ID && installed.compatible && installed.enabled {
                actions.push(Change::Restart)
            }
            actions.push(Change::Remove)
        }
        actions
    }
}

impl Client {
    fn plugin_status(&self, unit: &str) -> api::Result<Value> {
        if !self.signed_in() {
            return Err(Error::Login);
        }
        let status = self.request("status", None)?;
        if !mapper::Source::admin_for(&status, unit) || status["auth_enabled"] == false {
            return Err(Error::Rejected);
        }
        Ok(status)
    }

    fn change_plugin(&self, unit: &str, change: Option<(Entry, Change)>) -> api::Result<Catalog> {
        let status = self.plugin_status(unit)?;
        let client = self.clone();
        let link = Link::live(move |call| client.equipment(call)).bound_to(Some(unit));
        let restart = matches!(change, Some((_, Change::Restart)));
        let installed_bridge = change.as_ref().is_some_and(|(e, a)| {
            e.id() == matter::MATTER_ID && *a == Change::Install && e.installed.is_none()
        });
        if let Some((row, action)) = change {
            let current = link.catalog().map_err(|_| Error::Invalid)?;
            if !current.entries.contains(&row) || !current.choices(&row).contains(&action) {
                return Err(Error::Validation(
                    "The plugin or available resources changed. Refresh before continuing.",
                ));
            }
            match action {
                Change::Install | Change::Remove if row.id() == matter::MATTER_ID => {
                    link.matter_package(&row, action == Change::Remove)
                }
                Change::Install | Change::Remove => link.plugins(&row, action == Change::Remove),
                Change::Activate(a) => link.activate(a),
                Change::Restart => link
                    .call(calls::restart(matter::MATTER_ID))
                    .and_then(|reply| {
                        calls::check_install_ack(&reply)
                            .map_err(|_| "Restart unconfirmed.".to_string())
                    }),
            }
            .map_err(|_| {
                Error::Validation("Check plugin dependencies and the current Hub state.")
            })?;
            self.plugin_status(unit)?;
        }
        let result = link.catalog_for(Some(&status));
        self.plugin_status(unit)?;
        let catalog = result.map_err(|_| Error::Invalid)?;
        if (restart || installed_bridge) && !catalog.installed.active(matter::MATTER_ID) {
            return Err(Error::Validation(
                "The bridge is not running yet. Refresh before pairing.",
            ));
        }
        Ok(catalog)
    }
}

pub(super) struct Plugins {
    catalog: Option<Catalog>,
    full: bool,
    busy: bool,
    confirm: Option<(Entry, Change)>,
    note: Option<String>,
    home: text::HomeApp,
    code: Entity<TextField>,
    reveal: bool,
    started: Option<Instant>,
}
impl Companion {
    pub(super) fn open_plugins(&mut self, full: bool, cx: &mut Context<Self>) {
        if !self.may_operate() {
            return;
        }
        let code =
            cx.new(|cx| TextField::new("Matter setup code", "Manual code or MT:…", cx).password());
        self.plugins = Some(Plugins {
            catalog: None,
            full,
            busy: false,
            confirm: None,
            note: None,
            home: text::HomeApp::Apple,
            code,
            reveal: false,
            started: None,
        });
        self.fetch_plugins(false, cx);
    }
    pub fn fetch_plugins(&mut self, apply: bool, cx: &mut Context<Self>) {
        let Some(page) = self.plugins.as_mut() else {
            return;
        };
        if page.busy {
            return;
        }
        let change = page.confirm.take().filter(|_| apply);
        if apply && change.is_none() {
            return;
        }
        let Some(hub) = self.hub.as_ref() else { return };
        if self.client.is_none() {
            let raw = serde_json::json!({"platform":"v4-time64","ipv6_available":true,"plugins":[{"id":matter::MATTER_ID,"name":"Matter","version":"0.4.0","enabled":true,"running":true,"manifest":{"official_source":true}}]});
            let installed = OnHub::inventory(&raw).unwrap();
            page.catalog = Some(Catalog {
                entries: p::release_library(vec![], &installed),
                installed,
                offline: false,
            });
            page.note = Some("Demo · Changes are disabled.".into());
            cx.notify();
            return;
        }
        let (Some(client), Some(unit)) = (self.client.clone(), hub.unit.clone()) else {
            page.note = Some("A verified Hub identity is required.".into());
            cx.notify();
            return;
        };
        if !hub.admin || !client.signed_in() || !self.online || hub.state.busy {
            page.note = Some(
                "Connect to an idle Hub with an administrator account. Enable sign-in in Setup if needed.".into(),
            );
            cx.notify();
            return;
        }
        let pairing = change
            .as_ref()
            .is_some_and(|(e, a)| e.id() == matter::MATTER_ID && *a != Change::Remove);
        page.busy = true;
        page.note = None;
        page.reveal = false;
        let session = self.session;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.change_plugin(&unit, change) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.session != session {
                    return;
                }
                let Some(page) = this.plugins.as_mut() else {
                    return;
                };
                page.busy = false;
                match result {
                    Ok(catalog) => {
                        if pairing && catalog.installed.active(matter::MATTER_ID) {
                            page.started = Some(Instant::now());
                            page.full = false
                        }
                        page.catalog = Some(catalog);
                        page.note = apply.then(|| "Change verified on the Hub.".into());
                    }
                    Err(e @ (Error::Login | Error::Account(_))) => {
                        this.failed(e, cx);
                        this.plugins = None;
                    }
                    Err(e) => {
                        page.catalog = None;
                        page.note = Some(if apply {
                            format!(
                                "Change unconfirmed. {} Refresh before taking another action.",
                                e.message()
                            )
                        } else {
                            e.message()
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn plugins_view(&self, page: &Plugins, cx: &mut Context<Self>) -> AnyElement {
        let back = icon_button(
            "plugins-close",
            "DirectionLeft",
            "Back",
            !page.busy,
            cx,
            |this, _, cx| this.close_plugins(cx),
        );
        let usage = page
            .catalog
            .as_ref()
            .filter(|_| !page.busy)
            .map(|c| {
                [
                    ("Storage", c.installed.storage_usage()),
                    ("RAM", c.installed.resources.memory_usage()),
                ]
                .into_iter()
                .filter(|(_, use_)| known(use_))
                .map(|(what, use_)| format!("{what} {use_}"))
                .collect::<Vec<_>>()
                .join("  ·  ")
            })
            .unwrap_or_default();
        let mut choice = segments();
        for (full, label) in [(true, "All plugins"), (false, "Matter")] {
            choice = choice.child(segment(
                format!("plugins-{full}"),
                label,
                page.full == full,
                !page.busy,
                cx,
                move |this, _, cx| {
                    if let Some(p) = this.plugins.as_mut() {
                        p.full = full;
                        p.confirm = None;
                        p.reveal = false;
                        cx.notify()
                    }
                },
            ));
        }
        let bar = page_bar(back, "Plugins", usage)
            .child(choice)
            .child(icon_button(
                "plugins-refresh",
                "refresh",
                "Refresh",
                !page.busy,
                cx,
                |this, _, cx| this.fetch_plugins(false, cx),
            ));
        let mut body = stack()
            .p(px(if self.width < 760. { 16. } else { 24. }))
            .gap_3()
            .w_full()
            .max_w(px(820.));
        if let Some(note) = &page.note {
            body = body.child(small(note.clone()))
        }
        if page.busy {
            body = body.child(small("Checking the Hub… Keep Companion open."))
        } else if let Some(c) = &page.catalog {
            if c.offline && !self.demo() {
                body = body.child(
                    line()
                        .flex_wrap()
                        .gap_2()
                        .child(small(
                            "The Hub could not read the official plugin catalog. Check its internet connection and try again. Showing installed plugins.",
                        ))
                        .child(button(
                            "plugins-retry-catalog",
                            "Try again",
                            Style::Normal,
                            !page.busy,
                            cx,
                            |this, _, cx| this.fetch_plugins(false, cx),
                        )),
                )
            }
            if let Some((e, a)) = &page.confirm {
                let warning = if *a == Change::Remove {
                    text::removal_warning(e.id())
                } else if *a == Change::Restart {
                    "Restart the bridge to reopen first-home pairing for 15 minutes. Existing connections may pause."
                } else {
                    "Plugins run with administrator privileges. Only install software you trust."
                };
                let mut review = card()
                    .child(title(format!("{} · {}", a.label(), e.name())))
                    .child(small(warning));
                if let Some(o) = e.offer.as_ref().filter(|_| *a == Change::Install) {
                    review =
                        review.child(small(format!("Version {} · {}", o.version, o.download_url)))
                }
                body = body.child(
                    review.child(
                        line()
                            .flex_wrap()
                            .gap_2()
                            .child(button(
                                "cancel",
                                "Cancel",
                                Style::Normal,
                                true,
                                cx,
                                |this, _, cx| {
                                    this.plugins.as_mut().unwrap().confirm = None;
                                    cx.notify()
                                },
                            ))
                            .child(button(
                                "confirm",
                                "Confirm",
                                Style::Accent,
                                self.online,
                                cx,
                                |this, _, cx| this.fetch_plugins(true, cx),
                            )),
                    ),
                );
            } else {
                for (i, e) in c
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| page.full || e.id() == matter::MATTER_ID)
                {
                    let advice = c.installed.advice(e);
                    let icon = if e.id() == matter::MATTER_ID {
                        "matter"
                    } else {
                        "plugin"
                    };
                    let mut line_two = text::row_line(e);
                    if let Some(kind) = e.kind() {
                        line_two = format!("{} · {line_two}", text::kind_label(kind));
                    }
                    let mut row = card()
                        .child(
                            line().gap_3().child(icon_tile(icon, 42.)).child(
                                stack()
                                    .flex_1()
                                    .child(
                                        title(e.name().to_owned())
                                            .text_size(px(16.))
                                            .line_height(px(22.)),
                                    )
                                    .child(small(line_two)),
                            ),
                        )
                        .child(small(e.description().to_owned()).text_color(theme::text()));
                    if let Some(why) = text::incompatible(e) {
                        row = row.child(small(why))
                    }
                    if advice.detail.split(" · ").any(known) {
                        let note = [advice.label, advice.detail.as_str()].map(str::trim);
                        let note: Vec<_> = note.into_iter().filter(|s| !s.is_empty()).collect();
                        row =
                            row.child(small(note.join(" · ").trim_start_matches(" · ").to_owned()))
                    }
                    let mut buttons = line().flex_wrap().gap_2();
                    for (j, action) in c.choices(e).into_iter().enumerate() {
                        let row = e.clone();
                        let label = if action == Change::Install {
                            text::install_button(e).unwrap_or("Install")
                        } else {
                            action.label()
                        };
                        buttons = buttons.child(button(
                            format!("plugin-{i}-{j}"),
                            label,
                            match action {
                                Change::Remove => Style::Danger,
                                Change::Install => Style::Accent,
                                _ => Style::Normal,
                            },
                            self.online && !self.demo(),
                            cx,
                            move |this, _, cx| {
                                this.plugins.as_mut().unwrap().confirm =
                                    Some((row.clone(), action));
                                cx.notify()
                            },
                        ));
                    }
                    body = body.child(row.child(buttons));
                }
                if !page.full && c.installed.active(matter::MATTER_ID) {
                    body = body.child(page.guide(cx))
                }
            }
        }
        stack()
            .size_full()
            .child(bar)
            .child(scroll::area(
                "plugins-scroll",
                div().flex_1().min_h_0(),
                body.mx_auto(),
            ))
            .into_any_element()
    }
}
/// Whether the Hub told this. A row of nothing but unknowns helps nobody.
fn known(value: impl AsRef<str>) -> bool {
    let value = value.as_ref().trim().to_lowercase();
    !value.is_empty() && !value.ends_with("unknown")
}

#[test]
fn rows_of_unknowns_are_left_out() {
    assert!(known("12 MB of 32 MB"));
    assert!(!known("Unknown") && !known("RAM unknown") && !known(""));
}

impl Plugins {
    pub fn idle(&self) -> bool {
        !self.busy
    }
    fn guide(&self, cx: &mut Context<Companion>) -> Div {
        let mut guide = card().child(title("Pair your first home"));
        if let Some(start) = self.started {
            let left = 900u64.saturating_sub(start.elapsed().as_secs());
            guide = guide.child(small(format!(
                "Estimated pairing time remaining · {} min",
                left.div_ceil(60)
            )));
        }
        guide=guide.child(small("The bridge accepts its first home for 15 minutes after starting. Choose Reopen pairing if needed. For another home, use sharing in the paired home app."))
            .child(small("Use the code from Setup → Matter or the bridge log. Companion displays it locally and clears it when you leave."));
        let mut choices = segments();
        for app in [text::HomeApp::Apple, text::HomeApp::Google] {
            choices = choices.child(segment(
                app.name(),
                app.name(),
                self.home == app,
                true,
                cx,
                move |this, _, cx| {
                    this.plugins.as_mut().unwrap().home = app;
                    cx.notify()
                },
            ));
        }
        guide = guide.child(line().child(choices)).child(
            line()
                .gap_2()
                .child(div().flex_1().min_w_0().child(self.code.clone()))
                .child(button(
                    "show-code",
                    if self.reveal {
                        "Hide code"
                    } else {
                        "Show code"
                    },
                    Style::Normal,
                    true,
                    cx,
                    |this, _, cx| {
                        let p = this.plugins.as_mut().unwrap();
                        p.reveal = !p.reveal;
                        cx.notify()
                    },
                )),
        );
        if self.reveal {
            let raw = self.code.read(cx).text().trim();
            if let Some(manual) = matter::manual_code(raw) {
                guide = guide.child(title(manual))
            } else if let Some(qr) = pairing_qr(raw) {
                guide = guide.child(qr_code(&qr))
            } else {
                guide = guide.child(small(
                    "Enter the 11-digit manual code or the complete MT: pairing text.",
                ))
            }
        }
        for (i, step) in text::home_steps(self.home, text::Device::Computer)
            .into_iter()
            .enumerate()
        {
            guide = guide.child(numbered(i, step));
        }
        guide
    }
}

fn pairing_qr(raw: &str) -> Option<matter::Qr> {
    let payload = raw.strip_prefix("MT:")?;
    if !(19..=253).contains(&payload.len())
        || !payload
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
    {
        return None;
    }
    matter::qr(raw)
}

fn qr_code(qr: &matter::Qr) -> impl IntoElement {
    let module = (220.0 / (qr.size + 8) as f32).floor();
    let mut code = div()
        .flex_none()
        .flex()
        .flex_col()
        .p(px(module * 4.0))
        .rounded(px(8.0))
        .bg(gpui::rgb(0xffffff));
    for y in 0..qr.size {
        let mut row = div().flex().h(px(module));
        let mut x = 0;
        while x < qr.size {
            let dark = qr.is_dark(x, y);
            let start = x;
            while x < qr.size && qr.is_dark(x, y) == dark {
                x += 1;
            }
            let run = div().h_full().w(px(module * (x - start) as f32));
            row = row.child(if dark {
                run.bg(gpui::rgb(0x000000))
            } else {
                run
            });
        }
        code = code.child(row);
    }
    code
}
#[cfg(test)]
mod tests {
    use super::*;
    use api::tests::plugin_fixture;
    const STATUS: &str = r#"{"hub_id":"desk","role":"admin"}"#;
    const EMPTY: &str = r#"{"platform":"v4-time64","ipv6_available":true,"plugins":[]}"#;
    const BRIDGE: &str = r#"{"platform":"v4-time64","ipv6_available":true,"plugins":[{"id":"harmony-matter","name":"Matter","version":"0.4.0","enabled":true,"running":true,"manifest":{"official_source":true}}]}"#;
    const MARKET: &str = r#"{"marketplace":[{"id":"harmony-matter","name":"Matter bridge","version":"0.4.0","compatible":true,"verified":true,"repository":"https://raw.githubusercontent.com/Harmony-NG/harmony-ng-plugins/main/repository.json","homepage":"https://github.com/Harmony-NG/harmony-ng-plugins/tree/main/harmony-matter","download_url":"https://github.com/Harmony-NG/harmony-ng-plugins/releases/download/harmony-matter-v0.4.0/harmony-matter-plugin-v4-time64.tar.gz","sha256":"436d211fd83ba9356d7e6455c0b2297ab2ac24d3b4039495dfb6b4c4f2d987a4"}]}"#;
    const MARKET_INCOMPAT: &str = r#"{"marketplace":[{"id":"harmony-matter","name":"Matter bridge","version":"0.4.0","compatible":false,"incompatible_reason":"Needs IPv6","verified":true,"repository":"https://raw.githubusercontent.com/Harmony-NG/harmony-ng-plugins/main/repository.json","homepage":"https://github.com/Harmony-NG/harmony-ng-plugins/tree/main/harmony-matter","download_url":"https://github.com/Harmony-NG/harmony-ng-plugins/releases/download/harmony-matter-v0.4.0/harmony-matter-plugin-v4-time64.tar.gz","sha256":"436d211fd83ba9356d7e6455c0b2297ab2ac24d3b4039495dfb6b4c4f2d987a4"}]}"#;
    const ACK: &str = r#"{"ok":true}"#;

    fn entry(raw: &str) -> Entry {
        let hub = OnHub::inventory(&serde_json::from_str(raw).unwrap()).unwrap();
        let market = p::api::read_marketplace(200, MARKET.as_bytes()).unwrap();
        p::release_library(market, &hub)
            .into_iter()
            .find(|e| e.id() == matter::MATTER_ID)
            .unwrap()
    }

    #[test]
    fn matter_install_is_pinned_and_read_back_without_retry() {
        for (reply, installed, ok) in [
            (ACK, BRIDGE, true),
            (ACK, EMPTY, false),
            ("{", EMPTY, false),
        ] {
            let mut responses = vec![STATUS, EMPTY, MARKET, EMPTY, MARKET, STATUS, reply];
            if reply == ACK {
                responses.push(installed);
            }
            if ok {
                responses.extend([STATUS, BRIDGE, MARKET, STATUS]);
            }
            let (client, worker) = plugin_fixture(responses);
            let result = client.change_plugin("desk", Some((entry(EMPTY), Change::Install)));
            assert_eq!(result.is_ok(), ok, "{:?}", result.err());
            let requests = worker.join().unwrap();
            let posts: Vec<_> = requests
                .iter()
                .filter(|(r, _)| r.starts_with("POST "))
                .collect();
            assert_eq!(posts.len(), 1);
            assert!(posts[0].0.starts_with("POST /api/plugins/install ") && posts[0].1);
        }
    }

    #[test]
    fn matter_rechecks_admin_identity_and_ipv6_before_post() {
        for last in [
            r#"{"hub_id":"changed","role":"admin"}"#,
            r#"{"hub_id":"desk","role":"user"}"#,
            r#"{"hub_id":"desk","role":"admin","auth_enabled":false}"#,
        ] {
            let (client, worker) =
                plugin_fixture(vec![STATUS, EMPTY, MARKET, EMPTY, MARKET, last]);
            assert!(client
                .change_plugin("desk", Some((entry(EMPTY), Change::Install)))
                .is_err());
            assert!(worker
                .join()
                .unwrap()
                .iter()
                .all(|(r, _)| r.starts_with("GET ")));
        }
        let (client, worker) = plugin_fixture(vec![
            STATUS,
            r#"{"platform":"v4-time64","plugins":[]}"#,
            MARKET_INCOMPAT,
        ]);
        assert!(client
            .change_plugin("desk", Some((entry(EMPTY), Change::Install)))
            .is_err());
        assert_eq!(worker.join().unwrap().len(), 3);
    }

    #[test]
    fn reopening_pairing_requires_a_running_bridge_after_restart() {
        for after in [BRIDGE, EMPTY] {
            let (client, worker) = plugin_fixture(vec![
                STATUS, BRIDGE, MARKET, STATUS, ACK, STATUS, after, MARKET, STATUS,
            ]);
            let result = client.change_plugin("desk", Some((entry(BRIDGE), Change::Restart)));
            assert_eq!(result.is_ok(), after == BRIDGE);
            assert_eq!(
                worker
                    .join()
                    .unwrap()
                    .iter()
                    .filter(|(r, _)| r.starts_with("POST /api/plugins/action "))
                    .count(),
                1
            );
        }
        assert!(pairing_qr("MT:Y.K9042C00KA0648G00").is_some());
        assert!(pairing_qr("MT:A*B").is_none());
        assert!(pairing_qr("3497-011-2332").is_none());
    }
}
