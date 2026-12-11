//! The app's one view: Connect, Sign in and Remote screens, as in the Tauri app.

use std::time::Duration;

use gpui::{
    AnyElement, ClickEvent, Context, Entity, Focusable, FontWeight, Hsla, SharedString,
    Subscription, Task, TextContentType, Window, div, prelude::*, px,
};

use crate::discovery::{self, DiscoveredHub};
use crate::hub::{
    self, Activity, CurrentActivity, Device, Hub, HubError, StoredLogin, activity_devices,
    sorted_activities,
};
use crate::store;
use crate::text_input::{CompanionFilled, Submitted, TextInput};
use crate::theme;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Loading,
    Connect,
    SignIn,
    Remote,
}

pub struct HngApp {
    screen: Screen,
    hub: Option<Hub>,
    hub_name: SharedString,
    login: Option<StoredLogin>,

    // Connect
    found: Vec<DiscoveredHub>,
    searching: bool,
    search_error: Option<String>,
    address: Entity<TextInput>,
    connect_error: Option<String>,

    // Sign in
    username: Entity<TextInput>,
    password: Entity<TextInput>,
    signing_in: bool,
    sign_in_error: Option<String>,

    // Remote
    activities: Vec<Activity>,
    devices: Vec<Device>,
    current: CurrentActivity,
    loaded: bool,
    remote_error: Option<String>,
    pending: Option<String>,
    menu_open: bool,

    poll: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl HngApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let address = cx
            .new(|cx| TextInput::new("10.0.0.245 or hub.local", TextContentType::Unspecified, cx));
        let username = cx.new(|cx| {
            TextInput::new("User name", TextContentType::Username, cx)
                .with_companion(TextContentType::Password)
        });
        let password = cx.new(|cx| TextInput::new("Password", TextContentType::Password, cx));
        let subscriptions = vec![
            cx.subscribe_in(&address, window, |this, _, _: &Submitted, _, cx| {
                this.connect_typed(cx)
            }),
            cx.subscribe_in(&username, window, |this, _, _: &Submitted, window, cx| {
                let handle = this.password.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }),
            // A saved login picked from the user name field brings its password along.
            cx.subscribe_in(
                &username,
                window,
                |this, _, filled: &CompanionFilled, _, cx| {
                    this.password
                        .update(cx, |password, cx| password.set_text(&filled.0, cx));
                },
            ),
            cx.subscribe_in(&password, window, |this, _, _: &Submitted, _, cx| {
                this.sign_in(cx)
            }),
        ];
        let mut app = HngApp {
            screen: Screen::Loading,
            hub: None,
            hub_name: "".into(),
            login: None,
            found: Vec::new(),
            searching: false,
            search_error: None,
            address,
            connect_error: None,
            username,
            password,
            signing_in: false,
            sign_in_error: None,
            activities: Vec::new(),
            devices: Vec::new(),
            current: CurrentActivity::default(),
            loaded: false,
            remote_error: None,
            pending: None,
            menu_open: false,
            poll: None,
            _subscriptions: subscriptions,
        };
        match store::saved_hub() {
            Some(origin) => app.open_hub(origin, None, cx),
            None => app.show_connect(cx),
        }
        app
    }

    // ---- Connect --------------------------------------------------------------------------------

    fn show_connect(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::Connect;
        self.poll = None;
        self.search(cx);
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        if self.searching {
            return;
        }
        self.searching = true;
        self.search_error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { discovery::discover(Duration::from_secs(3)) })
                .await;
            this.update(cx, |this, cx| {
                this.searching = false;
                match result {
                    Ok(hubs) => this.found = hubs,
                    Err(e) => this.search_error = Some(e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn connect_typed(&mut self, cx: &mut Context<Self>) {
        let typed = self.address.read(cx).text();
        match hub::normalize_origin(&typed) {
            Some(origin) => self.open_hub(origin, None, cx),
            None => {
                self.connect_error = Some("Type the Hub's address, like 10.0.0.245".into());
                cx.notify();
            }
        }
    }

    /// Opens a Hub: uses its saved token, and asks the Hub whether that is enough.
    fn open_hub(&mut self, origin: String, name: Option<String>, cx: &mut Context<Self>) {
        let login = store::load_login(&origin);
        let hub = Hub::new(&origin, login.as_ref().map(|l| l.token.clone()));
        self.hub_name = name
            .unwrap_or_else(|| origin.trim_start_matches("http://").to_string())
            .into();
        self.login = login;
        self.hub = Some(hub.clone());
        self.screen = Screen::Loading;
        self.connect_error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let me = cx.background_spawn(async move { hub.me() }).await;
            this.update(cx, |this, cx| {
                match me {
                    Ok(me) if !me.auth_enabled || me.authenticated => {
                        store::save_hub(Some(&origin));
                        this.show_remote(cx);
                    }
                    Ok(_) | Err(HubError::Unauthorized) => {
                        store::save_hub(Some(&origin));
                        this.show_sign_in(cx);
                    }
                    Err(e) => {
                        this.connect_error = Some(format!("{e} at {origin}"));
                        this.show_connect(cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn choose_another_hub(&mut self, cx: &mut Context<Self>) {
        store::save_hub(None);
        self.hub = None;
        self.hub_name = "".into();
        self.login = None;
        self.menu_open = false;
        self.loaded = false;
        self.show_connect(cx);
    }

    // ---- Sign in --------------------------------------------------------------------------------

    fn show_sign_in(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::SignIn;
        self.poll = None;
        self.sign_in_error = None;
        self.password.update(cx, |p, cx| p.set_text("", cx));
        cx.notify();
    }

    fn sign_in(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        if self.signing_in {
            return;
        }
        let username = self.username.read(cx).text().trim().to_string();
        let password = self.password.read(cx).text();
        if username.is_empty() || password.is_empty() {
            self.sign_in_error = Some("Type your user name and password.".into());
            cx.notify();
            return;
        }
        self.signing_in = true;
        self.sign_in_error = None;
        cx.notify();
        let name = hub::token_name(&store::device_name(), &store::today());
        let previous = self.login.clone();
        cx.spawn(async move |this, cx| {
            let attempt = hub.clone();
            let result = cx
                .background_spawn(async move { attempt.sign_in(&username, &password, &name) })
                .await;
            this.update(cx, |this, cx| {
                this.signing_in = false;
                match result {
                    Ok(login) => {
                        if let Some(login) = &login
                            && let Err(e) = store::save_login(&hub.origin, login)
                        {
                            log::warn!("could not keep the token: {e}");
                        }
                        // A token from an earlier sign-in on this Hub is no longer needed.
                        if let Some(old) = previous {
                            let h = hub.clone();
                            cx.background_spawn(async move { h.revoke(&old) }).detach();
                        }
                        this.hub = Some(hub.with_token(login.as_ref().map(|l| l.token.clone())));
                        this.login = login;
                        this.password.update(cx, |p, cx| p.set_text("", cx));
                        this.show_remote(cx);
                    }
                    Err(HubError::Unauthorized) => {
                        this.sign_in_error = Some("Wrong user name or password.".into())
                    }
                    Err(e) => this.sign_in_error = Some(e.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.menu_open = false;
        if let (Some(hub), Some(login)) = (self.hub.clone(), self.login.take()) {
            store::forget_login(&hub.origin);
            cx.background_spawn(async move { hub.revoke(&login) })
                .detach();
            self.hub = self.hub.as_ref().map(|h| h.with_token(None));
        }
        self.loaded = false;
        self.show_sign_in(cx);
    }

    // ---- Remote ---------------------------------------------------------------------------------

    fn show_remote(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::Remote;
        self.remote_error = None;
        let Some(hub) = self.hub.clone() else { return };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    Ok::<_, HubError>((hub.activities()?, hub.devices()?, hub.current()?))
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok((list, devices, current)) => {
                        this.activities = sorted_activities(list.activities);
                        this.devices = devices;
                        this.current = current;
                        this.loaded = true;
                    }
                    Err(HubError::Unauthorized) => this.show_sign_in(cx),
                    Err(e) => this.remote_error = Some(e.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        self.start_polling(cx);
    }

    /// Follows the Hub's activity state every 1.5 s while the Remote screen shows. (The Tauri app
    /// uses the WebSocket; polling keeps this experiment small.)
    fn start_polling(&mut self, cx: &mut Context<Self>) {
        self.poll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(1500))
                    .await;
                let Ok(Some(hub)) = this.update(cx, |this, _| this.hub.clone()) else {
                    return;
                };
                let current = cx.background_spawn(async move { hub.current() }).await;
                let alive = this.update(cx, |this, cx| {
                    if let Ok(current) = current
                        && current != this.current
                    {
                        if current.state != 1 && current.state != 3 {
                            this.pending = None;
                        }
                        this.current = current;
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        }));
    }

    fn start_activity(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.pending = Some(id.clone());
        self.remote_error = None;
        cx.notify();
        self.run(cx, "Couldn't start the activity", move || hub.start(&id));
    }

    fn power_off(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.pending = Some("-1".into());
        self.remote_error = None;
        cx.notify();
        self.run(cx, "Couldn't turn off", move || hub.power_off());
    }

    fn send(&mut self, device: String, command: String, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.run(cx, "Couldn't send the command", move || {
            hub.send(&device, &command)
        });
    }

    fn run(
        &mut self,
        cx: &mut Context<Self>,
        what: &'static str,
        call: impl FnOnce() -> Result<(), HubError> + Send + 'static,
    ) {
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { call() }).await;
            if let Err(e) = result {
                this.update(cx, |this, cx| {
                    this.pending = None;
                    if e == HubError::Unauthorized {
                        this.show_sign_in(cx);
                    } else {
                        this.remote_error = Some(format!("{what}: {e}"));
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    // ---- Views ----------------------------------------------------------------------------------

    fn connect_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div().flex().flex_col().gap_2();
        for (i, h) in self.found.clone().into_iter().enumerate() {
            let detail = format!(
                "{}{}",
                h.origin.trim_start_matches("http://"),
                h.version
                    .as_deref()
                    .map(|v| format!(" · {v}"))
                    .unwrap_or_default()
            );
            list = list.child(
                div()
                    .id(("hub", i))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .p_4()
                    .rounded_xl()
                    .bg(theme::card())
                    .active(|s| s.bg(theme::key_raised()))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(h.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(theme::muted())
                            .child(detail),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.open_hub(h.origin.clone(), Some(h.name.clone()), cx)
                    })),
            );
        }
        let status: SharedString = if self.searching {
            "Looking for Hubs on this network…".into()
        } else if let Some(e) = &self.search_error {
            format!("Search failed: {e}").into()
        } else if self.found.is_empty() {
            "No Hub found on this network.".into()
        } else {
            "".into()
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(title("Connect to a Hub"))
            .child(list)
            .when(!status.is_empty(), |d| {
                d.child(
                    div()
                        .text_color(theme::muted())
                        .text_size(px(15.))
                        .child(status),
                )
            })
            .child(
                button("search", "Search again", theme::key(), theme::text())
                    .when(self.searching, |b| b.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.search(cx))),
            )
            .child(section_label("Or type its address"))
            .child(self.address.clone())
            .when_some(self.connect_error.clone(), |d, e| d.child(error_text(e)))
            .child(
                button("connect", "Connect", theme::accent(), theme::on_accent())
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.connect_typed(cx))),
            )
            .into_any_element()
    }

    fn sign_in_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(title("Sign in"))
            .child(
                div()
                    .text_color(theme::muted())
                    .text_size(px(15.))
                    .child(format!(
                        "{} asks for a user name and password.",
                        self.hub_name
                    )),
            )
            .child(self.username.clone())
            .child(self.password.clone())
            .when_some(self.sign_in_error.clone(), |d, e| d.child(error_text(e)))
            .child(
                button(
                    "sign-in",
                    if self.signing_in {
                        "Signing in…"
                    } else {
                        "Sign in"
                    },
                    theme::accent(),
                    theme::on_accent(),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.sign_in(cx))),
            )
            .child(
                button(
                    "other-hub",
                    "Choose another Hub",
                    theme::key(),
                    theme::text(),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose_another_hub(cx))),
            )
            .into_any_element()
    }

    fn remote_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let running = self.current.running_id().map(str::to_string);
        let state = self.current.state;
        let mut col = div().flex().flex_col().gap_3();

        if !self.loaded {
            col = col.child(div().text_color(theme::muted()).child("Loading…"));
        }
        if let Some(e) = self.remote_error.clone() {
            col = col.child(error_text(e));
        }

        col = col.child(section_label("Activities"));
        for (i, a) in self.activities.clone().into_iter().enumerate() {
            let is_running = running.as_deref() == Some(a.id.as_str());
            let is_pending = self.pending.as_deref() == Some(a.id.as_str());
            let label: Option<(&str, Hsla)> = if is_running {
                match state {
                    1 => Some(("Starting…", theme::accent())),
                    3 => Some(("Stopping…", theme::muted())),
                    _ => Some(("Running", theme::live())),
                }
            } else if is_pending {
                Some(("Starting…", theme::accent()))
            } else {
                None
            };
            let id = a.id.clone();
            col = col.child(
                div()
                    .id(("activity", i))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .py_3p5()
                    .rounded_xl()
                    .bg(if is_running {
                        theme::running()
                    } else {
                        theme::card()
                    })
                    .border_1()
                    .border_color(if is_running {
                        theme::accent()
                    } else {
                        theme::card()
                    })
                    .active(|s| s.bg(theme::key_raised()))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(a.name.clone()),
                    )
                    .when_some(label, |d, (text, color)| {
                        d.child(div().text_size(px(14.)).text_color(color).child(text))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.start_activity(id.clone(), cx)
                    })),
            );
        }
        if self.loaded && self.activities.is_empty() {
            col = col.child(
                div()
                    .text_color(theme::muted())
                    .child("This Hub has no activities yet."),
            );
        }

        if running.is_some() || self.pending.as_deref() == Some("-1") {
            col = col.child(
                button(
                    "power-off",
                    if self.pending.as_deref() == Some("-1") || state == 3 {
                        "Turning off…"
                    } else {
                        "Turn off"
                    },
                    theme::power(),
                    theme::on_power(),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.power_off(cx))),
            );
        }

        if let Some(activity) = running
            .as_deref()
            .and_then(|id| self.activities.iter().find(|a| a.id == id))
        {
            for (di, device) in activity_devices(activity, &self.devices)
                .into_iter()
                .enumerate()
            {
                col = col.child(section_label(&device.name));
                let names = device.command_names();
                if names.is_empty() {
                    col = col.child(div().text_color(theme::muted()).child("No commands"));
                    continue;
                }
                let mut keys = div().flex().flex_wrap().gap_2();
                for (ci, name) in names.into_iter().enumerate() {
                    let device_id = device.id.clone();
                    let command = name.clone();
                    keys = keys.child(
                        div()
                            .id(SharedString::from(format!("cmd-{di}-{ci}")))
                            .px_3()
                            .py_2p5()
                            .min_w(px(64.))
                            .flex()
                            .justify_center()
                            .rounded_lg()
                            .bg(theme::key())
                            .text_size(px(15.))
                            .active(|s| {
                                s.bg(theme::accent_container())
                                    .text_color(theme::on_accent_container())
                            })
                            .child(name)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.send(device_id.clone(), command.clone(), cx)
                            })),
                    );
                }
                col = col.child(keys);
            }
        }
        col.into_any_element()
    }

    fn header(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let show_menu = self.screen == Screen::Remote;
        div()
            .flex()
            .items_center()
            .justify_between()
            .px_4()
            .py_3()
            .bg(theme::nav())
            .border_b_1()
            .border_color(theme::border())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme::muted())
                            .child("Harmony-NG"),
                    )
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if self.hub_name.is_empty() {
                                SharedString::from("No Hub")
                            } else {
                                self.hub_name.clone()
                            }),
                    ),
            )
            .when(show_menu, |d| {
                d.child(
                    div()
                        .id("menu")
                        .px_3()
                        .py_1p5()
                        .rounded_lg()
                        .bg(theme::key())
                        .active(|s| s.bg(theme::key_raised()))
                        .child("Account")
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.menu_open = !this.menu_open;
                            cx.notify();
                        })),
                )
            })
    }

    fn menu(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let who: SharedString = match &self.login {
            Some(l) => format!("Signed in as {}", l.username).into(),
            None => "This Hub needs no sign-in".into(),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .bg(theme::card())
            .border_b_1()
            .border_color(theme::border())
            .child(
                div()
                    .text_color(theme::muted())
                    .text_size(px(14.))
                    .child(who),
            )
            .when(self.login.is_some(), |d| {
                d.child(
                    button("sign-out", "Sign out", theme::key(), theme::text())
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.sign_out(cx))),
                )
            })
            .child(
                button(
                    "switch-hub",
                    "Choose another Hub",
                    theme::key(),
                    theme::text(),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choose_another_hub(cx))),
            )
            .into_any_element()
    }
}

impl Render for HngApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let insets = window.insets();
        let top = insets.safe_area.top;
        // The keyboard covers the bottom: keep the fields above it.
        let bottom = insets.safe_area.bottom.max(insets.ime.bottom);

        let body = match self.screen {
            Screen::Loading => div()
                .text_color(theme::muted())
                .child("Connecting…")
                .into_any_element(),
            Screen::Connect => self.connect_view(cx),
            Screen::SignIn => self.sign_in_view(cx),
            Screen::Remote => self.remote_view(cx),
        };
        let menu = (self.menu_open && self.screen == Screen::Remote).then(|| self.menu(cx));

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::canvas())
            .text_color(theme::text())
            .text_size(px(16.))
            .pt(top)
            .child(self.header(cx))
            .children(menu)
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(div().p_4().pb(bottom + px(16.)).child(body)),
            )
    }
}

fn title(text: &str) -> impl IntoElement {
    div()
        .text_size(px(26.))
        .font_weight(FontWeight::BOLD)
        .child(text.to_string())
}

fn section_label(text: &str) -> impl IntoElement {
    div()
        .pt_2()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::muted())
        .child(text.to_uppercase())
}

fn error_text(text: String) -> impl IntoElement {
    div()
        .text_size(px(15.))
        .text_color(theme::error())
        .child(text)
}

fn button(id: &'static str, label: &str, bg: Hsla, fg: Hsla) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .justify_center()
        .px_4()
        .py_3()
        .rounded_xl()
        .bg(bg)
        .text_color(fg)
        .text_size(px(17.))
        .font_weight(FontWeight::MEDIUM)
        .active(|s| s.opacity(0.7))
        .child(label.to_string())
}
