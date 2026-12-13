//! A device a plugin controls, set up with no web UI (`hng_core::hub::plugins::pair`): its
//! settings, its pairing (a code the device shows, an accept on the device, or the Hub
//! listening), then the Hub device. Opened after installing a plugin that defines a device, and
//! from its row in the library.

use hng_core::hub::plugins::pair::{self, Answer, ConfigField, DeviceDefinition, Next, PairSpec};
use hng_core::hub::plugins::text::Message;
use hng_core::hub::plugins::{self, PluginError, Session};
use serde_json::{Map, Value};

use super::*;
use crate::flows::{FINISHED, WORK};
use crate::install::Stop;
use crate::plugins::{row_button, sim, stop, stop_for};

/// How the pairing stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairState {
    Idle,
    Starting,
    EnterCode,
    SendingCode,
    /// A `confirm` or `listen` pairing, checked every second.
    Waiting,
    Paired,
    Failed(Message),
}

pub struct DeviceSetup {
    pub id: String,
    pub definition: DeviceDefinition,
    pub spec: Option<PairSpec>,
    pub name: Entity<TextField>,
    pub fields: Vec<(ConfigField, Entity<TextField>)>,
    pub code: Entity<TextField>,
    apple_target: Option<pair::AppleTvTarget>,
    /// The settings that are not essential, shown.
    pub more: bool,
    pub pairing: PairState,
    pub saving: bool,
    pub problem: Option<Stop>,
    /// The name it was added with.
    pub added: Option<String>,
}

impl DeviceSetup {
    fn text_of(&self, key: &str, cx: &App) -> String {
        self.fields
            .iter()
            .find(|(f, _)| f.key == key)
            .map(|(_, e)| e.read(cx).text().trim().to_owned())
            .unwrap_or_default()
    }

    fn host(&self, cx: &App) -> String {
        self.definition
            .host_field()
            .map(|f| self.text_of(&f.key, cx))
            .unwrap_or_default()
    }

    fn apple_target(&self, cx: &App) -> Result<pair::AppleTvTarget, &'static str> {
        pair::AppleTvTarget::parse(&self.host(cx), &self.text_of("port", cx))
    }

    fn busy(&self) -> bool {
        self.saving
            || matches!(
                self.pairing,
                PairState::Starting | PairState::SendingCode | PairState::Waiting
            )
    }
}

/// One pairing call, on the simulated Hub or the real one.
fn pair_call(
    backend: Backend,
    session: &Session,
    id: &str,
    call: hng_core::hub::plugins::api::Call,
) -> Result<Answer, Stop> {
    if backend == Backend::Simulated {
        std::thread::sleep(Duration::from_millis(500));
        return Ok(sim::pair(id, call.body.as_deref().unwrap_or("")));
    }
    plugins::request(session, call, pair::read).map_err(|e| match e {
        PluginError::Hub(hng_core::hub::plugins::Problem::Refused { message, .. }) => {
            stop(text::pair_failed(Some(&message)))
        }
        other => stop_for(&other, text::Doing::Answer),
    })
}

impl Setup {
    /// Opens the setup of a device of the installed plugin `id`.
    pub fn open_device(&mut self, id: &str, cx: &mut Context<Self>) {
        let p = &mut self.plugins;
        let Some((installed, definition)) = p
            .entries
            .iter()
            .find(|entry| entry.id() == id)
            .and_then(plugins::Entry::device_setup)
        else {
            return;
        };
        let definition = definition.clone();
        let spec = installed.pairing().cloned();
        let display = if definition.display_name.is_empty() {
            installed.name.clone()
        } else {
            definition.display_name.clone()
        };
        let name = cx.new(|cx| {
            let mut f = TextField::new(text::DEVICE_NAME, text::DEVICE_NAME_HINT, cx);
            f.set_text(&display, cx);
            f
        });
        let fields: Vec<_> = definition
            .config_fields
            .iter()
            .map(|field| {
                let hint = field.placeholder.clone().unwrap_or_default();
                let entity = cx.new(|cx| {
                    let f = TextField::new(field.label.clone(), hint, cx);
                    if field.secret() {
                        f.password()
                    } else {
                        f
                    }
                });
                (field.clone(), entity)
            })
            .collect();
        let code = cx.new(|cx| TextField::new(text::CODE, "", cx));
        if id == "apple-tv"
            && self.backend == Backend::Simulated
            && std::env::var("HNG_DEMO").as_deref() == Ok("plugins-fork")
        {
            for (field, input) in &fields {
                if field.key == "host" {
                    input.update(cx, |f, cx| f.set_text("192.0.2.42", cx));
                }
            }
            code.update(cx, |f, cx| f.set_text("0420", cx));
        }
        p.close_matter();
        p.device = Some(DeviceSetup {
            id: id.to_owned(),
            definition,
            spec,
            name,
            fields,
            code,
            apple_target: None,
            more: false,
            pairing: PairState::Idle,
            saving: false,
            problem: None,
            added: None,
        });
        self.step = FINISHED;
        cx.notify();
    }

    pub fn close_device(&mut self) {
        self.plugins.device = None;
    }

    /// Starts the pairing; a `confirm` or `listen` one is then checked every second.
    fn device_pair(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.plugins.session.clone() else {
            return;
        };
        let Some(d) = &mut self.plugins.device else {
            return;
        };
        let Some(spec) = d.spec.clone() else {
            return;
        };
        if d.busy() {
            return;
        }
        let host = d.host(cx);
        if spec.needs_host() && host.is_empty() {
            let label = d.definition.host_field().map(|f| f.label.clone());
            d.problem = Some(stop(text::device_missing(
                label.as_deref().unwrap_or("Hostname / IP Address"),
            )));
            cx.notify();
            return;
        }
        d.problem = None;
        let call = if d.id == "apple-tv" {
            let target = match d.apple_target(cx) {
                Ok(target) => target,
                Err(message) => {
                    d.problem = Some(Stop::new("Check the Apple TV address and port", message));
                    cx.notify();
                    return;
                }
            };
            let call = target.request(&spec, None);
            d.apple_target = Some(target);
            call
        } else {
            pair::start(&d.id, &spec, &host)
        };
        d.pairing = PairState::Starting;
        let id = d.id.clone();
        let backend = self.backend;
        let task = cx.spawn(async move |this, cx| {
            let first = {
                let (session, id) = (session.clone(), id.clone());
                cx.background_executor()
                    .spawn(async move { pair_call(backend, &session, &id, call) })
                    .await
            };
            let answered_wait;
            let mut next = match first {
                Ok(answer) => {
                    answered_wait = answer.timeout_s;
                    pair::next(spec.kind, &answer, false)
                }
                Err(stop) => {
                    this.update(cx, |this, cx| fail(this, stop, cx)).ok();
                    return;
                }
            };
            let until = Instant::now() + Duration::from_secs(spec.wait_s(answered_wait) as u64);
            loop {
                let more = this
                    .update(cx, |this, cx| apply(this, &next, cx))
                    .unwrap_or(false);
                if !more {
                    return;
                }
                if Instant::now() > until {
                    this.update(cx, |this, cx| {
                        if let Some(d) = &mut this.plugins.device {
                            d.pairing = PairState::Failed(text::pair_failed(None));
                        }
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let (session, id2) = (session.clone(), id.clone());
                let answer = cx
                    .background_executor()
                    .spawn(async move { pair_call(backend, &session, &id2, pair::status(&id2)) })
                    .await;
                next = match answer {
                    Ok(a) => pair::next(spec.kind, &a, false),
                    Err(stop) => {
                        this.update(cx, |this, cx| fail(this, stop, cx)).ok();
                        return;
                    }
                };
            }
        });
        self._work = vec![task];
        cx.notify();
    }

    /// Sends the code the device shows.
    fn device_send_code(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.plugins.session.clone() else {
            return;
        };
        let Some(d) = &mut self.plugins.device else {
            return;
        };
        let Some(spec) = d.spec.clone() else {
            return;
        };
        let code = d.code.read(cx).text().trim().to_owned();
        if code.is_empty() || d.busy() {
            return;
        }
        if d.id == "apple-tv" && (code.len() != 4 || !code.bytes().all(|c| c.is_ascii_digit())) {
            d.problem = Some(Stop::new(
                "Check the code",
                "Enter the four digits shown on your Apple TV.",
            ));
            cx.notify();
            return;
        }
        if d.id == "apple-tv"
            && !d
                .apple_target(cx)
                .is_ok_and(|t| d.apple_target.as_ref() == Some(&t))
        {
            d.pairing = PairState::Idle;
            d.code.update(cx, |f, cx| f.set_text("", cx));
            d.problem = Some(Stop::new(
                "The address or port changed",
                "Pair again with this Apple TV.",
            ));
            cx.notify();
            return;
        }
        d.code.update(cx, |f, cx| f.set_text("", cx));
        d.problem = None;
        d.pairing = PairState::SendingCode;
        let id = d.id.clone();
        let call = match &d.apple_target {
            Some(target) => target.request(&spec, Some(&code)),
            None => pair::pin(&id, &spec, &d.host(cx), &code),
        };
        let backend = self.backend;
        let task = cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { pair_call(backend, &session, &id, call) })
                .await;
            this.update(cx, |this, cx| match answer {
                Ok(a) => {
                    apply(this, &pair::next(spec.kind, &a, true), cx);
                }
                Err(stop) => fail(this, stop, cx),
            })
            .ok();
        });
        self._work = vec![task];
        cx.notify();
    }

    /// Adds the device to the Hub, once what it needs is filled (and it is paired, when its
    /// pairing makes its keys).
    fn device_add(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.plugins.session.clone() else {
            return;
        };
        let Some(d) = &mut self.plugins.device else {
            return;
        };
        if d.busy() {
            return;
        }
        if let Some(missing) = pair::required(&d.definition, d.spec.as_ref())
            .into_iter()
            .find(|f| d.text_of(&f.key, cx).is_empty())
        {
            d.problem = Some(stop(text::device_missing(&missing.label)));
            cx.notify();
            return;
        }
        if d.id == "apple-tv"
            && d.pairing == PairState::Paired
            && !d
                .apple_target(cx)
                .is_ok_and(|t| d.apple_target.as_ref() == Some(&t))
        {
            d.pairing = PairState::Idle;
            d.problem = Some(Stop::new(
                "The address or port changed",
                "Pair again with this Apple TV before adding it.",
            ));
            cx.notify();
            return;
        }
        if pair::must_pair(d.spec.as_ref()) && d.pairing != PairState::Paired {
            let spec = d.spec.clone().unwrap_or_else(|| unreachable!());
            d.problem = Some(stop(Message::new(
                text::pair_button(&spec),
                spec.instructions.clone().unwrap_or_default(),
            )));
            cx.notify();
            return;
        }
        let typed: Vec<(String, String)> = d
            .fields
            .iter()
            .map(|(f, e)| (f.key.clone(), e.read(cx).text().to_owned()))
            .collect();
        let config = d.definition.config(&typed);
        let mut name = d.name.read(cx).text().trim().to_owned();
        if name.is_empty() {
            name = d.definition.display_name.clone();
        }
        let call = pair::save_device(&d.id, &d.definition, &name, &config);
        d.problem = None;
        d.saving = true;
        let backend = self.backend;
        let task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if backend == Backend::Simulated {
                        std::thread::sleep(Duration::from_millis(600));
                        return Ok("12".to_owned());
                    }
                    plugins::request(&session, call, pair::read_saved)
                        .map_err(|e| stop_for(&e, text::Doing::Answer))
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(d) = &mut this.plugins.device {
                    d.saving = false;
                    match result {
                        Ok(_) => d.added = Some(name),
                        Err(stop) => d.problem = Some(stop),
                    }
                }
                cx.notify();
            })
            .ok();
        });
        self._work = vec![task];
        cx.notify();
    }

    /// The device setup.
    pub fn device_view(&self, d: &DeviceSetup, cx: &mut Context<Self>) -> AnyElement {
        let busy = d.busy();
        let mut content = div().flex().flex_col().gap_3();
        let apple = d.id == "apple-tv";
        let code_step = apple
            && matches!(
                d.pairing,
                PairState::Starting
                    | PairState::EnterCode
                    | PairState::SendingCode
                    | PairState::Paired
            );
        if let Some(name) = &d.added {
            let added = text::device_added(name);
            content = content.child(notice_card(theme::live(), added.title, added.detail));
        } else if code_step {
            content = content.child(details_card(vec![
                ("Device", d.name.read(cx).text().trim().to_owned()),
                (
                    "Apple TV address",
                    d.apple_target
                        .as_ref()
                        .map(|t| t.address())
                        .unwrap_or_default(),
                ),
            ]));
            if let Some(spec) = &d.spec {
                content = content.child(pairing_section(d, spec, cx));
            }
            if !busy {
                content = content.child(link_button(
                    "apple-edit",
                    "Change device details",
                    cx,
                    |this, cx| {
                        if let Some(d) = &mut this.plugins.device {
                            d.pairing = PairState::Idle;
                            d.code.update(cx, |f, cx| f.set_text("", cx));
                            d.problem = None;
                            cx.notify();
                        }
                    },
                ));
            }
        } else {
            if let Some(help) =
                text::device_help(&d.id).filter(|_| !apple && d.pairing == PairState::Idle)
            {
                content = content.child(
                    div()
                        .p(px(16.0))
                        .rounded(px(theme::RADIUS_SMALL_CARD))
                        .bg(theme::key())
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .child(help),
                );
            }
            content = content
                .child(field_label(text::DEVICE_NAME))
                .child(d.name.clone());
            let spec = d.spec.as_ref();
            let (shown, hidden): (Vec<_>, Vec<_>) =
                d.fields.iter().partition(|(f, _)| f.essential(spec));
            for (field, entity) in &shown {
                content = content
                    .child(dynamic_label(field.label.clone()))
                    .child(entity.clone());
            }
            if !hidden.is_empty() {
                content = content.child(link_button(
                    "device-more",
                    if d.more {
                        text::FEWER_SETTINGS
                    } else {
                        text::MORE_SETTINGS
                    },
                    cx,
                    |this, cx| {
                        if let Some(d) = &mut this.plugins.device {
                            d.more = !d.more;
                        }
                        cx.notify();
                    },
                ));
                if d.more {
                    for (field, entity) in &hidden {
                        content = content
                            .child(dynamic_label(field.label.clone()))
                            .child(entity.clone());
                    }
                }
            }
            if let Some(spec) = spec {
                content = content.child(pairing_section(d, spec, cx));
            }
        }
        if let Some(stop) = &d.problem {
            content = content.child(problem_card(stop.title.clone(), stop.detail.clone()));
        }
        if d.saving {
            content = content.child(status_chip(theme::primary(), text::ADDING_DEVICE, true));
        }
        let heading = if d.added.is_some() {
            Message::new("Device added", "Your device is ready to use in activities.")
        } else if apple && d.pairing == PairState::Paired {
            Message::new(
                "Apple TV paired",
                "Add it as a new device. Existing infrared devices and activities stay unchanged.",
            )
        } else if code_step {
            Message::new("Enter the Apple TV code", "Use the four digits on your TV.")
        } else if apple {
            Message::new(
                "Set up Apple TV",
                "Wake your Apple TV and enter its address from Settings › Network. Setup finds the port automatically. You can enter it under More settings.",
            )
        } else {
            text::device_heading(&d.definition.display_name)
        };
        let more_plugins = secondary_button(
            "device-more-plugins",
            text::MORE_PLUGINS,
            cx,
            |this, _, cx| {
                this.close_device();
                this.step = WORK;
                cx.notify();
            },
        );
        let forward = if d.added.is_some() {
            primary_button(
                "device-another",
                text::ANOTHER_DEVICE,
                true,
                cx,
                |this, _, cx| {
                    if let Some(id) = this.plugins.device.as_ref().map(|d| d.id.clone()) {
                        this.open_device(&id, cx);
                    }
                },
            )
            .into_any_element()
        } else {
            primary_button(
                "device-add",
                text::ADD_DEVICE,
                !busy && (!pair::must_pair(d.spec.as_ref()) || d.pairing == PairState::Paired),
                cx,
                |this, _, cx| this.device_add(cx),
            )
            .into_any_element()
        };
        step_layout(
            self.narrow,
            hub_illustration(if busy {
                HubLook::Working
            } else if d.added.is_some() {
                HubLook::Live
            } else {
                HubLook::Idle
            }),
            heading.title,
            heading.detail,
            content,
            footer(Some(more_plugins.into_any_element()), forward),
        )
        .into_any_element()
    }
}

/// What an answer leads to; `true` while the pairing should be checked again.
fn apply(this: &mut Setup, next: &Next, cx: &mut Context<Setup>) -> bool {
    let Some(d) = &mut this.plugins.device else {
        return false;
    };
    let more = match next {
        Next::EnterCode => {
            d.pairing = PairState::EnterCode;
            false
        }
        Next::Wait => {
            d.pairing = PairState::Waiting;
            true
        }
        Next::Done(config) => {
            fill(d, config, cx);
            d.pairing = PairState::Paired;
            false
        }
        Next::Failed(said) => {
            d.pairing = PairState::Failed(text::pair_failed(said.as_deref()));
            false
        }
    };
    cx.notify();
    more
}

fn fail(this: &mut Setup, stop: Stop, cx: &mut Context<Setup>) {
    if let Some(d) = &mut this.plugins.device {
        d.pairing = PairState::Failed(Message::new(stop.title, stop.detail));
    }
    cx.notify();
}

/// The settings a pairing returned go into their fields, where the user sees them.
fn fill(d: &DeviceSetup, config: &Map<String, Value>, cx: &mut Context<Setup>) {
    for (key, value) in config {
        if let Some((_, entity)) = d.fields.iter().find(|(f, _)| f.key == *key) {
            let text = match value {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            entity.update(cx, |f, cx| f.set_text(&text, cx));
        }
    }
}

/// The pairing: its button, the code field, how it stands.
fn pairing_section(d: &DeviceSetup, spec: &PairSpec, cx: &mut Context<Setup>) -> impl IntoElement {
    let mut section = div()
        .flex()
        .flex_col()
        .gap_3()
        .p(px(16.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::key());
    if let Some(title) = spec.title.as_ref().filter(|_| d.id != "apple-tv") {
        section = section.child(div().font_weight(FontWeight::MEDIUM).child(title.clone()));
    }
    if let Some(about) = spec
        .description
        .clone()
        .or_else(|| spec.instructions.clone())
        .filter(|_| d.id != "apple-tv")
    {
        section = section.child(
            div()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(theme::text_variant())
                .child(about),
        );
    }
    match &d.pairing {
        PairState::Starting | PairState::SendingCode => {
            section = section.child(status_chip(theme::primary(), text::PAIRING, true));
        }
        PairState::Waiting => {
            let wait = text::pairing_wait(spec);
            section = section.child(status_chip(theme::primary(), &wait.title, true));
            if !wait.detail.is_empty() && spec.description.is_some() {
                section = section.child(div().text_size(px(13.0)).child(wait.detail));
            }
        }
        PairState::EnterCode => {
            section = section
                .child(dynamic_label(text::code_prompt(spec)))
                .child(d.code.clone())
                .child(div().flex().child(row_button(
                    ("device-send-code", 0),
                    text::SEND_CODE,
                    true,
                    true,
                    cx,
                    |this, cx| this.device_send_code(cx),
                )));
        }
        PairState::Paired => {
            let paired = text::paired(spec.kind);
            section = section.child(status_chip(theme::live(), &paired.title, false));
        }
        PairState::Idle | PairState::Failed(_) => {}
    }
    if let PairState::Failed(message) = &d.pairing {
        section = section.child(problem_card(message.title.clone(), message.detail.clone()));
    }
    if matches!(
        d.pairing,
        PairState::Idle | PairState::Failed(_) | PairState::Paired
    ) && !(d.id == "apple-tv" && d.pairing == PairState::Paired)
    {
        let again = d.pairing != PairState::Idle;
        section = section.child(div().flex().child(row_button(
            ("device-pair", usize::from(again)),
            text::pair_button(spec),
            d.pairing == PairState::Idle || matches!(d.pairing, PairState::Failed(_)),
            !d.saving,
            cx,
            |this, cx| this.device_pair(cx),
        )));
    }
    section
}

/// A field's label from the plugin's manifest.
fn dynamic_label(label: String) -> impl IntoElement {
    div()
        .text_size(px(13.0))
        .text_color(theme::text_variant())
        .mb(px(-4.0))
        .child(label)
}

/// A quiet text button ("More settings").
fn link_button(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Setup>,
    on_press: impl Fn(&mut Setup, &mut Context<Setup>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .self_start()
        .text_size(px(14.0))
        .text_color(theme::primary())
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| on_press(this, cx)))
        .child(label)
}
