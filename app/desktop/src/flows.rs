//! The start screen, and the update and recovery screens (`docs/APP_TOOLS_DESIGN.md` 8.2, 8.3
//! and the Start screen of section 9): which Hub, what to do to it, the phases running, done.
//! The work is `maintain.rs`; the look is the install's (`main.rs`).

use super::*;
use crate::maintain::{self, BackupChoice, HubInfo, Job};
use hng_core::hub::discover::FoundHub;
use hng_core::hub::system::Mode;

/// The steps of the update and the recovery.
pub const HUB: usize = 0;
pub const WORK: usize = 1;
pub const FINISHED: usize = 2;
pub const UPDATE_STEPS: [&str; 3] = ["Hub", "Update", "Done"];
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
            Self::Update => "Update your Hub",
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
}

pub struct MaintainStep {
    pub address: Entity<TextField>,
    /// The Harmony-NG Hubs that answered on the network; `None` while the app asks.
    pub nearby: Option<Vec<FoundHub>>,
    /// The question on the network, while it runs.
    pub finding: Option<Task<()>>,
    pub looking: bool,
    /// Why the look at the Hub failed.
    pub problem: Option<install::Stop>,
    pub info: Option<HubInfo>,
    /// The release this app brings.
    pub release: Option<String>,
    pub recovery: Option<Recovery>,
    pub setup_backups: Vec<BackupChoice>,
    pub switch_backups: Vec<BackupChoice>,
    pub stock_backups: Vec<BackupChoice>,
    /// The backup chosen in the recovery's list.
    pub picked: usize,
    /// The setup restore puts the network settings back too.
    pub network: bool,
    pub run: InstallStep,
    /// The job that ran (or runs).
    pub job: Option<Job>,
}

impl MaintainStep {
    pub fn new(cx: &mut Context<Setup>) -> Self {
        Self {
            address: cx.new(|cx| TextField::new("Address", "For example 192.168.1.50", cx)),
            nearby: None,
            finding: None,
            looking: false,
            problem: None,
            info: None,
            release: None,
            recovery: None,
            setup_backups: Vec::new(),
            switch_backups: Vec::new(),
            stock_backups: Vec::new(),
            picked: 0,
            network: false,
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
        if info.mode == Mode::Current && info.runs_harmony_ng() && !self.setup_backups.is_empty() {
            found.push(Recovery::SetupBackup);
        }
        if info.mode == Mode::Current && !self.switch_backups.is_empty() {
            found.push(Recovery::LogitechFirmware);
        }
        if info.mode == Mode::Stock && !self.stock_backups.is_empty() {
            found.push(Recovery::LogitechSetup);
        }
        found
    }

    fn backups(&self, recovery: Recovery) -> &[BackupChoice] {
        match recovery {
            Recovery::SetupBackup => &self.setup_backups,
            Recovery::LogitechFirmware => &self.switch_backups,
            Recovery::LogitechSetup => &self.stock_backups,
        }
    }

    /// The job the screen is set to run.
    pub fn job(&self, flow: Flow) -> Option<Job> {
        match flow {
            Flow::Update => (self.info.as_ref()?.mode == Mode::Current).then_some(Job::Update),
            Flow::Recover => {
                let recovery = self.recovery?;
                let backup = self.backups(recovery).get(self.picked)?.path.clone();
                Some(match recovery {
                    Recovery::SetupBackup => Job::RestoreSetup {
                        backup,
                        network: self.network,
                    },
                    Recovery::LogitechFirmware => Job::Rollback { backup },
                    Recovery::LogitechSetup => Job::RestoreStock { backup },
                })
            }
            Flow::Install | Flow::Plugins | Flow::Remotes => None,
        }
    }
}

impl Setup {
    /// Back to the start screen; what the flows found is kept for a second visit.
    pub fn go_start(&mut self, cx: &mut Context<Self>) {
        self.flow = None;
        self.step = 0;
        self.plugins.after_install = false;
        self.plugins.close_matter();
        self.close_device();
        self.close_connect_app();
        self.remotes.stop();
        self.remotes.after_install = false;
        cx.notify();
    }

    pub fn begin(&mut self, flow: Flow, window: &mut Window, cx: &mut Context<Self>) {
        self.flow = Some(flow);
        self.step = 0;
        if flow == Flow::Install {
            self.looking_since = Some(Instant::now());
        } else {
            self.find_hubs(cx);
            let field = self.maintain.address.read(cx).focus_handle(cx);
            window.focus(&field, cx);
        }
        cx.notify();
    }

    /// Asks the network for its Harmony-NG Hubs, off the UI thread (about a second and a half).
    pub fn find_hubs(&mut self, cx: &mut Context<Self>) {
        self.maintain.nearby = None;
        let backend = self.backend;
        self.maintain.finding = Some(cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { backend.find_hubs() })
                .await;
            this.update(cx, |this, cx| {
                this.maintain.nearby = Some(found);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub fn start_screen(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // the start screen watches USB too (`looks_on_usb`): installing needs a Hub plugged in
        let look = match &self.detection {
            Detection::Looking => HubLook::Unplugged,
            Detection::Found(_) => HubLook::Live,
            Detection::Problem { .. } => HubLook::Idle,
        };
        let row = |a: AnyElement, b: AnyElement| div().flex().gap_3().child(a).child(b);
        step_layout(
            self.narrow,
            hub_illustration(look),
            "What would you like to do?",
            "Harmony-NG gives a Logitech Harmony Hub new life. Every change starts with a backup \
             on this computer.",
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.usb_card(cx))
                .child(
                    div()
                        .pt(px(8.0))
                        .child(field_label("A Hub on your network")),
                )
                .child(row(
                    start_tile(
                        "start-update",
                        "↑".into_any_element(),
                        "Update a Hub",
                        "Bring a Harmony-NG Hub to this release.",
                        cx,
                        |this, window, cx| this.begin(Flow::Update, window, cx),
                    )
                    .into_any_element(),
                    start_tile(
                        "start-recover",
                        "↩".into_any_element(),
                        "Recover a Hub",
                        "Put back a backup, or go back to Logitech's firmware.",
                        cx,
                        |this, window, cx| this.begin(Flow::Recover, window, cx),
                    )
                    .into_any_element(),
                ))
                .child(row(
                    start_tile(
                        "start-plugins",
                        "+".into_any_element(),
                        text::start_choice().title,
                        "Matter for Apple Home and Google Home, TVs, consoles.",
                        cx,
                        |this, window, cx| this.begin(Flow::Plugins, window, cx),
                    )
                    .into_any_element(),
                    start_tile(
                        "start-remotes",
                        mini_remote(),
                        hng_core::hub::remotes::text::START_CHOICE.0,
                        hng_core::hub::remotes::text::START_CHOICE.1,
                        cx,
                        |this, window, cx| this.begin(Flow::Remotes, window, cx),
                    )
                    .into_any_element(),
                )),
            footer(None, div()),
        )
    }

    /// The top of the start screen: what is plugged in by USB, and the install when it can run.
    fn usb_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let card = div()
            .flex()
            .items_center()
            .gap_4()
            .p(px(18.0))
            .rounded(px(theme::RADIUS_SMALL_CARD))
            .bg(theme::card());
        let words = |dot: Rgba, status: String, title: String, detail: String| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(12.0))
                        .text_color(theme::text_variant())
                        .child(div().size(px(8.0)).rounded_full().bg(dot))
                        .child(status),
                )
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(19.0))
                        .text_color(theme::text_variant())
                        .child(detail),
                )
        };
        match &self.detection {
            Detection::Found(status) if status.system != System::HarmonyNg => {
                let firmware = match &status.system {
                    System::Stock {
                        version: Some(v), ..
                    } => format!("Plugged in by USB · Logitech firmware {v}"),
                    _ => "Plugged in by USB".to_owned(),
                };
                card.border_1()
                    .border_color(Rgba {
                        a: 0.45,
                        ..theme::live()
                    })
                    .child(words(
                        theme::live(),
                        firmware,
                        "Install Harmony-NG on this Hub".to_owned(),
                        "Its devices and activities stay. A backup of the Hub is saved on \
                         this computer first."
                            .to_owned(),
                    ))
                    .child(div().flex_none().child(primary_button(
                        "start-install",
                        "Install",
                        true,
                        cx,
                        |this, window, cx| this.begin(Flow::Install, window, cx),
                    )))
                    .into_any_element()
            }
            Detection::Found(status) => {
                let detail = match status.wifi.as_ref().and_then(|w| w.address.as_deref()) {
                    Some(address) => format!(
                        "It is at {address} on your network: pick what to do with it below."
                    ),
                    None => "Pick what to do with it below.".to_owned(),
                };
                card.child(words(
                    theme::live(),
                    "Plugged in by USB · runs Harmony-NG".to_owned(),
                    "This Hub runs Harmony-NG already".to_owned(),
                    detail,
                ))
                .into_any_element()
            }
            Detection::Problem { title, detail } => card
                .border_1()
                .border_color(Rgba {
                    a: 0.45,
                    ..theme::warning()
                })
                .child(words(
                    theme::warning(),
                    "A Hub is plugged in".to_owned(),
                    (*title).to_owned(),
                    detail.clone(),
                ))
                .into_any_element(),
            Detection::Looking => card
                .border_1()
                .border_color(theme::divider())
                .bg(theme::canvas())
                .child(words(
                    theme::text_variant(),
                    "No Hub plugged in".to_owned(),
                    "Plug in a Hub to install Harmony-NG".to_owned(),
                    "Use a micro-USB cable that carries data: some only charge. This screen \
                     notices the Hub by itself."
                        .to_owned(),
                ))
                .into_any_element(),
        }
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
        let mut content = div().flex().flex_col().gap_3();
        let usb = match &self.detection {
            Detection::Found(status) => Some(status),
            _ => None,
        };
        match &m.nearby {
            None => {
                content = content.child(div().flex().child(status_chip(
                    theme::primary(),
                    "Looking for Hubs on your network…",
                    true,
                )));
            }
            Some(found) => {
                let choices = hub_choices(found, usb, flow);
                if choices.is_empty() {
                    content = content.child(
                        div()
                            .text_size(px(13.0))
                            .line_height(px(19.0))
                            .text_color(theme::text_variant())
                            .child(
                                "No Hub that runs Harmony-NG answered on this network. Check \
                                 that it has power and is on the same network as this \
                                 computer, or type its address below.",
                            ),
                    );
                } else {
                    content = content.child(field_label("Hubs on your network"));
                    let mut group = choice_group();
                    for (i, choice) in choices.into_iter().enumerate() {
                        group = group.child(hub_row(i, choice, &typed, cx));
                    }
                    content = content.child(group);
                }
                content = content.child(div().flex().child(secondary_button(
                    "look-again",
                    "Look again",
                    cx,
                    |this, _, cx| this.find_hubs(cx),
                )));
            }
        }
        content = content
            .child(field_label("Or type its address"))
            .child(m.address.clone());
        if looking {
            content = content.child(status_chip(theme::primary(), "Looking at the Hub…", true));
        } else if let Some(stop) = problem {
            content = content.child(problem_card(stop.title.clone(), stop.detail.clone()));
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
                Flow::Update => "Which Hub should be updated?".into(),
                Flow::Plugins => text::which_hub(Device::Computer).title,
                Flow::Remotes => hng_core::hub::remotes::text::HUB_QUESTION.into(),
                _ => "Which Hub needs help?".into(),
            },
            if flow == Flow::Plugins {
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
                    secondary_button("back", "Back", cx, |this, _, cx| this.go_start(cx))
                        .into_any_element(),
                ),
                primary_button(
                    "continue",
                    "Continue",
                    !typed.is_empty() && !looking,
                    cx,
                    |this, _, cx| this.look_at_hub(cx),
                ),
            ),
        )
    }

    /// Looks at the Hub off the UI thread; then the next step, or why not.
    pub fn look_at_hub(&mut self, cx: &mut Context<Self>) {
        if self.flow == Some(Flow::Plugins) {
            self.look_for_plugins(cx);
            return;
        }
        if self.flow == Some(Flow::Remotes) {
            self.look_for_remotes(cx);
            return;
        }
        let address = self.maintain.address.read(cx).text().trim().to_owned();
        if address.is_empty() || self.maintain.looking {
            return;
        }
        self.maintain.looking = true;
        self.maintain.problem = None;
        let backend = self.backend;
        let task = cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    maintain::look(backend, &address).map(|info| {
                        let lists = (
                            maintain::setup_backups(backend, &info),
                            maintain::switch_backups(backend, &info),
                            maintain::stock_backups(backend, &info),
                            maintain::release_version(backend),
                        );
                        (info, lists)
                    })
                })
                .await;
            this.update(cx, |this, cx| {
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
            Ok((info, (setup, switch, stock, release))) => {
                m.info = Some(info);
                m.setup_backups = setup;
                m.switch_backups = switch;
                m.stock_backups = stock;
                m.release = release;
                m.run = InstallStep::default();
                m.job = None;
                m.picked = 0;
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
        let (Some(info), Some(job)) = (self.maintain.info.clone(), self.maintain.job(flow)) else {
            return;
        };
        if self.maintain.run.running {
            return;
        }
        let list = job.phases();
        let doing = Arc::new(Mutex::new(None));
        self.maintain.run = InstallStep {
            list,
            phases: vec![PhaseState::Pending; list.len()],
            running: true,
            doing: doing.clone(),
            ..InstallStep::default()
        };
        self.maintain.job = Some(job.clone());
        let target = maintain::Target {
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
            for (i, phase) in list.iter().copied().enumerate() {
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
                this.step = FINISHED;
                cx.notify();
            })
            .ok();
        });
        self._work = vec![task, tick];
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
                    primary_button("try-again", "Try again", true, cx, |this, _, cx| {
                        this.start_job(cx)
                    }),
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
            Flow::Update => self.update_before(info, &preview, back(cx), cx),
            _ => self.recover_before(info, &preview, back(cx), cx),
        }
    }

    fn update_before(
        &self,
        info: &HubInfo,
        preview: &InstallStep,
        back: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = &self.maintain;
        let release = m
            .release
            .clone()
            .unwrap_or_else(|| "this release".to_owned());
        let on_hub = match &info.version {
            Some(v) => format!("Harmony-NG {v}, Linux {}", info.kernel_shown()),
            None => format!("Linux {}, no Harmony-NG", info.kernel_shown()),
        };
        let mut content = div().flex().flex_col().gap_4().child(details_card(vec![
            ("Address", info.address.clone()),
            ("On the Hub", on_hub),
            ("This release", format!("Harmony-NG {release}")),
        ]));
        let can = info.mode == Mode::Current;
        content = match info.mode {
            Mode::Current => content.child(notice_card(
                theme::warning(),
                "Keep the Hub's power steady",
                "If its system changes, the Hub writes its new kernel and restarts. A lost \
                 power then may keep it from starting again: plug it into a laptop on battery, \
                 or a power bank.",
            )),
            Mode::Stock => content.child(problem_card(
                "This Hub runs the Logitech firmware".to_owned(),
                "There is no Harmony-NG to update: go back to the start and install it.".to_owned(),
            )),
            Mode::OldLayout => content.child(problem_card(
                "This Hub has the old flash layout".to_owned(),
                "It needs the move to one data partition first: run `hng hub system` with its \
                 address, then update it here."
                    .to_owned(),
            )),
        };
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Idle),
            format!("Update your Hub to Harmony-NG {release}?"),
            "A few minutes; one restart when its system changes. Its setup is backed up to this \
             computer first, and only what differs is written.",
            content.child(phase_list(preview, false)),
            footer(
                back,
                primary_button("start", "Update", can, cx, |this, _, cx| this.start_job(cx)),
            ),
        )
        .into_any_element()
    }

    fn recover_before(
        &self,
        info: &HubInfo,
        preview: &InstallStep,
        back: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = &self.maintain;
        let recoveries = m.recoveries();
        let mut content = div().flex().flex_col().gap_3();
        if recoveries.is_empty() {
            content = content.child(problem_card(
                "This computer holds nothing to recover this Hub with".to_owned(),
                match info.mode {
                    Mode::Stock => {
                        "It runs the Logitech firmware, and there is no stock backup of it in \
                         the backups folder. To install Harmony-NG on it, go back to the start."
                    }
                    _ => {
                        "There is no backup of its setup and no backup of its old system in the \
                         backups folder of this Harmony-NG folder. Backups are made by the \
                         install and each update."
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
            };
            let chosen = m.recovery == Some(*recovery);
            let pick = *recovery;
            ways = ways.child(choice_row(id, title, detail, chosen, cx, move |this, _| {
                this.maintain.recovery = Some(pick);
                this.maintain.picked = 0;
            }));
        }
        if !recoveries.is_empty() {
            content = content.child(ways);
        }
        if let Some(recovery) = m.recovery {
            let backups = m.backups(recovery);
            content = content.child(field_label(match recovery {
                Recovery::SetupBackup => "Which backup?",
                Recovery::LogitechFirmware => "The system saved at the install",
                Recovery::LogitechSetup => "Which stock backup?",
            }));
            let mut list = choice_group();
            for (i, backup) in backups.iter().enumerate() {
                list = list.child(choice_row(
                    ("backup", i),
                    backup.label.clone(),
                    if i == 0 { "The newest." } else { "" },
                    m.picked == i,
                    cx,
                    move |this, _| this.maintain.picked = i,
                ));
            }
            content = content.child(list);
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
            };
        }
        let job = m.job(Flow::Recover);
        let start_label = match m.recovery {
            Some(Recovery::LogitechFirmware) => "Go back",
            _ => "Put it back",
        };
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Idle),
            "How should your Hub be recovered?",
            match &info.version {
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
                primary_button("start", start_label, job.is_some(), cx, |this, _, cx| {
                    this.start_job(cx)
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
            [&m.setup_backups, &m.switch_backups, &m.stock_backups]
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
                    "The setup it had just before is backed up on this computer too: put that \
                     one back to undo this.",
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
            None => ("Done", ""),
        };
        step_layout(
            self.narrow,
            hub_illustration(HubLook::Live),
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
                    "Open the web UI",
                    web_ui.is_some(),
                    cx,
                    move |_, _, cx| {
                        if let Some(url) = &web_ui {
                            cx.open_url(url);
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
        let found = maintain::look(backend, "192.168.1.50").map(|info| {
            let lists = (
                maintain::setup_backups(backend, &info),
                maintain::switch_backups(backend, &info),
                maintain::stock_backups(backend, &info),
                maintain::release_version(backend),
            );
            (info, lists)
        });
        self.maintain
            .address
            .update(cx, |field, cx| field.set_text("192.168.1.50", cx));
        self.hub_found(found, cx);
        match state {
            "recover-firmware" => self.maintain.recovery = Some(Recovery::LogitechFirmware),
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
            "update-done" | "recover-done" => {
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
                self.step = FINISHED;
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
        .role(Role::Button)
        .aria_label(title.clone())
        .focusable()
        .tab_stop(true)
        .flex()
        .items_center()
        .gap_4()
        .p(px(16.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::card())
        .cursor_pointer()
        .hover(|style| style.bg(theme::primary_container()))
        .on_click(cx.listener(move |this, _, window, cx| on_press(this, window, cx)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(div().font_weight(FontWeight::MEDIUM).child(title))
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

/// A Hub the "which Hub" step offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HubChoice {
    pub address: String,
    pub name: String,
    pub detail: String,
    /// What this flow can do with it: a Hub on Logitech's firmware only takes a recovery.
    pub usable: bool,
}

/// The Hubs to pick from: those that answered on the network, by name, and the one plugged in
/// by USB when it did not answer (Logitech's firmware never does).
pub(crate) fn hub_choices(
    found: &[FoundHub],
    usb: Option<&HubStatus>,
    flow: Flow,
) -> Vec<HubChoice> {
    let usb_address = usb
        .and_then(|status| status.wifi.as_ref())
        .and_then(|wifi| wifi.address.clone());
    let mut choices: Vec<HubChoice> = found
        .iter()
        .map(|hub| {
            let address = hub.address.to_string();
            let mut detail = match &hub.version {
                Some(version) => format!("Harmony-NG {version} · {address}"),
                None => format!("Harmony-NG · {address}"),
            };
            if usb_address.as_deref() == Some(address.as_str()) {
                detail.push_str(" · plugged in here");
            }
            HubChoice {
                address,
                name: hub.name.clone(),
                detail,
                usable: true,
            }
        })
        .collect();
    if let (Some(status), Some(address)) = (usb, usb_address) {
        if !choices.iter().any(|c| c.address == address) {
            let stock = matches!(status.system, System::Stock { .. });
            let usable = !stock || flow == Flow::Recover;
            choices.push(HubChoice {
                name: "The Hub plugged into this computer".to_owned(),
                detail: if stock && !usable {
                    format!("Logitech firmware · {address}: install Harmony-NG on it first")
                } else if stock {
                    format!("Logitech firmware · {address}")
                } else {
                    format!("Harmony-NG · {address}")
                },
                address,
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
            let address = address.clone();
            this.maintain
                .address
                .update(cx, |field, cx| field.set_text(&address, cx));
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
        .role(Role::Button)
        .aria_label(title.clone())
        .focusable()
        .tab_stop(true)
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(14.0))
        .rounded(px(theme::RADIUS_SMALL_CARD))
        .bg(theme::card())
        .cursor_pointer()
        .hover(|style| style.bg(theme::primary_container()))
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
                .child(div().font_weight(FontWeight::MEDIUM).child(title)),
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
            id: name.to_owned(),
            name: name.to_owned(),
            address: Ipv4Addr::new(10, 0, 0, last),
            version: Some("4.0.0".to_owned()),
            auth: true,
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
    fn network_hubs_are_named_and_the_usb_one_is_marked() {
        let usb = on_usb(System::HarmonyNg, "10.0.0.121");
        let list = hub_choices(
            &[found("Living Room", 121), found("Theatre Hub", 245)],
            Some(&usb),
            Flow::Plugins,
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Living Room");
        assert!(list[0].detail.ends_with("plugged in here"));
        assert!(!list[1].detail.contains("plugged"));
    }

    #[test]
    fn a_stock_hub_on_usb_is_offered_for_a_recovery_only() {
        let stock = System::Stock {
            version: Some("4.15.330".to_owned()),
            skin: Some(97),
        };
        let usb = on_usb(stock, "10.0.0.121");
        let plugins = hub_choices(&[], Some(&usb), Flow::Plugins);
        assert!(!plugins[0].usable);
        assert!(plugins[0].detail.contains("install Harmony-NG on it first"));
        assert!(hub_choices(&[], Some(&usb), Flow::Recover)[0].usable);
        assert!(hub_choices(&[], None, Flow::Plugins).is_empty());
    }
}
