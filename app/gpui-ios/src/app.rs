//! The app's one view: Connect, Sign in and the Remote (docs/UI_DESIGN.md 7.1 to 7.3, 7.7).

use std::collections::HashMap;
use std::time::{Duration, Instant};

#[cfg(target_os = "android")]
use crate::android::TextContentType;
#[cfg(not(target_os = "android"))]
use gpui::TextContentType;
use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, Div, ElementId,
    Entity, FocusHandle, Focusable, FontWeight, Hsla, KeyDownEvent, KeyUpEvent, ScrollHandle, SharedString,
    Stateful, Subscription, Task, Window, div, ease_out_quint, prelude::*, px,
};

use crate::discovery::{self, DiscoveredHub};
use crate::haptics;
use crate::hub::{
    self, Activity, CurrentActivity, Device, DeviceState, Hub, HubError, KeyAction, Progress,
    StoredLogin, ToggleDevice, activity_devices, sorted_activities,
};
use crate::keypad::{Binding, Key, Keymap};
use crate::live::{self, Event, Live};
use crate::press::press;
use crate::problems::{self, Problem, Problems};
use crate::sender::Sender;
use crate::setup::{self, Setup, Width};
use crate::store;
use crate::text_input::{CompanionFilled, Edited, Submitted, TextInput};
use crate::theme::{self, size};
use crate::touchpad::{self, Dir, Gesture};
use crate::typing;
use crate::ui::{self, Tone};
use serde_json::Value;

mod device_panel;
mod home_screen;
mod hubs_screen;
#[cfg(target_vendor = "apple")]
mod library;
#[cfg(target_os = "android")]
#[path = "../../gpui-android/companion/equipment.rs"]
mod android_equipment;
#[cfg(target_os = "android")]
#[path = "../../gpui-android/companion/help.rs"]
mod android_help;
#[cfg(target_os = "android")]
#[path = "../../gpui-android/companion/tablet.rs"]
mod tablet;
mod activity_cards;
mod carousel;
mod navigation;
#[cfg(not(target_os = "android"))]
mod ipad;
mod now_playing_screen;
#[cfg(not(target_os = "android"))]
mod phone_now;
mod playing;
mod plugin_screen;
mod remotes_screen;
mod sign_in_screen;

use navigation::Tab;

/// How long an on-screen button that asks for confirmation waits for the second tap.
const CONFIRM_WINDOW: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Loading,
    /// The app's home: the Hubs this phone knows and finds (`hubs_screen.rs`).
    Hubs,
    SignIn,
    Remote,
    /// One Hub: its update, remotes, plugins, sign-in (`hubs_screen.rs`).
    HubPage,
    /// The remotes the Hub knows (`remotes_screen.rs`).
    Remotes,
    /// The plugin library (`plugin_screen.rs`).
    Plugins,
}

const RECONNECTING: &str = "Hub unavailable. Reconnecting…";

#[derive(Clone, Copy, PartialEq)]
enum Sheet {
    #[cfg(target_os = "android")]
    AndroidHelp,
    #[cfg(target_os = "android")]
    Privacy,
    Switch,
    More,
    Help,
    /// Every command of the chosen device, by group.
    Device,
}

/// Help, as the Harmony remote has it (docs/API.md 4.11): the Hub sends the activity's
/// commands again, then asks about each device whose power is a toggle.
enum Help {
    Sending,
    Ask {
        devices: Vec<ToggleDevice>,
        /// Device id → the answer given ("on").
        answered: HashMap<String, bool>,
    },
    Failed(String),
}

/// The Hub's event stream, as the title dot shows it (docs/UI_DESIGN.md 9).
#[derive(Clone, Copy, PartialEq)]
enum Link {
    Connecting,
    Live,
    Lost(Instant),
}

/// A volume, channel or arrow key held down: the Hub repeats it until the release.
struct Held {
    key: Key,
    binding: Binding,
    _heartbeat: Task<()>,
}

/// What the running remote shows under its header (docs/UI_DESIGN.md 7.3, mode tabs).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Buttons,
    /// Types into the activity's Bluetooth device as you go.
    Keyboard,
    /// Swipes for arrows, a tap for OK.
    Touchpad,
    /// The Ultimate's gesture screen: one touch, one of the activity's gesture keys.
    Gestures,
}

struct Snack {
    text: SharedString,
    error: bool,
    /// The problem behind an error message, for its Copy button.
    problem: Option<Problem>,
}

#[cfg(target_os = "android")]
impl gpui::EventEmitter<hng_android_platform::Switch> for HngApp {}

pub struct HngApp {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    viewport: (f32, f32),
    #[cfg(target_os = "android")]
    equipment: Option<Entity<hng_desktop::equipment::Panel>>,
    /// The remote's own focus: keyboard keys work the remote while it has it (`hardware_key`).
    focus: FocusHandle,
    screen: Screen,
    hub: Option<Hub>,
    hub_name: SharedString,
    login: Option<StoredLogin>,
    /// Problems met, kept on the phone to copy for debugging (`problems.rs`).
    problems: Problems,
    /// A report being put together (the Hub's log is being read).
    reporting: bool,

    // Connect
    found: Vec<DiscoveredHub>,
    picker_memory: discovery::PickerMemory,
    searching: bool,
    search_error: Option<String>,
    address: Entity<TextInput>,
    connect_error: Option<String>,

    // Sign in
    username: Entity<TextInput>,
    password: Entity<TextInput>,
    signing_in: bool,
    #[cfg(target_vendor = "apple")]
    password_request: Option<Task<()>>,
    login_locked: bool,
    sign_in_error: Option<String>,
    // Invalidate delayed login and logout results, including a return to the same Hub.
    access_generation: u64,
    temporary_login: bool,

    // Remote
    activities: Vec<Activity>,
    devices: Vec<Device>,
    current: CurrentActivity,
    activity_revision: u64,
    sleep_until: Option<Instant>,
    device_states: HashMap<String, DeviceState>,
    /// What each device's state says it plays (Home Assistant media players), by device id.
    now_players: HashMap<String, hub::NowPlaying>,
    /// What the Hub last said plays.
    reported: hub::NowPlaying,
    now: now_playing_screen::NowPlayingScreen,
    loaded: bool,
    remote_error: Option<String>,
    /// A start or power off asked here that the Hub has not shown yet (`-1`: power off).
    pending: Option<String>,
    /// What the running transition goes to (`-1`: off), and its steps so far.
    target: Option<String>,
    steps: Vec<Progress>,
    keymap: Keymap,
    /// The Hub's key setup for its touchscreen remote, when it has one this login may read.
    remote_map: Option<Value>,
    help: Option<Help>,
    /// An on-screen button that asks for a second tap, and when the first came.
    confirm: Option<(String, Instant)>,
    sender: Option<Sender>,
    armed: Option<Key>,
    held: Option<Held>,
    last_sent: Option<SharedString>,
    /// When it went, as the line gives way to what plays a little later.
    sent_at: Instant,
    /// The free height above a phone's keys, as last drawn (`phone_now.rs`).
    #[cfg(not(target_os = "android"))]
    phone_room: f32,
    sheet: Option<Sheet>,
    /// How far the open sheet is pulled down, and where the finger on it or the edge started.
    sheet_pull: f32,
    /// The page last shown and how far it is scrolled, kept while the clock covers it.
    page_scroll: (SharedString, ScrollHandle),
    /// The sidebar's open row and its scroll, so a row opened from elsewhere comes into view.
    side_scroll: (usize, ScrollHandle),
    pull_from: crate::press::Start,
    snack: Option<Snack>,
    link: Link,
    mode: Mode,
    /// The Keyboard tab's field, and what the TV has been sent of it.
    tv_text: Entity<TextInput>,
    typed: String,
    /// The touchpad's touch in progress, its clock, and the presses of a flick still coming.
    touch: touchpad::Touch,
    epoch: Instant,
    coast: Option<Task<()>>,
    /// The gesture pad's swipe while its key is down, drawn as a large chevron.
    swiping: Option<Dir>,
    /// The device whose page is open (the Ultimate's Device Browser): the keys go to it alone.
    device_page: Option<String>,

    /// The selected Hub’s overview is open above the remote controls.
    home_open: bool,
    home: home_screen::Home,
    /// The tab under the remote.
    tab: Tab,
    /// A favourite of another activity, sent once that activity runs.
    after_start: Option<(String, setup::Button)>,
    /// The plugin library's state.
    plugins: plugin_screen::Plugins,
    /// The Hubs screen's and the Hub page's state.
    hubs: hubs_screen::HubsState,
    /// The remotes screen's state.
    remotes: remotes_screen::RemotesScreen,

    live: Option<Live>,
    tasks: Vec<Task<()>>,
    snack_timer: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

/// The overview's widest on an iPad.
const HOME_WIDTH: f32 = 1080.;

impl HngApp {
    /// Keep the regular phone layout in portrait. On a short landscape panel,
    /// keep the D-pad in reach without scrolling past all of the other keys.
    /// An iPad gets two columns in landscape. In portrait or a narrow window
    /// they would leave the keys at the top, so it keeps the phone's column.
    fn wide_panel(&self) -> bool {
        #[cfg(target_os = "ios")]
        {
            let (w, h) = self.viewport;
            // Beside the sidebar the page is narrower, and may be upright in a landscape window.
            if self.now.sidebar > 0. {
                w >= 690. && w > h * 0.9
            } else if matches!(self.screen, Screen::Hubs | Screen::SignIn) {
                // One card or form, in the middle of the screen.
                false
            } else {
                // A short window has no height for one column.
                w >= 900. && w > h || w >= 700. && h < 620.
            }
        }
        #[cfg(target_os = "android")]
        {
            // Portrait tablets keep one column. Two would leave the keys at the top,
            // far from both thumbs.
            let (w, h) = self.viewport;
            if h > 520. && self.screen != Screen::Remote {
                // One form or list, in the middle of a tablet.
                return false;
            }
            w >= 600. && (h <= 520. || w >= 760. && w > h) && !self.dual_pane()
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        { false }
    }

    /// A tablet or an unfolded phone has room for the Hub and its remote together,
    /// so choosing an activity never hides the keys.
    pub(super) fn dual_pane(&self) -> bool {
        #[cfg(target_os = "android")]
        {
            let (w, h) = self.viewport;
            self.screen == Screen::Remote
                && (w >= 820. && h >= 600. && w > h || tablet::stacked(self.viewport))
        }
        #[cfg(not(target_os = "android"))]
        { false }
    }

    /// Whether an iPad's sidebar is open beside the page (`ipad.rs`).
    fn roomy(&self) -> bool {
        #[cfg(not(target_os = "android"))]
        { self.now.sidebar > 0. }
        #[cfg(target_os = "android")]
        { false }
    }

    fn page_height(&self) -> f32 {
        #[cfg(not(target_os = "android"))]
        { self.now.size.1 }
        #[cfg(target_os = "android")]
        { self.viewport.1 }
    }

    fn compact_remote(&self) -> bool {
        #[cfg(target_os = "android")]
        { self.viewport.1 < 690. }
        // An iPhone SE.
        #[cfg(target_os = "ios")]
        { self.viewport.1 < 690. && self.viewport.0 < 600. }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        { false }
    }

    /// A phone whose large text leaves less room than its size would.
    fn narrow(&self) -> bool {
        #[cfg(target_os = "android")]
        { self.viewport.0 < 350. }
        #[cfg(not(target_os = "android"))]
        { false }
    }

    fn short_panel(&self) -> bool {
        #[cfg(target_os = "android")]
        { self.wide_panel() && self.viewport.1 <= 440. }
        #[cfg(not(target_os = "android"))]
        { false }
    }

    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let address = cx.new(|cx| {
            TextInput::new("IP address or hostname", TextContentType::Unspecified, cx)
                .with_icon("hub")
        });
        let username = cx.new(|cx| {
            TextInput::new("Username", TextContentType::Username, cx)
                .with_icon("account")
                .with_companion(TextContentType::Password)
        });
        let password = cx.new(|cx| {
            TextInput::new("Password", TextContentType::Password, cx)
                .with_icon("lock")
                .with_companion(TextContentType::Username)
        });
        let tv_text = cx.new(|cx| TextInput::new("Type here", TextContentType::Unspecified, cx));
        let subscriptions = vec![
            cx.subscribe_in(&tv_text, window, |this, _, _: &Edited, _, cx| {
                this.tv_text_edited(cx)
            }),
            cx.subscribe_in(&tv_text, window, |this, _, _: &Submitted, _, cx| {
                this.tv_enter(cx)
            }),
            cx.subscribe_in(&address, window, |this, _, _: &Submitted, window, cx| {
                window.dismiss_virtual_keyboard();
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
                    if this.screen == Screen::SignIn && !this.signing_in {
                        this.password.update(cx, |p, cx| p.set_text(&filled.0, cx));
                    }
                },
            ),
            // Starting from Password can also select a different account than the
            // prefilled admin. Keep admin if the provider supplies only a password.
            cx.subscribe_in(
                &password,
                window,
                |this, _, filled: &CompanionFilled, _, cx| {
                    if this.screen == Screen::SignIn && !this.signing_in && !filled.0.is_empty() {
                        this.username.update(cx, |u, cx| u.set_text(&filled.0, cx));
                    }
                },
            ),
            cx.subscribe_in(&password, window, |this, _, _: &Submitted, window, cx| {
                window.dismiss_virtual_keyboard();
                this.sign_in(cx)
            }),
        ];
        let mut app = HngApp {
            #[cfg(target_os = "android")]
            equipment: None,
            #[cfg(any(target_os = "android", target_os = "ios"))]
            viewport: (0., 0.),
            screen: Screen::Loading,
            hub: None,
            hub_name: "".into(),
            login: None,
            problems: Problems::load(),
            reporting: false,
            found: Vec::new(),
            picker_memory: Default::default(),
            searching: false,
            search_error: None,
            address,
            connect_error: None,
            username,
            password,
            signing_in: false,
            #[cfg(target_vendor = "apple")]
            password_request: None,
            login_locked: false,
            sign_in_error: None,
            access_generation: 0,
            temporary_login: false,
            activities: Vec::new(),
            devices: Vec::new(),
            current: CurrentActivity::default(),
            activity_revision: 0,
            sleep_until: None,
            device_states: HashMap::new(),
            now_players: HashMap::new(),
            reported: hub::NowPlaying::default(),
            now: now_playing_screen::NowPlayingScreen::new(),
            loaded: false,
            remote_error: None,
            pending: None,
            target: None,
            steps: Vec::new(),
            keymap: Keymap::default(),
            remote_map: None,
            help: None,
            confirm: None,
            sender: None,
            armed: None,
            held: None,
            last_sent: None,
            sent_at: Instant::now(),
            #[cfg(not(target_os = "android"))]
            phone_room: 0.,
            sheet: None,
            sheet_pull: 0.,
            page_scroll: Default::default(),
            side_scroll: Default::default(),
            pull_from: Default::default(),
            snack: None,
            link: Link::Connecting,
            mode: Mode::Buttons,
            focus: cx.focus_handle(),
            tv_text,
            typed: String::new(),
            touch: Default::default(),
            epoch: Instant::now(),
            coast: None,
            swiping: None,
            device_page: None,
            home_open: false,
            home: Default::default(),
            tab: Tab::Activity,
            after_start: None,
            plugins: plugin_screen::Plugins::new(cx),
            hubs: hubs_screen::HubsState::new(),
            remotes: remotes_screen::RemotesScreen::new(),
            live: None,
            tasks: Vec::new(),
            snack_timer: None,
            _subscriptions: subscriptions,
        };
        #[cfg(target_os = "android")]
        cx.spawn(async move |this, cx| {
            for second in 0_u64.. {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let tick = this.update(cx, |this, cx| {
                    cx.set_reduce_motion(crate::haptics::reduce_motion());
                    let said = this.last_sent.is_some()
                        && this.sent_at.elapsed() >= Duration::from_secs(5);
                    if said {
                        this.last_sent = None;
                    }
                    this.now_playing_tick(cx);
                    // The bar of what plays moves on.
                    if said || second % 5 == 0 && this.playing_card_shown() {
                        cx.notify();
                    }
                });
                if tick.is_err() {
                    return;
                }
            }
        })
        .detach();
        // Not among `tasks`, which end with the Hub: a list of Hubs left open rests too.
        #[cfg(not(target_os = "android"))]
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let tick = this.update(cx, |this, cx| {
                    #[cfg(target_os = "ios")]
                    cx.set_reduce_motion(crate::haptics::reduce_motion());
                    if this.last_sent.is_some() && this.sent_at.elapsed() >= Duration::from_secs(5) {
                        this.last_sent = None;
                        cx.notify();
                    }
                    if this.phone_card_moves() {
                        cx.notify();
                    }
                    this.now_playing_tick(cx)
                });
                if tick.is_err() {
                    return;
                }
            }
        })
        .detach();
        #[cfg(all(target_os = "ios", target_abi = "sim", debug_assertions))]
        if app.preview_login(cx) || app.preview_plugins(cx) {
            return app;
        }
        #[cfg(all(target_os = "ios", target_abi = "sim", debug_assertions))]
        if std::env::var_os("HNG_LIBRARY_PREVIEW").is_some() {
            // macos-companion/Tests/fixture.py only. Never read saved Hubs or use a real login.
            app.hub = Some(Hub::new("http://127.0.0.1:18189", None));
            app.screen = Screen::Remote;
            app.home_open = true;
            app.tasks.push(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(600))
                    .await;
                let _ = this.update(cx, |this, cx| this.open_library(cx));
            }));
            return app;
        }
        app.show_hubs(cx);
        app
    }

    /// Stops what follows the Hub: the event stream, the key sender, held keys.
    fn leave_remote(&mut self) {
        // Another Hub may come next, and its activities are its own.
        self.leave_now_playing();
        self.reported = hub::NowPlaying::default();
        self.now_players.clear();
        self.sleep_until = None;
        self.after_start = None;
        self.pending = None;
        self.swiping = None;
        self.coast = None;
        self.live = None;
        self.tasks.clear();
        self.sender = None;
        self.held = None;
        self.armed = None;
        self.sheet = None;
        self.link = Link::Connecting;
    }

    // ---- Finding Hubs (the Hubs screen is `hubs_screen.rs`) -------------------------------------

    fn search(&mut self, cx: &mut Context<Self>) {
        if self.searching {
            return;
        }
        self.found.clear();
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
                    Ok(hubs) => {
                        this.picker_memory.reconcile(&hubs);
                        this.found = hubs;
                    }
                    Err(e) => this.search_error = Some(e),
                }
                cx.notify();
            })
            .ok();
            cx.background_executor().timer(discovery::FRESH).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    fn connect_typed(&mut self, cx: &mut Context<Self>) {
        if self.screen != Screen::Hubs {
            return;
        }
        let typed = self.address.read(cx).text();
        match hub::normalize_origin(&typed) {
            Some(origin) => self.open_hub(origin, None, cx),
            None => {
                self.connect_error = Some("Enter a local Hub address, such as 192.168.1.50.".into());
                cx.notify();
            }
        }
    }

    /// Opens a Hub: uses its saved token, and asks the Hub whether that is enough.
    fn open_hub(&mut self, origin: String, name: Option<String>, cx: &mut Context<Self>) {
        if self.screen != Screen::Hubs
            && !(self.screen == Screen::SignIn && self.login_locked && !self.signing_in)
        {
            return;
        }
        let saved_name = store::saved_hubs()
            .into_iter()
            .find(|h| h.origin == origin)
            .map(|h| h.name);
        let given = name.clone();
        self.hub_name = name
            .or(saved_name)
            .unwrap_or_else(|| store::shown_address(&origin))
            .into();

        self.password.update(cx, |p, cx| p.set_text("", cx));
        self.screen = Screen::Loading;
        self.access_generation += 1;
        let generation = self.access_generation;
        self.connect_error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let address = origin.clone();
            let result = cx
                .background_spawn(async move {
                    let login = store::load_login(&address)?;
                    let hub = Hub::new(&address, login.as_ref().map(|l| l.token.clone()));
                    #[cfg(target_os = "android")]
                    if let Some(unit) = login.as_ref().and_then(|l| l.unit.as_deref()) {
                        hub.check_unit(Some(unit)).map_err(|e| e.to_string())?;
                    }
                    let me = hub.me().and_then(|me| {
                        if me.verified()
                            && let Some(unit) = login.as_ref().and_then(|v| v.unit.as_ref())
                            && hub.get("/api/status")?["hub_id"].as_str() != Some(unit.as_str())
                        {
                            return Err(HubError::Bad(
                                "Hub identity changed. Select your Hub again.".into(),
                            ));
                        }
                        Ok(me)
                    });
                    Ok::<_, String>((hub, login, me))
                })
                .await;
            this.update(cx, |this, cx| {
                if this.access_generation != generation || this.screen != Screen::Loading {
                    return;
                }
                this.temporary_login = false;
                let Ok((hub, login, me)) = result else {
                    this.hub = Some(Hub::new(&origin, None));
                    this.show_sign_in(cx);
                    this.login_locked = true;
                    return;
                };
                this.hub = Some(hub);
                this.login = login;
                match me {
                    Ok(me) if me.verified() || (!me.auth_enabled && this.login.is_none()) => {
                        if let Some(login) = this.login.as_mut() {
                            if let Some(unit) = &login.unit {
                                store::bind(&origin, unit);
                            }
                            login.policy = me.lifecycle;
                            login.role = me.role.unwrap_or_else(|| "user".into());
                        }
                        store::save_hub(Some(&origin));
                        store::remember_hub(&origin, given.as_deref());
                        this.hub_opened(cx);
                    }
                    Ok(_) | Err(HubError::Unauthorized) => {
                        store::save_hub(Some(&origin));
                        store::remember_hub(&origin, given.as_deref());
                        if this.login.is_some() {
                            this.session_rejected(cx);
                        } else {
                            this.show_sign_in(cx);
                        }
                    }
                    Err(e) => {
                        announce_status(&e);
                        this.note_problem(
                            &format!("Couldn't connect: {e}"),
                            format!("GET {origin}/api/auth/me\n{e:?}"),
                        );
                        this.connect_error = Some(format!("{}: {e}", store::shown_address(&origin)));
                        this.show_hubs(cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn choose_another_hub(&mut self, cx: &mut Context<Self>) {
        if !self.signing_in {
            self.show_hubs(cx);
        }
    }

    // ---- Sign in --------------------------------------------------------------------------------

    fn session_rejected(&mut self, cx: &mut Context<Self>) {
        if let Some(hub) = &self.hub {
            // Only evict an explicitly rejected bearer. A malformed or incomplete
            // account response is not proof that a saved login has expired.
            let confirmed = hub.rejected();
            hub.reject();
            // A session-only login may have failed to replace an older saved grant.
            if confirmed
                && !self.temporary_login
                && let Some(rejected) = hub.token()
                && self
                    .login
                    .as_ref()
                    .is_some_and(|saved| saved.token == rejected)
            {
                let origin = hub.origin.clone();
                #[cfg(target_os = "android")]
                let rejected = rejected.to_owned();
                cx.background_spawn(async move {
                    #[cfg(target_os = "android")]
                    store::forget_rejected(&origin, &rejected);
                    #[cfg(not(target_os = "android"))]
                    store::forget_login(&origin);
                }).detach();
            }
        }
        self.remotes.stop();
        self.show_sign_in(cx);
        self.sign_in_error = Some(HubError::Unauthorized.to_string());
        announce_status(&HubError::Unauthorized);
    }

    fn show_sign_in(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "android")]
        { self.equipment = None; }
        self.signing_in = false;
        self.access_generation += 1;
        self.leave_remote();
        self.home = Default::default();
        self.loaded = false;
        self.home_open = false;
        self.login_locked = false;
        self.screen = Screen::SignIn;
        self.username.update(cx, |u, cx| u.set_text("admin", cx));
        self.sign_in_error = None;
        self.password.update(cx, |p, cx| p.set_text("", cx));
        cx.notify();
    }

    fn sign_in(&mut self, cx: &mut Context<Self>) {
        self.submit_login(!cfg!(feature = "manual-hub-selection"), cx);
    }

    fn submit_login(&mut self, remember: bool, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        if self.signing_in || self.screen != Screen::SignIn {
            return;
        }
        let username = self.username.read(cx).text().trim().to_string();
        let password = self.password.read(cx).text();
        if !hng_plugins::text::valid_username(&username) {
            self.sign_in_error = Some("Use 1–63 letters, digits or _.@+- for the username.".into());
            cx.notify();
            return;
        }
        if password.is_empty() {
            self.sign_in_error = Some("Enter your username and password.".into());
            cx.notify();
            return;
        }
        self.signing_in = true;
        self.access_generation += 1;
        let generation = self.access_generation;
        #[cfg(target_vendor = "apple")]
        self.password_request.take();
        self.sign_in_error = None;
        cx.notify();
        let name = hub::token_name(&store::device_name(), &store::today());
        let previous = self.login.clone();
        self.tasks.push(cx.spawn(async move |this, cx| {
            let attempt = hub.clone();
            let mut result = cx
                .background_spawn(async move {
                    if remember && !cfg!(target_os = "android") {
                        attempt.sign_in(&username, &password, &name)
                    } else {
                        attempt.sign_in_once(&username, &password)
                    }
                })
                .await;
            let saved = if remember && let Ok(Some(login)) = &mut result {
                if this.update(cx, |this, _| this.access_generation == generation
                    && this.screen == Screen::SignIn).ok() != Some(true) {
                    let abandoned = login.clone();
                    cx.background_spawn(async move { let _ = hub.revoke(&abandoned); }).detach();
                    return;
                }
                let worker = hub.clone();
                let current = login.clone();
                let (active, saved) = cx.background_spawn(async move {
                    worker.persist_login(current)
                }).await;
                *login = active;
                saved
            } else {
                Ok(())
            };
            this.update(cx, |this, cx| {
                if this.access_generation != generation || this.screen != Screen::SignIn {
                    return;
                }
                this.signing_in = false;
                match result {
                    Ok(login) => {
                        this.temporary_login = !remember;
                        if let Err(e) = saved {
                            this.temporary_login = true;
                            log::warn!("could not keep the token: {e}");
                            this.show_snack(
                                if cfg!(target_os = "android") && e.contains("revocation") {
                                    "Signed in once. Check the Hub for an unused Android token."
                                } else { "Signed in for this session only. Couldn't save the login." },
                                false,
                                cx,
                            );
                        }
                        // A token from an earlier sign-in on this Hub is no longer needed.
                        if remember
                            && !this.temporary_login
                            && let Some(old) = previous
                            && !hub.rejected()
                        {
                            let h = hub.clone();
                            cx.background_spawn(async move {
                                let _ = h.revoke(&old);
                            })
                            .detach();
                        }
                        store::remember_hub(&hub.origin, Some(&this.hub_name));
                        this.hub = Some(hub.with_token(login.as_ref().map(|l| l.token.clone())));
                        this.login = login;
                        this.password.update(cx, |p, cx| p.set_text("", cx));
                        this.hub_opened(cx);
                    }
                    Err(HubError::Unauthorized) => {
                        this.sign_in_error = Some("Check your username and password.".into())
                    }
                    Err(e) => {
                        this.note_problem(
                            &format!("Couldn't sign in: {e}"),
                            format!("POST /api/auth/token\n{e:?}"),
                        );
                        announce_status(&e);
                        this.sign_in_error = Some(e.to_string())
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        let login = self.login.take();
        self.clear_access(hub, login, false, cx);
    }

    // Do not let a later sign-in race the deletion of a previous grant.
    fn clear_access(&mut self, hub: Hub, login: Option<StoredLogin>, forget: bool, cx: &mut Context<Self>) {
        let temporary = self.temporary_login;
        self.leave_remote();
        self.remotes.stop();
        self.hub = None;
        self.access_generation += 1;
        let generation = self.access_generation;
        self.screen = Screen::Loading;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let origin = hub.origin.clone();
            let removed = cx.background_spawn(async move {
                if forget { store::forget_hub(&origin) }
                else { temporary || store::forget_login(&origin) }
            }).await;
            let _ = this.update(cx, |this, cx| {
                if this.access_generation == generation {
                    if forget {
                        this.hub_name = "".into();
                        this.loaded = false;
                        this.show_hubs(cx);
                    } else {
                        this.hub = Some(hub.with_token(None));
                        this.show_sign_in(cx);
                    }
                    this.finish_sign_out(hub, login, removed, cx);
                } else if let Some(login) = login {
                    cx.background_spawn(async move { let _ = hub.revoke(&login); }).detach();
                }
            });
        }).detach();
    }

    fn finish_sign_out(
        &mut self,
        hub: Hub,
        login: Option<StoredLogin>,
        removed: bool,
        cx: &mut Context<Self>,
    ) {
        let generation = self.access_generation;
        let destination = self.screen;
        cx.spawn(async move |this, cx| {
            let confirmed = cx
                .background_spawn(
                    async move { login.is_none_or(|login| hub.revoke(&login).is_ok()) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                let Some(message) =
                    sign_out_warning(generation, this.access_generation, removed, confirmed)
                else {
                    return;
                };
                if this.screen != destination {
                    return;
                }
                match destination {
                    Screen::SignIn => this.sign_in_error = Some(message.into()),
                    Screen::Hubs => this.connect_error = Some(message.into()),
                    _ => return,
                }
                announce_message(message);
                cx.notify();
            });
        })
        .detach();
    }

    // ---- Remote: following the Hub --------------------------------------------------------------

    fn show_remote(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.leave_remote();
        self.screen = Screen::Remote;
        self.remote_error = None;
        // every way into a Hub lands on its home
        self.home_open = true;
        self.peek_update(cx);
        self.reload(true, cx);

        let (live, events) = live::follow(&hub);
        let (sender, failures) = Sender::new(hub.clone(), Some(live.outbox()));
        self.sender = Some(sender);
        self.tasks.push(cx.spawn(async move |this, cx| {
            while let Ok(failed) = failures.recv().await {
                let alive = this.update(cx, |this, cx| {
                    if failed.error == HubError::Unauthorized {
                        this.session_rejected(cx);
                    } else {
                        announce_status(&failed.error);
                        // It never went out, so the line above the keys must not say so.
                        this.last_sent = None;
                        this.problem(
                            format!("Couldn't send {}: {}", failed.command, failed.error),
                            format!(
                                "POST /api/ir-send device {} \"{}\" {:?}\n{:?}",
                                failed.device_id, failed.command, failed.action, failed.error
                            ),
                            cx,
                        );
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        }));

        self.live = Some(live);
        self.tasks.push(cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this
                    .update(cx, |this, cx| this.on_event(event, cx))
                    .is_err()
                {
                    return;
                }
            }
        }));

        // Without the event stream (an older Hub, or while it reconnects) the state is read every
        // 3 s instead, so the screen never stays wrong for long.
        self.tasks.push(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let Ok(hub) = this.update(cx, |this, cx| {
                    if let Some(deadline) = this.sleep_until {
                        if deadline <= Instant::now() {
                            this.sleep_until = None;
                        }
                        cx.notify();
                    }
                    (this.link != Link::Live)
                        .then(|| this.hub.clone())
                        .flatten()
                }) else {
                    return;
                };
                let Some(hub) = hub else { continue };
                let current = cx.background_spawn(async move { hub.current() }).await;
                if matches!(current, Err(HubError::Unauthorized)) {
                    let _ = this.update(cx, |this, cx| this.session_rejected(cx));
                    return;
                }
                if let Ok(current) = current {
                    let alive = this.update(cx, |this, cx| {
                        if this.link != Link::Live {
                            this.on_activity(current, cx);
                        }
                    });
                    if alive.is_err() {
                        return;
                    }
                }
            }
        }));
    }

    /// Reads the activities and devices (and, the first time, the current activity) again.
    fn reload(&mut self, with_current: bool, cx: &mut Context<Self>) {
        let revision = self.activity_revision;
        let Some(hub) = self.hub.clone() else { return };
        self.tasks.retain(|t| !t.is_ready());
        self.tasks.push(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let current = if with_current {
                        Some(hub.current()?)
                    } else {
                        None
                    };
                    // Without a setup every key is guessed, so its failure is not the screen's.
                    let map = match hub.remote_map() {
                        Err(HubError::Unauthorized) => return Err(HubError::Unauthorized),
                        other => other.ok().flatten(),
                    };
                    Ok::<_, HubError>((hub.activities()?, hub.devices()?, current, map))
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok((list, devices, current, map)) => {
                        this.activities = sorted_activities(list.activities);
                        this.devices = devices;
                        this.remote_map = map;
                        this.loaded = true;
                        this.remote_error = None;
                        if let Some(current) = current
                            && revision == this.activity_revision
                        {
                            this.on_activity(current, cx);
                        }
                        this.refresh_keymap();
                    }
                    Err(HubError::Unauthorized) => this.session_rejected(cx),
                    Err(e) => {
                        announce_status(&e);
                        this.note_problem(
                            &format!("Couldn't load the Hub's activities and devices: {e}"),
                            format!("GET /api/activities, /api/inventory\n{e:?}"),
                        );
                        this.remote_error = Some(e.to_string())
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Connected => {
                self.link = Link::Live;
                self.read_now_playing(cx);
            }
            Event::Disconnected => {
                // A new socket restores state, never gestures or a deferred favorite.
                self.after_start = None;
                self.held = None;
                self.armed = None;
                self.swiping = None;
                self.coast = None;
                self.pending = None;
                self.sleep_until = None;
                let since = Instant::now();
                self.link = Link::Lost(since);
                // The banner shows only once the link has been gone for 2 s.
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(2100))
                        .await;
                    this.update(cx, |this, cx| {
                        // Still lost when the banner shows: worth keeping.
                        if this.link == Link::Lost(since) {
                            let origin = this.hub.as_ref().map(|h| h.origin.clone());
                            this.note_problem(
                                "Lost the Hub's live connection",
                                format!(
                                    "WebSocket {}/ws closed or timed out; reconnecting",
                                    origin.unwrap_or_default()
                                ),
                            );
                        }
                        cx.notify()
                    })
                    .ok();
                })
                .detach();
            }
            Event::Unauthorized => return self.session_rejected(cx),
            Event::Forbidden => {
                self.link = Link::Connecting;
                let error = HubError::Status(403, String::new());
                announce_status(&error);
                self.show_snack(error.to_string(), true, cx);
            }
            Event::Refused {
                action,
                detail,
                what,
            } => {
                let message = match (action.as_str(), &what) {
                    ("send_command", Some(cmd)) => format!("Couldn't send {cmd}: {detail}"),
                    ("bt_text" | "bt_key", _) => format!("The Hub couldn't type that: {detail}"),
                    _ => format!("The Hub refused that: {detail}"),
                };
                if matches!(action.as_str(), "send_command" | "bt_text" | "bt_key") {
                    self.last_sent = None;
                }
                self.problem(
                    message,
                    format!(
                        "WebSocket {action} {}\n{detail}",
                        what.as_deref().unwrap_or_default()
                    ),
                    cx,
                );
            }
            Event::Activity(state) => self.on_activity(state, cx),
            Event::SleepTimer(timer) => {
                self.sleep_until = timer
                    .filter(|_| self.current.state == 2)
                    .and_then(|t| t.seconds_for(self.current.running_id()))
                    .map(|seconds| Instant::now() + Duration::from_secs(seconds));
            }
            Event::Progress(step) => self.on_progress(step),
            Event::NowPlaying(n) => self.now_playing_reported(n, cx),
            Event::Devices { states, full } => {
                if full {
                    self.device_states.clear();
                    self.now_players.clear();
                }
                for s in states {
                    match hub::NowPlaying::from_device(&s).filter(|_| !s.removed) {
                        Some(n) => self.now_players.insert(s.device.clone(), n),
                        None => self.now_players.remove(&s.device),
                    };
                    if s.removed {
                        self.device_states.remove(&s.device);
                    } else {
                        self.device_states.insert(s.device.clone(), s);
                    }
                }
            }
            Event::ConfigChanged => self.reload(false, cx),
            // the remotes screen follows these on its own connection
            Event::Remotes(_) => return,
        }
        cx.notify();
    }

    fn on_activity(&mut self, new: CurrentActivity, cx: &mut Context<Self>) {
        let busy = |s: i64| matches!(s, 1 | 3);
        if busy(new.state) && !busy(self.current.state) {
            self.steps.clear();
        }
        if busy(new.state) {
            if new.state == 3 {
                self.target = Some("-1".into());
            } else if let Some(p) = self.pending.clone().filter(|p| p != "-1") {
                self.target.get_or_insert(p);
            }
            self.pending = None;
        } else {
            self.target = None;
            let done = match self.pending.as_deref() {
                Some("-1") => new.state == 0,
                Some(id) => new.running_id() == Some(id),
                None => false,
            };
            if done {
                self.pending = None;
            }
        }
        let switched = new.running_id() != self.current.running_id();
        let started = new.state == 2 && (switched || self.current.state != 2);
        self.activity_revision = self.activity_revision.wrapping_add(1);
        self.current = new;
        if switched || self.current.state != 2 {
            self.sleep_until = None;
        }
        if switched {
            self.device_page = None;
            self.refresh_keymap();
            self.last_sent = None;
            self.held = None;
            if matches!(self.sheet, Some(Sheet::More | Sheet::Help | Sheet::Device)) {
                self.sheet = None;
            }
            self.help = None;
            self.confirm = None;
            self.coast = None;
            self.typed.clear();
            self.tv_text.update(cx, |t, cx| t.set_text("", cx));
            if let Some((activity, button)) = self.after_start.take() {
                if self.current.running_id() == Some(activity.as_str()) {
                    self.send_button(&button);
                } else if self.pending.as_deref() == Some(activity.as_str()) {
                    // still starting: keep it for when it runs
                    self.after_start = Some((activity, button));
                }
            }
        }
        self.now_playing_activity(started, cx);
        cx.notify();
    }

    // ---- Remote: Keyboard and Touchpad ----------------------------------------------------------

    /// The running activity's Bluetooth device, which text can be typed into: its address and name.
    fn bt_host(&self) -> Option<(String, String)> {
        let a = self.running_activity()?;
        let devices = activity_devices(a, &self.devices);
        let linked = devices.iter().filter(|d| !d.bdaddr.is_empty());
        let bluetooth = |d: &&Device| {
            let k = d.kind.to_ascii_lowercase();
            k.starts_with("bt") || k.contains("bluetooth")
        };
        let d = linked.clone().find(bluetooth).or(linked.clone().next())?;
        Some((d.bdaddr.clone(), d.name.clone()))
    }

    fn bt_send(&mut self, action: Value, cx: &mut Context<Self>) -> bool {
        let Some(live) = &self.live else { return false };
        match live.send(action.clone()) {
            Ok(()) => true,
            Err(e) => {
                self.problem(
                    format!("Couldn't type: {e}"),
                    format!("WebSocket {action}\n{e}"),
                    cx,
                );
                false
            }
        }
    }

    fn bt_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some((target, _)) = self.bt_host() else {
            return false;
        };
        self.bt_send(
            serde_json::json!({"action": "bt_key", "key": key, "keyAction": "tap", "target": target}),
            cx,
        )
    }

    /// The field changed: send the TV the difference.
    fn tv_text_edited(&mut self, cx: &mut Context<Self>) {
        let Some((target, name)) = self.bt_host() else {
            return;
        };
        let now = self.tv_text.read(cx).committed_text();
        let typed = typing::diff(&self.typed, &now);
        if typed == typing::Typed::default() {
            return;
        }
        for _ in 0..typed.backspaces {
            if !self.bt_key("backspace", cx) {
                return;
            }
        }
        for chunk in typing::chunks(&typed.text) {
            let action = serde_json::json!({"action": "bt_text", "text": chunk, "target": target});
            if !self.bt_send(action, cx) {
                return;
            }
        }
        self.typed = now;
        self.sent_at = Instant::now();
        self.last_sent = Some(format!("Typing into {name}").into());
        cx.notify();
    }

    /// Return: Enter on the TV, and a fresh field for what comes next.
    fn tv_enter(&mut self, cx: &mut Context<Self>) {
        // Whatever the field still composes goes first.
        self.tv_text_edited(cx);
        if self.bt_key("enter", cx) {
            self.typed.clear();
            self.tv_text.update(cx, |t, cx| t.set_text("", cx));
            self.sent_at = Instant::now();
            self.last_sent = Some("Enter".into());
            cx.notify();
        }
    }

    /// Deletes everything this field typed, on the TV too.
    fn tv_clear(&mut self, cx: &mut Context<Self>) {
        self.tv_text.update(cx, |t, cx| t.set_text("", cx));
        self.tv_text_edited(cx);
    }

    fn set_mode(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode;
        self.coast = None;
        self.swiping = None;
        if mode == Mode::Keyboard {
            let handle = self.tv_text.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        } else {
            window.blur(cx);
        }
        cx.notify();
    }

    fn on_gesture(&mut self, gesture: Gesture, cx: &mut Context<Self>) {
        self.now_playing_touched();
        let key = |d: Dir| match d {
            Dir::Up => Key::Up,
            Dir::Down => Key::Down,
            Dir::Left => Key::Left,
            Dir::Right => Key::Right,
        };
        match gesture {
            Gesture::Step(d) => {
                self.coast = None;
                self.pad_tap(key(d));
            }
            Gesture::Touch => self.coast = None,
            Gesture::Tap if self.shown_mode() == Mode::Gestures => self.pad_tap(Key::Tap),
            Gesture::Tap => {
                self.coast = None;
                self.pad_tap(Key::Select);
            }
            Gesture::Swipe(d) => {
                let k = match d {
                    Dir::Up => Key::SwipeUp,
                    Dir::Down => Key::SwipeDown,
                    Dir::Left => Key::SwipeLeft,
                    Dir::Right => Key::SwipeRight,
                };
                self.swiping = Some(d);
                // Down now, held while the finger stays (the Hub repeats it), up at the lift.
                self.key_down(k, cx);
            }
            Gesture::Lift => {
                self.swiping = None;
                if let Some(k) = self.held.as_ref().map(|h| h.key) {
                    self.key_up(k, true, cx);
                }
            }
            Gesture::Coast(d, n) => {
                let k = key(d);
                // Further presses, slowing down, as the focus glides on.
                self.coast = Some(cx.spawn(async move |this, cx| {
                    for i in 0..n {
                        let gap = 70 + 25 * u64::from(i);
                        cx.background_executor()
                            .timer(Duration::from_millis(gap))
                            .await;
                        if this.update(cx, |this, _| this.pad_tap(k)).is_err() {
                            return;
                        }
                    }
                }));
            }
        }
        cx.notify();
    }

    fn pad_tap(&mut self, key: Key) {
        if let Some(binding) = self.keymap.binding(key) {
            haptics::tap();
            self.send_tap(&binding);
        }
    }

    fn on_progress(&mut self, step: Progress) {
        if step.step <= 1 && !self.steps.is_empty() {
            self.steps.clear();
        }
        self.target = Some(if step.state == 3 {
            "-1".to_string()
        } else {
            step.activity.clone()
        });
        match self.steps.iter_mut().find(|s| s.step == step.step) {
            Some(s) => *s = step,
            None => self.steps.push(step),
        }
    }

    fn running_activity(&self) -> Option<&Activity> {
        let id = self.current.running_id()?;
        self.activities.iter().find(|a| a.id == id)
    }

    fn activity_name(&self, id: &str) -> Option<String> {
        self.activities
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.name.clone())
    }

    /// The device of the open device page: one of the running activity's (the Activity tab) or
    /// any device (the Devices tab).
    fn page_device(&self) -> Option<Device> {
        let id = self.device_page.as_deref()?;
        if self.tab == Tab::Activity {
            let activity = self.running_activity()?;
            return activity_devices(activity, &self.devices)
                .into_iter()
                .find(|d| d.id == id);
        }
        self.devices.iter().find(|d| d.id == id).cloned()
    }

    fn open_device_page(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        haptics::tap();
        self.device_page = id;
        self.refresh_keymap();
        self.confirm = None;
        self.coast = None;
        self.last_sent = None;
        cx.notify();
    }

    /// The activity, then each of its devices: picking one points the remote at that device.
    fn device_row(&self, devices: &[Device], cx: &mut Context<Self>) -> Div {
        let open = self.page_device().map(|d| d.id);
        let chip = |id: SharedString, label: String, on: bool| {
            div()
                .id(id)
                .children(crate::platform_actions::control(
                    if label.is_empty() { "Activity controls" } else { &label },
                    if on { crate::platform_actions::Control::Selected }
                    else { crate::platform_actions::Control::Button },
                ))
                .h(px(if cfg!(target_os = "android") && !self.short_panel() { 42. } else { 36. }))
                .px_3()
                .when(self.compact_remote(), |d| d.px_1p5())
                .flex()
                .items_center()
                .rounded_full()
                .text_size(px(if self.short_panel() { 12. } else { size::SUBTITLE }))
                .whitespace_nowrap()
                .map(|d| {
                    if on {
                        d.bg(theme::accent_container())
                            .text_color(theme::on_accent_container())
                            .font_weight(FontWeight::MEDIUM)
                    } else {
                        d.bg(theme::card())
                            .border_1()
                            .border_color(theme::border())
                            .text_color(theme::muted())
                    }
                })
                .active(|s| s.opacity(0.7))
                .child(div().min_w_0().truncate().child(label))
        };
        let activity_on = open.is_none();
        let activity_icon = self
            .running_activity()
            .map(ui::activity_icon)
            .unwrap_or("tv");
        let mut row = div().flex().flex_none().gap_1p5().child(
            chip("page-activity".into(), String::new(), activity_on)
                .px_2p5()
                .child(ui::icon(
                    activity_icon,
                    20.,
                    if activity_on {
                        theme::on_accent_container()
                    } else {
                        theme::muted()
                    },
                ))
                .on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.open_device_page(None, cx)),
                ),
        );
        for d in devices {
            let id = d.id.clone();
            row = row.child(
                chip(
                    format!("page-{}", d.id).into(),
                    crate::profiles::chip_name(&d.name),
                    open.as_deref() == Some(d.id.as_str()),
                )
                .flex_none()
                // Two fit beside the activity's icon, so that long names don't push the keys down.
                .when(cfg!(target_os = "android"), |d| d.max_w(gpui::relative(0.42)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let again = this.device_page.as_deref() == Some(id.as_str());
                    this.open_device_page((!again).then(|| id.clone()), cx)
                })),
            );
        }
        // The Android backend cannot pan a nested horizontal list by touch.
        // Wrap instead so every device is also reachable with a controller.
        if cfg!(target_os = "android") {
            return row.w_full().flex_wrap().when(self.compact_remote(), |d| d.gap_1());
        }
        // One line that scrolls sideways when the names do not fit.
        div().child(div().id("device-row").overflow_x_scroll().child(row))
    }

    fn command_chip(
        &self,
        device: &Device,
        i: usize,
        command: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let binding = Binding {
            device_id: device.id.clone(),
            device_name: device.name.clone(),
            command: command.clone(),
            from_setup: true,
        };
        div()
            .id(SharedString::from(format!("cmd-{}-{i}", device.id)))
            .children(crate::platform_actions::control(&command, crate::platform_actions::Control::Button))
            .flex_none()
            .h(px(44.))
            .px_4()
            .flex()
            .items_center()
            .rounded(px(14.))
            .bg(theme::card())
            .text_size(px(size::SUBTITLE))
            .whitespace_nowrap()
            .active(|s| s.bg(theme::key_raised()))
            .child(crate::profiles::spaced(&command))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                haptics::tap();
                this.send_tap(&binding);
                cx.notify();
            }))
    }

    fn refresh_keymap(&mut self) {
        if let Some(device) = self.page_device() {
            let setup = self
                .remote_map
                .as_ref()
                .map(|m| Setup::for_device(m, &device.id))
                .unwrap_or_default();
            self.keymap = Keymap::new(std::slice::from_ref(&device), &self.devices, setup);
            return;
        }
        self.keymap = match self.running_activity() {
            Some(a) => {
                let setup = self
                    .remote_map
                    .as_ref()
                    .map(|m| Setup::for_activity(m, &a.id))
                    .unwrap_or_default();
                Keymap::new(&activity_devices(a, &self.devices), &self.devices, setup)
            }
            None => Keymap::default(),
        };
    }

    fn show_snack(&mut self, text: impl Into<SharedString>, error: bool, cx: &mut Context<Self>) {
        self.snack = Some(Snack {
            text: text.into(),
            error,
            problem: None,
        });
        // 4 s for information, 8 s for an error (docs/UI_DESIGN.md 8).
        let shown = Duration::from_secs(if error { 8 } else { 4 });
        self.snack_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(shown).await;
            this.update(cx, |this, cx| {
                this.snack = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Keeps a problem and shows it as an error message with a Copy button.
    fn problem(&mut self, what: String, detail: String, cx: &mut Context<Self>) {
        let problem = self.problems.record(what.clone(), detail);
        self.show_snack(what, true, cx);
        if let Some(snack) = &mut self.snack {
            snack.problem = Some(problem);
        }
    }

    /// Keeps a problem shown elsewhere (an error under a form, a screen that could not load).
    fn note_problem(&mut self, what: &str, detail: String) {
        self.problems.record(what, detail);
    }

    /// Who and where, for a copied problem or report.
    fn report_context(&self) -> Vec<(&'static str, String)> {
        let running = self
            .running_activity()
            .map(|a| format!("{} ({})", a.name, a.id))
            .unwrap_or_else(|| "nothing".into());
        let build = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        vec![
            (
                "App",
                format!("hng-gpui {} ({build})", env!("CARGO_PKG_VERSION")),
            ),
            (
                "System",
                format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            ),
            (
                "Hub",
                self.hub
                    .as_ref()
                    .map(|h| h.origin.clone())
                    .unwrap_or_else(|| "none".into()),
            ),
            (
                "Signed in",
                match &self.login {
                    Some(l) => format!("{} ({})", l.username, l.role),
                    None => "no sign-in".into(),
                },
            ),
            (
                "Live link",
                match self.link {
                    Link::Live => "live".into(),
                    Link::Connecting => "connecting".into(),
                    Link::Lost(at) => format!("lost {} s ago", at.elapsed().as_secs()),
                },
            ),
            ("Running", running),
            (
                "Remote setup",
                if self.remote_map.is_some() {
                    "read from the Hub"
                } else {
                    "none (keys guessed)"
                }
                .into(),
            ),
        ]
    }

    /// Copies one problem, with the context lines, to the clipboard.
    fn copy_problem(&mut self, problem: &Problem, cx: &mut Context<Self>) {
        let mut text: String = self
            .report_context()
            .into_iter()
            .map(|(k, v)| format!("{k}: {v}\n"))
            .collect();
        text.push('\n');
        text.push_str(&problem.text());
        text.push('\n');
        if !crate::platform_actions::copy(cx, text) {
            self.show_snack("Clipboard unavailable.", true, cx);
            return;
        }
        self.show_snack("Copied the problem", false, cx);
    }

    /// Copies the whole report: context, every problem kept, and the end of the Hub's log when
    /// this login may read it.
    fn copy_report(&mut self, cx: &mut Context<Self>) {
        if self.reporting {
            return;
        }
        self.reporting = true;
        cx.notify();
        let hub = self.hub.clone();
        cx.spawn(async move |this, cx| {
            let log = match hub {
                Some(hub) => cx
                    .background_spawn(async move { hub.logs("daemon").ok() })
                    .await
                    .map(|l| problems::tail(&l, 80)),
                None => None,
            };
            this.update(cx, |this, cx| {
                this.reporting = false;
                let report = this.problems.report(&this.report_context(), log.as_deref());
                if !crate::platform_actions::copy(cx, report) {
                    this.show_snack("Clipboard unavailable.", true, cx);
                    return;
                }
                this.show_snack(
                    if log.is_some() {
                        "Copied the report, with the end of the Hub's log"
                    } else {
                        "Copied the report"
                    },
                    false,
                    cx,
                );
            })
            .ok();
        })
        .detach();
    }

    /// An error under a form or on a screen, with Copy for the problem kept with it.
    fn error_row(&self, text: String, cx: &mut Context<Self>) -> Div {
        // The message wraps between the icon and Copy and is clipped to its column: TestFlight
        // build 19 painted it on one line past the screen's edge.
        div()
            .children(crate::platform_actions::control(&text, crate::platform_actions::Control::Text))
            .flex()
            .items_start()
            .gap_2()
            .text_size(px(size::BODY))
            .text_color(theme::error())
            .child(div().flex_none().pt_0p5().child(ui::icon("alert", 18., theme::error())))
            .child(div().flex_1().min_w_0().overflow_hidden().child(text))
            .when_some(self.problems.latest().cloned(), |d, p| {
                d.child(copy_chip("copy-error").text_color(theme::text()).child("Copy").on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.copy_problem(&p, cx)),
                ))
            })
    }

    // ---- Remote: doing things -------------------------------------------------------------------

    fn start_activity(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.sheet = None;
        self.pending = Some(id.clone());
        self.steps.clear();
        cx.notify();
        self.run(cx, "Couldn't start the activity", move || hub.start(&id));
    }

    fn power_off(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        self.sheet = None;
        self.pending = Some("-1".into());
        self.steps.clear();
        cx.notify();
        self.run(cx, "Couldn't turn off", move || hub.power_off());
    }

    fn run(
        &mut self,
        cx: &mut Context<Self>,
        what: &'static str,
        call: impl FnOnce() -> Result<(), HubError> + Send + 'static,
    ) {
        self.tasks.retain(|t| !t.is_ready());
        self.tasks.push(cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { call() }).await;
            if let Err(e) = result {
                this.update(cx, |this, cx| {
                    this.pending = None;
                    if e == HubError::Unauthorized {
                        this.session_rejected(cx);
                    } else {
                        announce_status(&e);
                        this.after_start = None;
                        this.problem(format!("{what}: {e}"), format!("{e:?}"), cx);
                    }
                })
                .ok();
            }
        }));
    }

    fn note_sent(&mut self, binding: &Binding) {
        self.sent_at = Instant::now();
        self.last_sent = Some(
            format!("{} · {}", binding.device_name, crate::profiles::spaced(&binding.command)).into(),
        );
    }

    /// A Mac (or iPad) keyboard key, while the remote has focus. Keys that repeat go down and up
    /// with the key; the others send on the way up, as a touch does.
    fn hardware_key(
        &mut self,
        keystroke: &gpui::Keystroke,
        down: bool,
        held: bool,
        cx: &mut Context<Self>,
    ) {
        #[cfg(target_os = "ios")]
        log::debug!("key {} {}", keystroke.key, if down { "down" } else { "up" });
        #[cfg(not(target_os = "android"))]
        if self.sheet.is_some() && keystroke.key == "escape" {
            if down {
                self.sheet = None;
                cx.notify();
            }
            return;
        }
        #[cfg(not(target_os = "android"))]
        let covered = self.home_open && !self.now_playing_shown();
        #[cfg(target_os = "android")]
        let covered = self.home_open
            && !self.now_playing_shown()
            && (!self.dual_pane() || self.carousel_shown());
        if self.screen != Screen::Remote || self.sheet.is_some() || covered || held {
            return;
        }
        #[cfg(target_os = "android")]
        if keystroke.key == "escape" {
            if down { self.android_back(cx); }
            return;
        }
        let Some(key) = keyboard_key(keystroke) else {
            return;
        };
        if down {
            self.key_down(key, cx);
        } else {
            self.key_up(key, true, cx);
        }
    }

    /// A key touched: volume, channel and the arrows start at once and repeat while held; the
    /// others wait for the lift (docs/UI_DESIGN.md 10.1).
    fn key_down(&mut self, key: Key, cx: &mut Context<Self>) {
        // A key held or tapped by touch reaches the app here first, not as a mouse press.
        self.now_playing_touched();
        let Some(binding) = self.keymap.binding(key) else {
            return;
        };
        haptics::tap();
        if !key.repeats() {
            self.armed = Some(key);
            return;
        }
        self.release_held();
        let Some(sender) = &self.sender else { return };
        sender.send(&binding.device_id, &binding.command, KeyAction::Press);
        self.note_sent(&binding);
        // The Hub stops repeating after 600 ms without a hold; one every 250 ms keeps it going.
        // A lift that never arrives (the app sent to the background) ends it after 30 s.
        let heartbeat = cx.spawn(async move |this, cx| {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(30) {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let still = this.update(cx, |this, _| match (&this.held, &this.sender) {
                    (Some(held), Some(sender)) if held.key == key => {
                        let b = &held.binding;
                        sender.send(&b.device_id, &b.command, KeyAction::Hold);
                        true
                    }
                    _ => false,
                });
                if !matches!(still, Ok(true)) {
                    return;
                }
            }
            this.update(cx, |this, _| this.release_held()).ok();
        });
        self.held = Some(Held {
            key,
            binding,
            _heartbeat: heartbeat,
        });
        cx.notify();
    }

    /// A finger lifted, on the key (`inside`) or after sliding off it.
    fn key_up(&mut self, key: Key, inside: bool, cx: &mut Context<Self>) {
        if self.held.as_ref().is_some_and(|h| h.key == key) {
            self.release_held();
            cx.notify();
        }
        if self.armed == Some(key) {
            self.armed = None;
            if inside && let Some(binding) = self.keymap.binding(key) {
                self.send_tap(&binding);
            }
            cx.notify();
        }
    }

    fn release_held(&mut self) {
        if let (Some(held), Some(sender)) = (self.held.take(), &self.sender) {
            let b = &held.binding;
            sender.send(&b.device_id, &b.command, KeyAction::Release);
        }
    }

    fn send_tap(&mut self, binding: &Binding) {
        if let Some(sender) = &self.sender {
            sender.send(&binding.device_id, &binding.command, KeyAction::Tap);
            self.note_sent(binding);
        }
    }

    fn open_sheet(&mut self, sheet: Sheet, cx: &mut Context<Self>) {
        self.sheet = Some(sheet);
        self.sheet_pull = 0.;
        cx.notify();
    }

    // ---- Views: Remote --------------------------------------------------------------------------

    /// Whether an activity is starting or everything is going off.
    fn switching(&self) -> bool {
        matches!(self.current.state, 1 | 3) || self.pending.is_some()
    }

    fn remote_view(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        if !self.loaded {
            return match self.remote_error.clone() {
                Some(e) => {
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(self.error_row(e, cx))
                        .child(ui::button("retry", "Try again", Tone::Tonal).on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.reload(true, cx)),
                        ))
                        .into_any_element()
                }
                None => div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_8()
                    .pt_12()
                    .child(ui::pulse("remote", 72., 0x163953, 0x76d5ff))
                    .child(ui::subtitle("Loading…"))
                    .into_any_element(),
            };
        }
        if self.switching() {
            self.transition_view()
        } else if self.running_activity().is_some() {
            self.running_view(width, cx)
        } else {
            self.off_view()
        }
    }

    fn activity_card(&self, a: &Activity, i: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let devices: Vec<String> = activity_devices(a, &self.devices)
            .into_iter()
            .map(|d| d.name)
            .collect();
        let id = a.id.clone();
        row(("activity", i), i > 0)
            .child(activity_cards::small(self.scene_of(&a.id).unwrap_or("living"), 52.))
            .child(row_text(
                a.name.clone(),
                if devices.is_empty() {
                    "No devices".to_string()
                } else {
                    devices.join(" · ")
                },
            ))
            .child(ui::icon("play", 18., theme::muted()))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.start_activity(id.clone(), cx)),
            )
    }

    /// 7.1: nothing running. The carousel takes the place of this page (`carousel.rs`) unless
    /// there is nothing to pick.
    fn off_view(&self) -> AnyElement {
        ui::empty("tv", "Everything’s off", "Pick an activity to start.").into_any_element()
    }

    /// 7.2: starting or stopping, with the steps as the Hub runs them.
    fn transition_view(&mut self) -> AnyElement {
        let target = self.target.clone().or_else(|| self.pending.clone());
        let stopping = target.as_deref() == Some("-1") || self.current.state == 3;
        let name = if stopping {
            self.running_activity()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Everything".into())
        } else {
            target
                .as_deref()
                .and_then(|id| self.activity_name(id))
                .unwrap_or_else(|| "Switching".into())
        };
        let starting = target
            .as_deref()
            .filter(|_| !stopping)
            .and_then(|id| self.activities.iter().find(|a| a.id == id));
        let scene = starting.and_then(|a| self.scene_of(&a.id));
        let icon = starting.map(ui::activity_icon);
        let (tint, accent) = icon.map_or((0x3a1a26, 0xfda4af), theme::activity_colours);
        let total = self.steps.iter().map(|s| s.total).max().unwrap_or(0);
        let done = self.steps.iter().map(|s| s.step).max().unwrap_or(0);
        let fraction = if total > 0 {
            done as f32 / total as f32
        } else {
            0.
        };
        let queued = self
            .current
            .queued
            .as_deref()
            .filter(|q| Some(*q) != target.as_deref())
            .map(|q| match q {
                "-1" => "Next: Turn off".to_string(),
                id => format!(
                    "Next: {}",
                    self.activity_name(id).unwrap_or_else(|| id.to_string())
                ),
            });

        let mut steps = card();
        for (i, s) in self.steps.iter().enumerate() {
            let last = i + 1 == self.steps.len();
            let current = last && done < total && s.error.is_none();
            let mark = if s.error.is_some() {
                ui::icon("alert", 18., theme::error()).into_any_element()
            } else if current {
                div().size(px(18.)).flex().items_center().justify_center()
                    .child(ui::dot(gpui::rgb(accent).into())).into_any_element()
            } else {
                ui::icon("check", 18., theme::live()).into_any_element()
            };
            steps = steps.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .when(i > 0, |d| d.border_t_1().border_color(theme::border()))
                    .child(mark)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(size::BODY))
                            .text_color(if current { theme::text() } else { theme::muted() })
                            .child(if s.desc.is_empty() {
                                format!("Step {}", s.step)
                            } else {
                                s.desc.clone()
                            }),
                    )
                    .when(s.error.is_some(), |d| {
                        d.child(
                            div()
                                .text_size(px(size::CAPTION))
                                .text_color(theme::error())
                                .child("Not sent"),
                        )
                    }),
            );
        }

        let before = if total > 0 { done.saturating_sub(1) as f32 / total as f32 } else { 0. };
        // On an iPad in the middle of the page, as there is nothing else on it.
        let lowered = if crate::wall::is_ipad() { self.page_height() * 0.2 } else { 0. };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_5()
            .pt_8()
            .when(lowered > 0., |d| d.w_full().max_w(px(520.)).mx_auto().pt(px(lowered)))
            .child(match scene {
                Some(scene) => activity_cards::starting(scene),
                None => ui::pulse("power", 96., tint, accent),
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .pt_4()
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .text_size(px(size::SCREEN_TITLE))
                            .line_height(px(36.))
                            .font_weight(FontWeight::BOLD)
                            .child(name),
                    )
                    .child(ui::subtitle(if stopping { "Turning off…" } else { "Starting…" }))
                    .with_animation(
                        "starting-name",
                        Animation::new(Duration::from_millis(420)).with_easing(ease_out_quint()),
                        |el, t| el.relative().top(px(14. * (1. - t))).opacity(t),
                    ),
            )
            // Without steps from the Hub there is nothing to measure, and the rings say enough.
            .when(total > 0, |d| d.child(
                div().h(px(6.)).w(px(220.)).rounded_full().bg(theme::key()).child(
                    div()
                        .h_full()
                        .rounded_full()
                        .bg(gpui::rgb(accent))
                        .with_animation(
                            ("progress", done as usize),
                            Animation::new(Duration::from_millis(450)).with_easing(ease_out_quint()),
                            move |el, t| {
                                el.w(gpui::relative((before + (fraction - before) * t).max(0.04)))
                            },
                        ),
                ),
            ))
            .when(!self.steps.is_empty(), |d| d.child(steps.w_full().mt_2()))
            .when_some(queued, |d, q| d.child(ui::subtitle(q)))
            .into_any_element()
    }

    /// 7.3: the remote of the running activity.
    fn running_view(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(activity) = self.running_activity().cloned() else {
            return div().into_any_element();
        };
        let devices = activity_devices(&activity, &self.devices);
        let names: Vec<String> = devices.iter().map(|d| d.name.clone()).collect();

        // State strip: only what a source reports (docs/UI_DESIGN.md 9).
        let mut chips: Vec<(String, Hsla)> = Vec::new();
        if let Some(deadline) = self.sleep_until {
            let minutes = deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .div_ceil(60_000);
            if minutes > 0 {
                chips.push((format!("Sleep in {minutes} min"), theme::text()));
            }
        }
        for d in &devices {
            if let Some(s) = self.device_states.get(&d.id) {
                for (i, fact) in s.facts().into_iter().enumerate() {
                    let unknown = s.available == Some(false);
                    let text = if i == 0 {
                        format!("{} {}", short_name(&d.name), fact)
                    } else {
                        fact
                    };
                    chips.push((
                        text,
                        if unknown {
                            theme::warning()
                        } else {
                            theme::muted()
                        },
                    ));
                }
            }
        }

        // The state, one line under the title: what each source reports, in the warning colour
        // when the source cannot tell; faded without the event stream, as it may be old.
        let mut state_line = div()
            .flex()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(px(size::SUBTITLE))
            .when(self.link != Link::Live, |d| d.opacity(0.45));
        for (i, (text, colour)) in chips.iter().enumerate() {
            if i > 0 {
                state_line = state_line.child(div().text_color(theme::muted()).child(" · "));
            }
            state_line = state_line.child(div().text_color(*colour).child(text.clone()));
        }

        if self.modes_in_bar() && self.hub_lost() {
            state_line = div()
                .text_size(px(size::SUBTITLE))
                .text_color(theme::warning())
                .truncate()
                .child(RECONNECTING);
        }

        // With the device row below, the devices are named there.
        let row_shown = devices.len() > 1;
        let dot_colour = if self.link == Link::Live {
            theme::live()
        } else {
            theme::warning()
        };
        // Beside the sidebar, which has every activity, it is only a title.
        let roomy = self.roomy();
        let header =
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .id("switch")
                        .children(crate::platform_actions::control("Switch activity", crate::platform_actions::Control::Button))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .rounded(px(14.))
                        .active(|s| s.opacity(0.7))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.open_sheet(Sheet::Switch, cx)
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .when(row_shown && !roomy, |d| d.gap_2().child(ui::dot(dot_colour)))
                                .child(
                                    div()
                                        .text_size(px(if roomy { 30. } else { size::REMOTE_TITLE }))
                                        .font_weight(FontWeight::BOLD)
                                        .truncate()
                                        .child(activity.name.clone()),
                                )
                                .when(!roomy, |d| d.child(ui::icon("chevron-down", 22., theme::muted()))),
                        )
                        .when(!chips.is_empty() || !row_shown, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when(!row_shown, |d| d.child(ui::dot(dot_colour)))
                                    .child(if chips.is_empty() {
                                        div()
                                            .text_size(px(size::SUBTITLE))
                                            .text_color(theme::muted())
                                            .truncate()
                                            .child(names.join(" · "))
                                    } else {
                                        state_line
                                    }),
                            )
                        }),
                )
                .child(
                    ui::round_button("power", "power", theme::power(), theme::on_power()).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            haptics::tap();
                            this.power_off(cx)
                        }),
                    ),
                );

        let row = (devices.len() > 1).then_some(devices);
        self.controls(header, row, width, cx)
    }

    /// The transport row and the keypad (rockers, D-pad, Home group), sized to the width. `scale`
    /// makes the keypad larger than a phone's.
    fn transport_and_keypad(&mut self, width: f32, scale: f32, cx: &mut Context<Self>) -> (Div, Div) {
        // The D-pad takes the room left between the rockers.
        let short = self.short_panel();
        let rocker_w = if cfg!(target_os = "android") && (short || width < 360.) { 54. } else { 64. * scale };
        // A TV's own page has its inputs and picture keys above the keypad.
        let beside_inputs = scale == 1.
            && self.page_device().is_some_and(|d| {
                crate::profiles::kind(&d) == crate::profiles::Kind::Display
            });
        // The tabs under the remote take a row, so the D-pad gives some of it back.
        let dpad = if short {
            (width - 32. - 2. * rocker_w - 16.).clamp(148., 156.)
        } else if cfg!(target_os = "android") && width < 360. {
            (width - 32. - 2. * rocker_w - 16.).clamp(145., 172.)
        } else {
            let room = width - 32. - 2. * rocker_w - 24.;
            // A tall phone has the height for a D-pad as wide as the rockers allow.
            #[cfg(target_os = "ios")]
            let tall = scale == 1. && self.viewport.1 >= 740. && !beside_inputs;
            #[cfg(target_os = "android")]
            let tall = tablet::remote_height(self.viewport, self.dual_pane()) >= 740. && !beside_inputs;
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            let tall = false;
            if tall {
                room.clamp(168., 236.)
            } else if cfg!(target_os = "ios") && (self.compact_remote() || beside_inputs) {
                (room - 32.).clamp(148., 168.)
            } else { room.clamp(200., 264. * scale) - 32. * scale }
        };
        // Home leads the row under the D-pad; Back and Exit sit against it, one group.
        let utility_h = if short {
            48.
        } else if self.compact_remote() || (cfg!(target_os = "ios") && beside_inputs) { 56. } else { 64. * scale };
        let rocker_h = dpad + 12. + utility_h;
        let home = if self.keymap.binding(Key::Home).is_some() {
            Key::Home
        } else {
            Key::Menu
        };

        // One pill, as the Home group below: Play a raised circle in the middle, the other
        // transport keys flat on the pill, More muted at the end.
        let flat = |key: Key, icon: &'static str, cx: &mut Context<Self>| {
            let el = div()
                .flex_1()
                .h(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .child(ui::icon(icon, 24., theme::text()));
            self.wire(el, key, |d| d.bg(theme::pressed()), cx)
        };
        let play = {
            let el = div()
                .size(px(52.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme::key_raised())
                .child(ui::icon("play", 28., theme::text()));
            self.wire(el, Key::Play, |d| d.bg(theme::pressed()), cx)
        };
        let transport = div()
            .h(px(if cfg!(target_os = "ios") && self.compact_remote() { 56. } else { 60. }))
            .p_1()
            .flex()
            .items_center()
            .gap_1()
            .rounded_full()
            .bg(theme::key_face())
            .border_1()
            .border_color(theme::border())
            .child(flat(Key::Rewind, "rewind", cx))
            .child(flat(Key::Pause, "pause", cx))
            .child(play)
            .child(flat(Key::FastForward, "forward", cx))
            .child(
                div()
                    .id("more-keys")
                    .children(crate::platform_actions::control("More commands", crate::platform_actions::Control::Button))
                    .flex_1()
                    .h(px(48.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .active(|s| s.bg(theme::key_raised()))
                    .child(ui::icon("more", 22., theme::muted()))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.open_sheet(Sheet::More, cx)),
                    ),
            );

        let side = if short { 42. } else { 46. * scale };
        let home_key = {
            let el = div()
                .size(px(utility_h))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(theme::key_raised())
                .child(ui::icon(
                    if home == Key::Home { "home" } else { "menu" },
                    28.,
                    theme::text(),
                ));
            self.wire(el, home, |d| d.bg(theme::pressed()), cx)
        };
        let flat_key = |key: Key, icon: &'static str, cx: &mut Context<Self>| {
            let el = div()
                .size(px(side))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .child(ui::icon(icon, 22., theme::text()));
            self.wire(el, key, |d| d.bg(theme::pressed()), cx)
        };
        let utility = div().w(px(dpad)).flex().justify_center().child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .p_1()
                .rounded_full()
                .bg(theme::key_face())
                .border_1()
                .border_color(theme::border())
                .child(flat_key(Key::Back, "back", cx))
                .child(home_key)
                .child(if self.keymap.binding(Key::Exit).is_some() {
                    flat_key(Key::Exit, "close", cx)
                } else {
                    flat_key(Key::Play, "play", cx)
                }),
        );

        // A chosen device without volume (or channels) leaves its rocker out, not dimmed.
        let on_device = self.device_page.is_some();
        let has = |a: Key, b: Key| {
            !on_device || self.keymap.binding(a).is_some() || self.keymap.binding(b).is_some()
        };
        let (volume, channel) = (
            has(Key::VolumeUp, Key::VolumeDown),
            has(Key::ChannelUp, Key::ChannelDown),
        );
        let keypad = div()
            .flex()
            .items_center()
            .justify_between()
            .child(if volume {
                self.rocker(
                    Middle::Key(Key::Mute, "mute"),
                    Key::VolumeUp,
                    Key::VolumeDown,
                    rocker_w,
                    rocker_h,
                    cx,
                )
            } else {
                div()
                    .w(px(rocker_w))
                    .flex()
                    .justify_center()
                    .children(self.keypad_side(true, cx))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .when(short, |d| d.gap_1p5())
                    .child(self.dpad(dpad, cx))
                    .child(utility),
            )
            .child(if channel {
                self.rocker(
                    Middle::Label("CH"),
                    Key::ChannelUp,
                    Key::ChannelDown,
                    rocker_w,
                    rocker_h,
                    cx,
                )
            } else {
                div()
                    .w(px(rocker_w))
                    .flex()
                    .justify_center()
                    .children(self.keypad_side(false, cx))
            });

        (transport, keypad)
    }

    /// The remote's controls under a header: the activity's device row when it has one, the
    /// mode tabs, then the open mode, pointed at what the keymap points at.
    fn controls(
        &mut self,
        header: Div,
        device_row: Option<Vec<Device>>,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        #[cfg(not(target_os = "android"))]
        if self.now.sidebar > 0. && self.wide_panel() {
            return self.roomy_controls(header, device_row, width, cx);
        }
        let page = self.page_device();
        // An upright iPad: larger keys, and what plays in the room above them.
        #[cfg(not(target_os = "android"))]
        let tall = (page.is_none() && self.shown_mode() == Mode::Buttons)
            .then(|| self.upright(width))
            .flatten();
        #[cfg(target_os = "android")]
        let tall = None::<(f32, f32)>;
        let split = self.wide_panel()
            && matches!(self.shown_mode(), Mode::Buttons | Mode::Touchpad | Mode::Gestures);
        let control_width = if split { (width / 2. + 8.).min(448.) } else { width };
        #[cfg(not(target_os = "android"))]
        let scale = if split { 1. } else { self.upright(width).map_or(1., |t| t.0) };
        #[cfg(target_os = "android")]
        let scale = 1.;
        let (transport, keypad) = self.transport_and_keypad(control_width, scale, cx);
        // A phone's activity remote has room for it between the favourites and the keys.
        let receiver = page.as_ref().is_some_and(|d| {
            crate::profiles::kind(d) == crate::profiles::Kind::Receiver
        });
        let in_room = tall.is_none() && !receiver && self.shown_mode() == Mode::Buttons;
        let status = div()
            .h(px(20.))
            .flex()
            .justify_center()
            .text_size(px(size::SUBTITLE))
            .text_color(theme::muted())
            .children(self.last_sent.clone());
        if split {
            let mut left = div().flex_1().min_w_0().flex().flex_col()
                .gap(px(if self.short_panel() { 7. } else { 14. }))
                .child(header)
                .when_some(device_row, |d, devices| d.child(self.device_row(&devices, cx)))
                .when_some(self.mode_tabs(cx), |d, tabs| d.child(tabs));
            let right = match self.shown_mode() {
                Mode::Touchpad => self.touchpad_view(control_width, cx),
                Mode::Gestures => self.gestures_view(control_width, cx),
                _ => {
                    let left_width = width - control_width - 16.;
                    left = if let Some(device) = &page {
                        left.child(self.device_panel(device, transport, None, left_width, cx))
                    } else {
                        left.child(transport).children(self.quick_strip(left_width, cx))
                    };
                    if let Some(device) = page.filter(|d|
                        crate::profiles::kind(d) == crate::profiles::Kind::Receiver) {
                        self.volume_card(&device, cx)
                    } else {
                        keypad
                    }
                }
            };
            return div().flex().items_start().justify_center().gap_4()
                .child(left)
                .child(div().w(px(control_width - 32.)).flex_none()
                    .child(right).when(self.last_sent.is_some(), |d| d.child(status)))
                .into_any_element();
        }
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.compact_remote(), |d| d.gap_1p5())
            .child(header)
            .when_some(device_row, |d, devices| {
                d.child(self.device_row(&devices, cx))
            })
            .when(!self.modes_in_bar(), |d| d.children(self.mode_tabs(cx)))
            .map(|d| match self.shown_mode() {
                // The keys used most sit lowest, where the thumb rests; favourites (or the open
                // device's commands) above them.
                Mode::Buttons => match self.page_device() {
                    // A chosen device: a layout for its kind.
                    Some(device) => {
                        d.child(self.device_panel(&device, transport, Some(keypad), width, cx))
                    }
                    None => d
                        .children(self.quick_strip(width, cx))
                        .map(|d| {
                            #[cfg(not(target_os = "android"))]
                            if let Some((_, room)) = tall {
                                return d.child(div().flex_1().flex().items_center().child(
                                    self.now_card(width - 32., room, cx)));
                            }
                            #[cfg(target_os = "android")]
                            if let Some(card) = self.playing_card(cx) {
                                return d.child(div().flex_1().min_h_0().flex().flex_col()
                                    .overflow_hidden()
                                    .child(div().flex_1().min_h_0().flex().items_center().child(card))
                                    .child(self.sent_line().justify_center()));
                            }
                            #[cfg(not(target_os = "android"))]
                            if self.phone_remote() {
                                return d.child(self.phone_room(cx));
                            }
                            d.child(self.sent_room())
                        })
                        .child(transport)
                        .child(keypad),
                },
                Mode::Keyboard => d.child(self.keyboard_view(cx)),
                Mode::Touchpad => d
                    .map(|d| {
                        #[cfg(not(target_os = "android"))]
                        if let Some(room) = self.over_pad(width) {
                            return d.child(div().flex_1().flex().items_center().child(
                                self.now_card(width - 32., room, cx)));
                        }
                        d
                    })
                    .child(self.touchpad_view(width, cx)),
                Mode::Gestures => d.child(self.gestures_view(width, cx)),
            })
            .when(!in_room, |d| d.child(status))
            .into_any_element()
    }

    /// The free room above the keys, with what the last key sent at its foot.
    fn sent_room(&self) -> Div {
        div()
            .flex_1()
            .min_h(px(0.))
            .flex()
            .items_end()
            .justify_center()
            .overflow_hidden()
            .child(self.sent_line())
    }

    /// What the last key sent, small and out of the way; else what plays.
    fn sent_line(&self) -> Div {
        // A device's own page has no other line for it.
        let lost = (self.tab == Tab::Devices || cfg!(target_os = "android")) && self.hub_lost();
        let playing = (self.tab == Tab::Activity).then(|| self.playing_line()).flatten();
        // The card above says it.
        #[cfg(target_os = "android")]
        let playing = playing.filter(|_| !self.playing_card_shown());
        let line = div()
            .h(px(20.))
            .max_w_full()
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(size::CAPTION))
            .text_color(theme::muted());
        let text = |t: SharedString| div().min_w_0().truncate().child(t);
        if lost {
            line.children(crate::platform_actions::control(RECONNECTING, crate::platform_actions::Control::Text)).when(cfg!(target_os = "android"), |d| {
                d.text_size(px(size::SUBTITLE)).child(ui::dot(theme::warning()))
            })
            .text_color(theme::warning())
            .child(text(RECONNECTING.into()))
        } else if let Some(sent) = self.last_sent.clone() {
            line.child(text(sent))
        } else if let Some(playing) = playing {
            line.text_size(px(size::SUBTITLE))
                .text_color(theme::on_accent_container())
                .child(ui::icon("play", 14., theme::accent()))
                .child(text(playing))
        } else {
            line
        }
    }

    /// The modes this activity offers: Keyboard with a Bluetooth device, Touchpad with arrows.
    fn modes(&self) -> Vec<Mode> {
        let mut modes = vec![Mode::Buttons];
        if Key::GESTURES
            .iter()
            .any(|&k| self.keymap.binding(k).is_some())
        {
            modes.push(Mode::Gestures);
        }
        if self.keymap.binding(Key::Up).is_some() && self.keymap.binding(Key::Select).is_some() {
            modes.push(Mode::Touchpad);
        }
        if self.bt_host().is_some() {
            modes.push(Mode::Keyboard);
        }
        modes
    }

    fn shown_mode(&self) -> Mode {
        if self.modes().contains(&self.mode) {
            self.mode
        } else {
            Mode::Buttons
        }
    }

    fn mode_tabs(&self, cx: &mut Context<Self>) -> Option<Div> {
        let modes = self.modes();
        if modes.len() < 2 {
            return None;
        }
        let shown = self.shown_mode();
        let tabs =
            modes.into_iter().map(|m| {
                let (id, label) = match m {
                    Mode::Buttons => ("mode-buttons", "Buttons"),
                    Mode::Keyboard => ("mode-keyboard", "Keyboard"),
                    Mode::Touchpad => ("mode-touchpad", "Touchpad"),
                    Mode::Gestures => ("mode-gestures", "Gestures"),
                };
                let on = m == shown;
                ui::segment(id, label, on)
                    .h(px(36.))
                    .text_size(px(size::SECTION))
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.set_mode(m, window, cx)
                    }))
            });
        Some(ui::segments().children(tabs))
    }

    /// A phone's remote has the modes in the bar, by icon, which leaves the keys a row more.
    fn modes_in_bar(&self) -> bool {
        self.tab != Tab::Favorites
            && (self.tab == Tab::Activity || self.device_page.is_some())
            && (self.running_activity().is_some() || self.device_page.is_some())
            && !(self.tab == Tab::Activity && self.switching())
            && !self.wide_panel()
            && !self.roomy()
            // The bar on a tablet belongs to the Hub, beside the remote.
            && !self.dual_pane()
    }

    /// A phone's remote, or an app window as small as one; an upright iPad has its own.
    fn phone_remote(&self) -> bool {
        self.modes_in_bar() && !crate::wall::is_ipad()
    }

    fn mode_icons(&self, cx: &mut Context<Self>) -> Option<Div> {
        let modes = self.modes();
        if modes.len() < 2 {
            return None;
        }
        let shown = self.shown_mode();
        // Four of them leave the Hub's name its room.
        let each = if modes.len() > 3 { 38. } else { 44. };
        Some(ui::segments().flex_none().gap_0p5().rounded_full().children(modes.into_iter().map(|m| {
            let (label, icon) = match m {
                Mode::Buttons => ("Buttons", "dpad"),
                Mode::Keyboard => ("Keyboard", "keyboard"),
                Mode::Touchpad => ("Touchpad", "touchpad"),
                Mode::Gestures => ("Gestures", "gesture"),
            };
            let on = m == shown;
            ui::segment(("mode", m as usize), label, on)
                .flex_none()
                .w(px(each))
                .h(px(34.))
                .rounded_full()
                .child(ui::icon(icon, 20., if on { theme::text() } else { theme::muted() }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    haptics::tap();
                    this.set_mode(m, window, cx)
                }))
        })))
    }

    fn keyboard_view(&mut self, cx: &mut Context<Self>) -> Div {
        let name = self.bt_host().map(|(_, n)| n).unwrap_or_default();
        let key_chip = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .flex_1()
                .h(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(14.))
                .bg(theme::key_face())
                .border_1()
                .border_color(theme::border())
                .text_size(px(size::BODY))
                .active(|s| s.bg(theme::key_raised()))
                .child(label)
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(ui::subtitle(format!(
                "What you type appears on {name} as you go. Return sends Enter."
            )))
            .child(self.tv_text.clone())
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(key_chip("kb-delete", "Delete").on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            // The TV's text may be older than this field: delete there too.
                            if this.typed.is_empty() {
                                haptics::tap();
                                this.bt_key("backspace", cx);
                            } else {
                                let mut t = this.typed.clone();
                                t.pop();
                                this.tv_text.update(cx, |f, cx| f.set_text(&t, cx));
                                this.tv_text_edited(cx);
                            }
                        },
                    )))
                    .child(
                        key_chip("kb-clear", "Clear")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.tv_clear(cx))),
                    )
                    .child(
                        key_chip("kb-enter", "Enter")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.tv_enter(cx))),
                    ),
            )
            .child(
                div()
                    .text_size(px(size::CAPTION))
                    .text_color(theme::muted())
                    .child("To speak instead, tap the microphone on your keyboard."),
            )
    }

    /// The Ultimate's gesture screen, with what each gesture does written under it.
    fn gestures_view(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        let entity = cx.entity().downgrade();
        let chevron = |d: Dir| match d {
            Dir::Up => "chevron-up",
            Dir::Down => "chevron-down",
            Dir::Left => "chevron-left",
            Dir::Right => "chevron-right",
        };
        // On Android the pad takes the page's height, and leaves the keys below it to the thumb.
        let fill = cfg!(target_os = "android") && !self.wide_panel();
        let surface = div()
            .w(px(width - 32.))
            .map(|d| if fill { d.flex_1().min_h(px(200.)) } else { d.h(px(self.pad_height(width, 112.))) })
            .rounded(px(32.))
            .bg(theme::key_face())
            .border_1()
            .border_color(if self.swiping.is_some() {
                theme::accent()
            } else {
                theme::border()
            })
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1()
            .text_color(theme::muted())
            .map(|d| match self.swiping {
                Some(dir) => d.child(ui::icon(chevron(dir), 96., theme::accent())),
                None => d
                    .child(
                        div()
                            .text_size(px(size::BODY))
                            .child("Swipe or tap anywhere"),
                    )
                    .child(
                        div()
                            .text_size(px(size::CAPTION))
                            .child("Keep your finger down to repeat"),
                    ),
            });
        let pad = touchpad::pad(surface, self.touch.clone(), self.epoch, move |g, _, cx| {
            entity.update(cx, |this, cx| this.on_gesture(g, cx)).ok();
        })
        .gestures();

        // What each does, two to a row; the device once when they all go to it.
        let bound: Vec<(Key, Binding)> = Key::GESTURES
            .iter()
            .filter_map(|&k| Some((k, self.keymap.binding(k)?)))
            .collect();
        let same = bound.windows(2).all(|w| w[0].1.device_id == w[1].1.device_id);
        let device = bound.first().filter(|_| same).map(|(_, b)| b.device_name.clone());
        let cell = ((width - 32. - 16. - 1.) / 2.).floor();
        let legend = bound.into_iter().map(|(k, b)| {
            let icon = match k {
                Key::SwipeUp => "chevron-up",
                Key::SwipeDown => "chevron-down",
                Key::SwipeLeft => "chevron-left",
                Key::SwipeRight => "chevron-right",
                _ => "check",
            };
            let command = crate::profiles::spaced(&b.command);
            div()
                .w(px(cell))
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(size::SUBTITLE))
                .child(ui::icon(icon, 16., theme::accent()))
                .child(
                    div().flex_1().min_w_0().truncate().child(if same {
                        command
                    } else {
                        format!("{command} · {}", b.device_name)
                    }),
                )
        });
        div().when(fill, |d| d.flex_1()).flex().flex_col().gap_3().child(pad).child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(device.map(|d| ui::section_label(format!("Sent to {d}"))))
                .child(div().flex().flex_wrap().gap_x_4().gap_y_1p5().children(legend)),
        )
    }

    /// How tall the touch surface is: what the phone has left above its row of keys.
    fn pad_height(&self, width: f32, below: f32) -> f32 {
        if self.short_panel() {
            return 146.;
        }
        #[cfg(not(target_os = "android"))]
        if self.over_pad(width).is_some() {
            return self.now.size.1 * ipad::PAD_SHARE;
        }
        let least = (width - 32.) * 0.9;
        #[cfg(target_os = "ios")]
        if self.modes_in_bar() {
            // The bar, the title, the devices, the tabs and the gaps between them.
            return (self.viewport.1 - 302. - below).clamp(least.min(280.), 560.);
        }
        #[cfg(not(target_os = "ios"))]
        let _ = below;
        least
    }

    fn touchpad_view(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        let entity = cx.entity().downgrade();
        // On Android the pad takes the page's height, and leaves the keys below it to the thumb.
        let fill = cfg!(target_os = "android") && !self.wide_panel();
        let surface = div()
            .w(px(width - 32.))
            .map(|d| if fill { d.flex_1().min_h(px(200.)) } else { d.h(px(self.pad_height(width, 56.))) })
            .rounded(px(32.))
            .bg(theme::key_face())
            .border_1()
            .border_color(theme::border())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1()
            .text_color(theme::muted())
            .child(div().text_size(px(size::BODY)).child("Swipe to move"))
            .child(
                div()
                    .text_size(px(size::CAPTION))
                    .child("Tap for OK · flick to go a little further"),
            );
        let pad = touchpad::pad(surface, self.touch.clone(), self.epoch, move |g, _, cx| {
            entity.update(cx, |this, cx| this.on_gesture(g, cx)).ok();
        });
        let home = if self.keymap.binding(Key::Home).is_some() {
            Key::Home
        } else {
            Key::Menu
        };
        let keys = div()
            .flex()
            .justify_between()
            .child(self.round_key(Key::Back, "back", 56., cx))
            .child(self.round_key(
                home,
                if home == Key::Home { "home" } else { "menu" },
                56.,
                cx,
            ))
            .child(self.round_key(Key::Play, "play", 56., cx))
            .child(self.round_key(Key::VolumeDown, "minus", 56., cx))
            .child(self.round_key(Key::VolumeUp, "plus", 56., cx));
        div().when(fill, |d| d.flex_1()).flex().flex_col().gap_4().child(pad).child(keys)
    }

    fn is_pressed(&self, key: Key) -> bool {
        self.armed == Some(key) || self.held.as_ref().is_some_and(|h| h.key == key)
    }

    /// Wires a key's touches (docs/UI_DESIGN.md 10.1) and shows it pressed while it is.
    fn wire(
        &self,
        el: Div,
        key: Key,
        pressed: impl FnOnce(Div) -> Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let el = el.children(crate::platform_actions::control(
            &key.label(),
            if self.keymap.binding(key).is_some() { crate::platform_actions::Control::Button }
            else { crate::platform_actions::Control::Disabled },
        ));
        if self.keymap.binding(key).is_none() {
            // No device of this activity has the command: shown, but dimmed and silent.
            return el.opacity(0.3).into_any_element();
        }
        let el = if self.is_pressed(key) {
            pressed(el)
        } else {
            // Under a pointer; a finger never hovers.
            el.hover(|s| s.opacity(0.8))
        };
        let (on_down, on_up) = (cx.entity().downgrade(), cx.entity().downgrade());
        press(
            el,
            move |_, cx| {
                on_down.update(cx, |this, cx| this.key_down(key, cx)).ok();
            },
            move |inside, _, cx| {
                on_up
                    .update(cx, |this, cx| this.key_up(key, inside, cx))
                    .ok();
            },
        )
        .into_any_element()
    }

    fn round_key(
        &self,
        key: Key,
        icon: &'static str,
        diameter: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let el = div()
            .size(px(diameter))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme::key_face())
            .border_1()
            .border_color(theme::border())
            .child(ui::icon(icon, 22., theme::text()));
        self.wire(el, key, |d| d.bg(theme::pressed()), cx)
    }

    fn rocker(
        &self,
        middle: Middle,
        up: Key,
        down: Key,
        w: f32,
        h: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let half = |key: Key, icon: &'static str, cx: &mut Context<Self>| {
            let el = div()
                .flex_1()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .child(lit(icon, 26., w - 12., self.is_pressed(key)));
            self.wire(el, key, |d| d, cx)
        };
        div()
            .w(px(w))
            .h(px(h))
            .flex()
            .flex_col()
            .items_center()
            .rounded_full()
            .bg(theme::key_face())
            .border_1()
            .border_color(theme::border())
            .child(half(up, "plus", cx))
            .child(match middle {
                // A key of its own in the middle (Mute on the volume rocker), set off by a ring.
                Middle::Key(key, icon) => {
                    let el = div()
                        .size(px(w - 12.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme::key_raised())
                        .child(ui::icon(icon, 22., theme::text()));
                    self.wire(el, key, |d| d.bg(theme::pressed()), cx)
                }
                Middle::Label(label) => div()
                    .h(px(w - 12.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .text_size(px(size::OVERLINE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::muted())
                    .child(label)
                    .into_any_element(),
            })
            .child(half(down, "minus", cx))
    }

    fn dpad(&self, d: f32, cx: &mut Context<Self>) -> Div {
        let (edge, middle) = (d * 0.3, d * 0.4);
        // An arrow is wider to the touch than OK, so that a thumb off its middle still counts.
        let reach = d * 0.05;
        let arm = |key: Key,
                   icon: &'static str,
                   place: fn(Div, f32, f32) -> Div,
                   cx: &mut Context<Self>| {
            let el = place(div().absolute(), edge - reach, middle + 2. * reach)
                .map(|el| match key {
                    Key::Up | Key::Down => el.h(px(edge)),
                    _ => el.w(px(edge)),
                })
                .flex()
                .items_center()
                .justify_center()
                .child(lit(icon, 30., edge - 8., self.is_pressed(key)));
            self.wire(el, key, |d| d, cx)
        };
        let ok = div()
            .absolute()
            .left(px(edge))
            .top(px(edge))
            .size(px(middle))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme::accent_face())
            .border_1()
            .border_color(gpui::rgba(0xffffff1f))
            .text_color(theme::on_accent_container())
            .text_size(px(18.))
            .font_weight(FontWeight::SEMIBOLD)
            .child("OK");
        let ok = self.wire(
            ok,
            Key::Select,
            |d| d.bg(theme::accent()).text_color(theme::on_accent()),
            cx,
        );
        div()
            .relative()
            .size(px(d))
            .rounded_full()
            .bg(theme::key_face())
            .border_1()
            .border_color(theme::border())
            .child(arm(
                Key::Up,
                "chevron-up",
                |d, edge, middle| d.top_0().left(px(edge)).w(px(middle)).h(px(edge)),
                cx,
            ))
            .child(arm(
                Key::Down,
                "chevron-down",
                |d, edge, middle| d.bottom_0().left(px(edge)).w(px(middle)).h(px(edge)),
                cx,
            ))
            .child(arm(
                Key::Left,
                "chevron-left",
                |d, edge, middle| d.left_0().top(px(edge)).w(px(edge)).h(px(middle)),
                cx,
            ))
            .child(arm(
                Key::Right,
                "chevron-right",
                |d, edge, middle| d.right_0().top(px(edge)).w(px(edge)).h(px(middle)),
                cx,
            ))
            .child(ok)
    }

    // ---- Sheets ---------------------------------------------------------------------------------

    fn switch_sheet(&mut self, cx: &mut Context<Self>) -> Div {
        let running = self.current.running_id().map(str::to_string);
        let mut list = card();
        let others: Vec<Activity> = self
            .activities
            .iter()
            .filter(|a| Some(a.id.as_str()) != running.as_deref())
            .cloned()
            .collect();
        for (i, a) in others.iter().enumerate() {
            list = list.child(self.activity_card(a, i, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(sheet_title("Switch activity"))
            .when(!others.is_empty(), |d| d.child(list))
            .child(
                ui::button("all-off", "Turn everything off", Tone::Power)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.power_off(cx))),
            )
    }

    fn more_sheet(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        let cell = ((width - 32. - 3. * 8.) / 4.).floor();
        let colours = [Key::Red, Key::Green, Key::Yellow, Key::Blue];
        let keys: Vec<Key> = Key::MORE
            .iter()
            .copied()
            .filter(|k| !colours.contains(k) && self.keymap.binding(*k).is_some())
            .collect();
        let has_colours = colours.iter().any(|k| self.keymap.binding(*k).is_some());

        let page = self.page_device();
        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(sheet_title(match &page {
                Some(d) => format!("{} keys", d.name),
                None => "More keys".into(),
            }));
        if let Some(device) = &page {
            let mut grid = div().flex().flex_wrap().gap_2();
            for (i, command) in device.command_names().into_iter().enumerate() {
                grid = grid.child(self.command_chip(device, i, command, cx));
            }
            body = body.child(ui::section_label("Every command")).child(grid);
        }
        let setup = self.keymap.setup().clone();
        if !setup.buttons.is_empty() {
            body = body.child(self.setup_buttons("btn", &setup.buttons, width, cx));
        }
        if !setup.favorites.is_empty() {
            body = body
                .child(ui::section_label("Favorites"))
                .child(self.setup_buttons("fav", &setup.favorites, width, cx));
        }
        if !keys.is_empty() {
            // Five fit in one row, rather than one alone in a second.
            let cell = if keys.len() == 5 { ((width - 32. - 4. * 8.) / 5.).floor() } else { cell };
            let mut grid = div().flex().flex_wrap().gap_2();
            for key in keys {
                grid = grid.with_key(
                    self.sheet_key(key, cell, 52.)
                        .text_size(px(size::SUBTITLE))
                        .child(key.label()),
                    cx,
                );
            }
            body = body.child(grid);
        }
        if has_colours {
            let mut row = div().flex().gap_2();
            for (key, colour) in colours.iter().zip(theme::colour_keys()) {
                row = row.with_key(
                    self.sheet_key(*key, cell, 44.)
                        .child(div().w(px(28.)).h(px(6.)).rounded_full().bg(colour)),
                    cx,
                );
            }
            body = body.child(row);
        }
        if self.keymap.has_numbers() {
            let pad_cell = ((width - 32. - 2. * 8.) / 3.).floor();
            let mut pad = div().flex().flex_wrap().gap_2();
            let mut keys: Vec<Key> = (1..=9).map(Key::Number).collect();
            keys.extend([Key::NumberDash, Key::Number(0), Key::NumberEnter]);
            for key in keys {
                pad = pad.with_key(
                    self.sheet_key(key, pad_cell, 48.)
                        .text_size(px(18.))
                        .child(key.label()),
                    cx,
                );
            }
            body = body.child(ui::section_label("Numbers")).child(pad);
        }

        body = body.child(ui::section_label("All device commands"));
        let devices = self
            .running_activity()
            .map(|a| activity_devices(a, &self.devices))
            .unwrap_or_default();
        for (di, device) in devices.into_iter().enumerate() {
            let names = device.command_names();
            let mut group = div().flex().flex_wrap().gap_2();
            for (ci, name) in names.iter().enumerate() {
                let binding = Binding {
                    device_id: device.id.clone(),
                    device_name: device.name.clone(),
                    command: name.clone(),
                    from_setup: false,
                };
                let label = crate::profiles::spaced(name);
                group = group.child(
                    div()
                        .children(crate::platform_actions::control(
                            &format!("{label}, {}", device.name),
                            crate::platform_actions::Control::Button,
                        ))
                        .id(SharedString::from(format!("cmd-{di}-{ci}")))
                        .h(px(40.))
                        .px_3()
                        .flex()
                        .items_center()
                        .rounded(px(12.))
                        .bg(theme::key())
                        .border_1()
                        .border_color(theme::border())
                        .text_size(px(size::SUBTITLE))
                        .active(|s| {
                            s.bg(theme::accent_container())
                                .text_color(theme::on_accent_container())
                        })
                        .child(crate::profiles::spaced(name))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            haptics::tap();
                            this.send_tap(&binding);
                            cx.notify();
                        })),
                );
            }
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(size::BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .child(device.name.clone()),
                    )
                    .child(if names.is_empty() {
                        ui::subtitle("No commands").into_any_element()
                    } else {
                        group.into_any_element()
                    }),
            );
        }
        body
    }

    /// The activity's on-screen buttons or favourites from the Hub's remote setup, laid out by
    /// their widths as on the remote.
    fn setup_buttons(
        &self,
        prefix: &'static str,
        buttons: &[setup::Button],
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut grid = div().flex().flex_wrap().gap_2();
        for (i, b) in buttons.iter().enumerate() {
            if let Some(button) = self.setup_button(prefix, i, b, None, width, cx) {
                grid = grid.child(button);
            }
        }
        grid
    }

    /// The favourites, then the on-screen buttons, as chips wrapped over as many rows as they
    /// need: on the remote itself, a tap away. (Not one row that scrolls sideways: this GPUI
    /// does not scroll sideways by touch.)
    fn quick_strip(&self, width: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let setup = self.keymap.setup();
        // Even tiles, three to a row, or two when that leaves none alone.
        let strip_h = if cfg!(target_os = "ios") && self.compact_remote() { 40. } else { 44. };
        let count = setup.favorites.len() + setup.buttons.len();
        let columns = if width >= 700. { 4 } else if count == 4 || count < 3 { 2 } else { 3 };
        let tile = ((width - 32. - 8. * (columns as f32 - 1.)) / columns as f32).floor();
        let mut row = div().flex().flex_wrap().gap_2();
        let mut any = false;
        for (prefix, buttons) in [("qfav", &setup.favorites), ("qbtn", &setup.buttons)] {
            for (i, b) in buttons.iter().enumerate() {
                if let Some(button) = self.setup_button(prefix, i, b, Some(strip_h), width, cx) {
                    row = row.child(button.w(px(tile)).px_2());
                    any = true;
                }
            }
        }
        // A phone's activity without any still has the keys that menus and guides need.
        if !any && self.phone_remote() {
            let keys = [Key::Guide, Key::Info, Key::Menu]
                .into_iter()
                .filter(|k| self.keymap.binding(*k).is_some())
                .collect::<Vec<_>>();
            if keys.len() > 1 {
                let n = keys.len() as f32;
                let tile = ((width - 32. - 8. * (n - 1.)) / n).floor();
                for key in keys {
                    row = row.with_key(
                        self.sheet_key(key, tile, strip_h)
                            .text_size(px(size::SUBTITLE))
                            .child(key.label()),
                        cx,
                    );
                }
                any = true;
            }
        }
        any.then(|| row.into_any_element())
    }

    /// One button of the remote setup. `strip_h`: as a chip of the quick strip, this tall and
    /// as wide as its label; otherwise as wide as the remote has it.
    fn setup_button(
        &self,
        prefix: &'static str,
        i: usize,
        b: &setup::Button,
        strip_h: Option<f32>,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let inner = width - 32.;
        let w = match b.width {
            Width::Full => inner,
            Width::Half => ((inner - 8.) / 2.).floor(),
            Width::Third => ((inner - 16.) / 3.).floor(),
        };
        let device_name = self.keymap.device_name(&b.device_id)?;
        let binding = Binding {
            device_id: b.device_id.clone(),
            device_name,
            command: b.command.clone(),
            from_setup: true,
        };
        let id = format!("{prefix}-{i}");
        let asking = self
            .confirm
            .as_ref()
            .is_some_and(|(c, at)| *c == id && at.elapsed() < CONFIRM_WINDOW);
        let (label, confirm) = (b.label.clone(), b.confirm);
        Some(
            div()
                .id(SharedString::from(id.clone()))
                .children(crate::platform_actions::control(
                    &if asking { format!("Confirm {label}") } else { label.clone() },
                    crate::platform_actions::Control::Button,
                ))
                .map(|d| match strip_h {
                    Some(h) => d.flex_none().h(px(h)).px_4().whitespace_nowrap(),
                    None => d
                        .w(px(w))
                        .h(px(if b.width == Width::Third { 64. } else { 52. }))
                        .px_2(),
                })
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(14.))
                .bg(if asking { theme::accent_face() } else { theme::key_face() })
                .border_1()
                .border_color(theme::border())
                .text_size(px(size::SUBTITLE))
                .text_center()
                .active(|s| s.bg(theme::key_raised()))
                .child(div().max_w_full().truncate().child(if asking {
                    SharedString::from("Tap again")
                } else {
                    SharedString::from(label.clone())
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    haptics::tap();
                    // "confirm": a second tap within 4 s sends it, as on the remote.
                    let again = this
                        .confirm
                        .as_ref()
                        .is_some_and(|(c, at)| *c == id && at.elapsed() < CONFIRM_WINDOW);
                    if confirm && !again {
                        this.confirm = Some((id.clone(), Instant::now()));
                        let id = id.clone();
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(CONFIRM_WINDOW).await;
                            this.update(cx, |this, cx| {
                                if this.confirm.as_ref().is_some_and(|(c, _)| *c == id) {
                                    this.confirm = None;
                                    cx.notify();
                                }
                            })
                            .ok();
                        })
                        .detach();
                    } else {
                        this.confirm = None;
                        this.send_tap(&binding);
                    }
                    cx.notify();
                })),
        )
    }

    // ---- Help --------------------------------------------------------------------------------

    fn start_help(&mut self, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        haptics::tap();
        self.help = Some(Help::Sending);
        self.sheet = Some(Sheet::Help);
        cx.notify();
        self.tasks.push(cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { hub.help() }).await;
            this.update(cx, |this, cx| {
                this.help = Some(match result {
                    Ok(devices) => Help::Ask {
                        devices,
                        answered: HashMap::new(),
                    },
                    Err(HubError::Status(409, _)) => Help::Failed(
                        "The Hub is busy or nothing is running. Try again in a moment.".into(),
                    ),
                    Err(e) => {
                        this.note_problem(
                            &format!("Help failed: {e}"),
                            format!("POST /api/activity/help\n{e:?}"),
                        );
                        Help::Failed(e.to_string())
                    }
                });
                cx.notify();
            })
            .ok();
        }));
    }

    fn answer_help(&mut self, device: String, on: bool, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.clone() else { return };
        if let Some(Help::Ask { answered, .. }) = &mut self.help {
            answered.insert(device.clone(), on);
        }
        cx.notify();
        let device_again = device.clone();
        self.tasks.push(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { hub.help_answer(&device, on) })
                .await;
            if let Err(e) = result {
                this.update(cx, |this, cx| {
                    // Ask again: the answer did not reach the Hub.
                    if let Some(Help::Ask { answered, .. }) = &mut this.help {
                        answered.remove(&device_again);
                    }
                    this.problem(
                        format!("Couldn't answer: {e}"),
                        format!("POST /api/activity/help/answer device {device_again}\n{e:?}"),
                        cx,
                    )
                })
                .ok();
            }
        }));
    }

    fn help_sheet(&mut self, cx: &mut Context<Self>) -> Div {
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(sheet_title("Something not right?"));
        let done = |tone: Tone, cx: &mut Context<Self>| {
            ui::button("help-done", "Done", tone).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.sheet = None;
                    this.help = None;
                    cx.notify();
                },
            ))
        };
        match &self.help {
            None | Some(Help::Sending) => body.child(ui::subtitle(
                "Sending the activity's inputs and settings again…",
            )),
            Some(Help::Failed(e)) => {
                let e = e.clone();
                body.child(self.error_row(e, cx)).child(done(Tone::Filled, cx))
            }
            Some(Help::Ask { devices, answered }) => {
                let mut body = body.child(ui::subtitle(if devices.is_empty() {
                    "Sent the activity's inputs and settings again. Everything should be in step now."
                } else {
                    "Sent the inputs and settings again. These devices have one power button, so the Hub can't tell if they're on:"
                }));
                for d in devices.clone() {
                    let row = div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .rounded(px(20.))
                        .bg(theme::card())
                        .border_1()
                        .border_color(theme::border())
                        .child(
                            div()
                                .text_size(px(size::ROW))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("Is the {} on?", d.name)),
                        );
                    let row = match answered.get(&d.id) {
                        Some(true) => row.child(ui::subtitle("Left as it is.")),
                        Some(false) => row.child(ui::subtitle("Turned it on.")),
                        None => {
                            let (yes, no) = (d.id.clone(), d.id.clone());
                            row.child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        ui::button(
                                            SharedString::from(format!("help-yes-{}", d.id)),
                                            "Yes",
                                            Tone::Tonal,
                                        )
                                        .flex_1()
                                        .on_click(
                                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                                this.answer_help(yes.clone(), true, cx)
                                            }),
                                        ),
                                    )
                                    .child(
                                        ui::button(
                                            SharedString::from(format!("help-no-{}", d.id)),
                                            "No, turn it on",
                                            Tone::Filled,
                                        )
                                        .flex_1()
                                        .on_click(
                                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                                this.answer_help(no.clone(), false, cx)
                                            }),
                                        ),
                                    ),
                            )
                        }
                    };
                    body = body.child(row);
                }
                // The questions stand out until each has its answer.
                let open = devices.iter().any(|d| !answered.contains_key(&d.id));
                body.child(done(if open { Tone::Tonal } else { Tone::Filled }, cx))
            }
        }
    }

    /// A key of the More keys sheet: a tap sends it once; dimmed when nothing has it.
    fn sheet_key(&self, key: Key, w: f32, h: f32) -> SheetKey {
        SheetKey {
            el: div()
                .id(SharedString::from(format!("sheet-{}", key_id(key))))
                .w(px(w))
                .h(px(h))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(14.))
                .bg(theme::key_face())
                .border_1()
                .border_color(theme::border())
                .active(|s| s.bg(theme::key_raised())),
            key,
            binding: self.keymap.binding(key),
        }
    }

    /// "N problems kept on this phone", Copy report and Clear (Account sheet, sign-in screens).
    fn problems_row(&self, cx: &mut Context<Self>) -> Div {
        let n = self.problems.len();
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w_0().child(ui::subtitle(match n {
                0 => "No problems kept in this app".to_string(),
                1 => "1 problem kept in this app".to_string(),
                n => format!("{n} problems kept in this app"),
            })))
            .child(
                copy_chip("copy-report")
                    .child(if self.reporting {
                        "Copying…"
                    } else {
                        "Copy report"
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_report(cx))),
            )
            .when(n > 0, |d| {
                d.child(
                    copy_chip("clear-problems")
                        .child("Clear")
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.problems.clear();
                            cx.notify();
                        })),
                )
            })
    }

    fn sheet_view(
        &mut self,
        sheet: Sheet,
        width: f32,
        bottom: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // A sheet is no wider than a phone's, whatever is behind it.
        let width = if cfg!(target_os = "ios") { width.min(560.) } else { width };
        #[cfg(not(target_os = "android"))]
        let dialog = crate::wall::is_ipad() && self.now.size.0 >= 700.;
        #[cfg(target_os = "android")]
        let dialog = false;
        // Less its border.
        let inside = if dialog { width - 2. } else { width };
        let body = match sheet {
            Sheet::Switch => self.switch_sheet(cx),
            Sheet::More => self.more_sheet(inside, cx),
            Sheet::Help => self.help_sheet(cx),
            Sheet::Device => self.device_sheet(inside, cx),
            #[cfg(target_os = "android")]
            Sheet::AndroidHelp | Sheet::Privacy => self.about_android(sheet, cx),
        };
        let (moved, ended) = (cx.entity().downgrade(), cx.entity().downgrade());
        let grabber = crate::press::pull(
            div().h(px(30.)).w_full().flex().justify_center().pt_2().child(
                div().w(px(36.)).h(px(5.)).rounded_full().bg(theme::outline()),
            ),
            self.pull_from.clone(),
            move |by, _, cx| {
                moved.update(cx, |this, cx| {
                    this.sheet_pull = f32::from(by.y).max(0.);
                    cx.notify();
                }).ok();
            },
            move |by, _, cx| {
                ended.update(cx, |this, cx| {
                    this.sheet_pull = 0.;
                    if f32::from(by.y) > 80. {
                        this.sheet = None;
                    }
                    cx.notify();
                }).ok();
            },
        );
        let pull = self.sheet_pull;
        let panel = div()
            .id("sheet")
            .occlude()
            .absolute()
            .map(|d| {
                if dialog {
                    // On an iPad a card in the middle, as its own form sheets are.
                    d.relative().w(px(width)).rounded(px(28.)).border_1().overflow_hidden()
                } else {
                    d.bottom(px(-pull)).left_0().right_0().rounded_t(px(28.))
                }
            })
            .max_h(gpui::relative(0.85))
            .flex()
            .flex_col()
            .bg(theme::nav())
            .border_t_1()
            .border_color(theme::border())
            // A card in the middle is not pulled down, and closes by a tap beside it.
            .child(if dialog { div().h(px(14.)).flex_none().into_any_element() } else {
                grabber.into_any_element()
            })
            .child(
                div()
                    .id("sheet-body")
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_4()
                    .pt_2()
                    .pb(if dialog { px(24.) } else { bottom + px(16.) })
                    .child(body),
            )
            .when(cfg!(target_os = "android") && bottom > px(0.), |d| {
                d.child(fade_out(theme::nav(), bottom))
            })
            .with_animation(
                ("sheet-in", sheet as usize),
                Animation::new(Duration::from_millis(250)).with_easing(ease_out_quint()),
                |el, t| el.mb(px(-40. * (1. - t))).opacity(0.4 + 0.6 * t),
            );
        div()
            .absolute()
            .inset_0()
            .when(dialog, |d| d.flex().items_center().justify_center())
            .child(
                div()
                    .id("scrim")
                    .absolute()
                    .inset_0()
                    .bg(theme::scrim())
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.sheet = None;
                        cx.notify();
                    }))
                    .with_animation(
                        ("scrim-in", sheet as usize),
                        Animation::new(Duration::from_millis(150)),
                        |el, t| el.opacity(t),
                    ),
            )
            .child(panel)
            .into_any_element()
    }

    // ---- Frame ----------------------------------------------------------------------------------

    /// `show_ram` leaves the Hub's name the room when the bar is short.
    fn top_bar(&mut self, show_ram: bool, cx: &mut Context<Self>) -> Div {
        if matches!(self.screen, Screen::Hubs | Screen::SignIn | Screen::Loading) {
            return self.welcome_bar(cx);
        }
        let home_shown = self.home_open || self.dual_pane();
        let on_home = self.screen == Screen::Remote && home_shown && self.home.editor.is_none();
        let on_remote = self.screen == Screen::Remote && !home_shown;
        let back = self.has_back();
        let (dot, title): (Option<Hsla>, SharedString) = match self.screen {
            Screen::Remote => (
                match self.link {
                    // The remote's own title has the dot while all is well.
                    Link::Live if on_remote => None,
                    Link::Live => Some(theme::live()),
                    _ => Some(theme::warning()),
                },
                self.hub_name.clone(),
            ),
            Screen::HubPage | Screen::Remotes | Screen::Plugins => (None, self.hub_name.clone()),
            _ => (None, "Harmony-NG".into()),
        };
        div()
            .h(px(52.))
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .when(on_remote || self.dual_pane() && !self.home_open && self.home.editor.is_none(), |d| {
                d.child(
                    ui::round_button("home", "home", theme::key(), theme::text())
                        .size(px(40.))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_home(cx))),
                )
            })
            .when(back, |d| {
                d.child(
                    ui::round_button("back", "chevron-left", theme::key(), theme::text())
                        .size(px(40.))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.hubs_back(cx))),
                )
            })
            .child(
                div()
                    .id("top-title")
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .when_some(dot, |d, c| d.child(ui::dot(c)))
                    .child(
                        div()
                            .font_weight(if on_home { FontWeight::BOLD } else { FontWeight::MEDIUM })
                            .text_size(px(if on_home { 22. } else { size::ROW }))
                            .text_color(if on_home || back {
                                theme::text()
                            } else {
                                theme::muted()
                            })
                            .truncate()
                            .child(title),
                    )
                    // the Hub's name opens the Hubs screen: another Hub is a tap away
                    .when(on_remote || on_home, |d| {
                        d.children(crate::platform_actions::control("Choose another Hub", crate::platform_actions::Control::Button))
                            .when_some(self.selected_ram().filter(|ram| show_ram && !on_remote && !self.narrow() && *ram != "RAM unknown"), |d, ram| d.child(ui::subtitle(ram)))
                            .child(ui::icon("chevron-down", 16., theme::muted()))
                            .active(|s| s.opacity(0.7))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.show_hubs(cx)))
                    }),
            )
            .when(on_remote && self.modes_in_bar(), |d| {
                d.child(div().flex_1()).children(self.mode_icons(cx))
            })
            .map(|d| {
                #[cfg(target_os = "android")]
                if (on_home || on_remote) && self.now_playing_possible() {
                    return d.child(div().flex_1()).child(
                        ui::round_button("full-screen", "expand", theme::key(), theme::text())
                            .size(px(44.))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                haptics::tap();
                                this.open_now_playing(cx)
                            })),
                    );
                }
                d.when(on_home, |d| d.child(div().flex_1()))
            })
            .when(on_home, |d| {
                d.child(
                    ui::round_button("settings", "more", gpui::white().opacity(0.12), theme::text())
                        .size(px(44.))
                        .when(self.hubs.update_ready().is_some(), |d| {
                            d.border_1().border_color(theme::accent())
                        })
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.open_hub_page(cx)),
                        ),
                )
            })
    }

    /// Without the Hub for long enough to say so.
    fn hub_lost(&self) -> bool {
        matches!(self.link, Link::Lost(since) if since.elapsed() >= Duration::from_secs(2))
    }

    fn banner(&self) -> Option<Div> {
        // A phone's remote says it in place, as a banner would push the keys down.
        let in_place = self.screen == Screen::Remote && !self.home_open && self.modes_in_bar();
        (self.screen == Screen::Remote && !in_place && self.hub_lost()).then(|| {
            div()
                .mx_4()
                .mb_2()
                .px_4()
                .py_2p5()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(16.))
                .bg(theme::warning().opacity(0.12))
                .border_1()
                .border_color(theme::warning().opacity(0.25))
                .children(crate::platform_actions::control(RECONNECTING, crate::platform_actions::Control::Text))
                .child(ui::dot(theme::warning()))
                .child(div().text_size(px(size::SUBTITLE)).child(RECONNECTING))
        })
    }
}

/// A More keys sheet key being built; `child` and `text_size` style it, and the parent's
/// `with_key(.., cx)` wires the tap.
struct SheetKey {
    el: Stateful<Div>,
    key: Key,
    binding: Option<Binding>,
}

impl SheetKey {
    fn child(mut self, child: impl IntoElement) -> Self {
        self.el = self.el.child(child);
        self
    }

    fn text_size(mut self, size: gpui::Pixels) -> Self {
        self.el = self.el.text_size(size);
        self
    }

    fn wired(self, cx: &mut Context<HngApp>) -> Stateful<Div> {
        let SheetKey { el, key, binding } = self;
        let el = el.children(crate::platform_actions::control(
            &key.label(),
            if binding.is_some() { crate::platform_actions::Control::Button }
            else { crate::platform_actions::Control::Disabled },
        ));
        match binding {
            None => el.opacity(0.3),
            Some(b) => el.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                haptics::tap();
                this.send_tap(&b);
                cx.notify();
            })),
        }
    }
}

trait WithKey {
    fn with_key(self, key: SheetKey, cx: &mut Context<HngApp>) -> Self;
}

impl WithKey for Div {
    fn with_key(self, key: SheetKey, cx: &mut Context<HngApp>) -> Self {
        self.child(key.wired(cx))
    }
}

impl Render for HngApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let insets = window.insets();
        #[cfg(target_os = "android")]
        if let Some(panel) = self.equipment.clone() {
            let bottom = insets.safe_area.bottom.max(insets.ime.bottom);
            return div()
                .size_full()
                .relative()
                .bg(hng_desktop::equipment::page())
                .pt(insets.safe_area.top)
                .pb(bottom)
                // Held sideways, the camera or the buttons can be at a side.
                .pl(insets.safe_area.left)
                .pr(insets.safe_area.right)
                .child(panel)
                // The list goes out of sight instead of stopping at a hard edge.
                .when(insets.ime.bottom <= insets.safe_area.bottom, |d| {
                    d.child(div().absolute().bottom(bottom).left_0().right_0().h(px(20.)).bg(
                        gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(theme::canvas().opacity(0.), 0.),
                            gpui::linear_color_stop(theme::canvas(), 1.),
                        ),
                    ))
                });
        }
        let top = insets.safe_area.top;
        let safe_bottom = insets.safe_area.bottom;
        // The keyboard covers the bottom: keep the fields above it.
        let bottom = safe_bottom.max(insets.ime.bottom);
        let width = f32::from(window.viewport_size().width);
        #[cfg(not(target_os = "android"))]
        {
            self.now.sidebar = self.sidebar_for(width);
        }
        #[cfg(not(target_os = "android"))]
        let sidebar = self.now.sidebar;
        #[cfg(target_os = "android")]
        let sidebar = 0.;
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let width = {
            let available = width - sidebar - f32::from(insets.safe_area.left + insets.safe_area.right);
            #[cfg(target_os = "android")]
            {
                self.viewport = (available, f32::from(window.viewport_size().height - top - bottom));
                if self.wide_panel() || self.dual_pane() {
                    available.clamp(260., 1080.)
                } else if self.screen == Screen::Remote && !self.home_open {
                    // A phone's remote stays phone sized, with every key in reach.
                    available.clamp(260., 480.)
                } else {
                    available.clamp(260., 640.)
                }
            }
            #[cfg(target_os = "ios")]
            {
                let usable = (available - if sidebar > 0. { 24. } else { 0. }).clamp(260., 1080.);
                // An iPad's on-screen keyboard must not turn a portrait window into a landscape one.
                self.viewport = (usable, f32::from(window.viewport_size().height - top - safe_bottom));
                // One column on an iPad: no wider than a large phone, and centred.
                let remote_page = self.screen == Screen::Remote && usable >= 720.;
                // Settings read better in one column at any size.
                let one = !self.wide_panel() || sidebar > 0. && self.screen != Screen::Remote;
                let home = self.screen == Screen::Remote && self.home_open && self.home.editor.is_none();
                if one && home && crate::wall::is_ipad() {
                    usable.min(HOME_WIDTH)
                } else if one { usable.min(if sidebar > 0. || remote_page { 680. } else { 600. }) } else { usable }
            }
        };
        let dual = self.dual_pane();

        let now = {
            self.now.size = (
                f32::from(window.viewport_size().width - insets.safe_area.left - insets.safe_area.right),
                f32::from(window.viewport_size().height - top - safe_bottom),
            );
            #[cfg(target_os = "android")]
            {
                let window = window.viewport_size();
                self.now.short_side = f32::from(window.width.min(window.height));
            }
            let shown = self.now_playing_shown();
            // A sheet or an activity on its way hides it too. Not while drawing, since the status
            // bar changes the layout.
            cx.defer(move |_| crate::wall::whole_screen(shown));
            shown
        };
        // With nothing on there is nothing for a remote to work, so an activity is picked.
        if self.screen == Screen::Remote
            && self.tab == Tab::Activity
            && self.loaded
            && self.pending.is_none()
            && !matches!(self.current.state, 1 | 3)
            && self.running_activity().is_none()
        {
            self.home_open = true;
        }
        let home = self.screen == Screen::Remote
            && self.home_open
            && !now
            // Beside the remote only the carousel takes the whole window.
            && (!dual || self.carousel_shown());
        let remote = self.screen == Screen::Remote && !home && !now;
        let carousel = home && self.carousel_shown();
        if !carousel {
            self.home.carousel.put_away();
        }
        // The remote takes the keyboard whenever no text field is being typed in.
        if (remote || now) && self.mode != Mode::Keyboard && !self.focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        // A long list must not leave the next page or editor scrolled off screen.
        let scroll_id = match self.screen {
            Screen::Remote if home || dual => self.home.scroll_id(),
            Screen::Remote => "remote",
            Screen::Hubs if self.hubs.manual => "manual",
            Screen::Hubs => "hubs",
            Screen::HubPage => "hub-page",
            Screen::Remotes => "remotes",
            Screen::Plugins => self.plugins.scroll_id(),
            _ => "login",
        };
        let page_id = SharedString::from(match self.screen {
            Screen::Remote if !home => format!(
                "page-{:?}-{:?}-{}",
                self.tab,
                self.device_page,
                matches!(self.current.state, 1 | 3) || self.pending.is_some()
            ),
            _ => format!("page-{scroll_id}"),
        });
        if self.page_scroll.0 != page_id {
            self.page_scroll = (page_id.clone(), ScrollHandle::new());
        }
        let steady = remote && self.tab == Tab::Activity && self.switching();
        let page_scroll = self.page_scroll.1.clone();
        let body = match self.screen {
            Screen::Loading => div()
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .pt_12()
                .child(div().py_12().child(ui::hub_art_searching(128.)))
                .child(ui::screen_title(self.hub_name.clone()))
                .child(ui::subtitle("Connecting…"))
                .into_any_element(),
            Screen::Hubs => self.hubs_view(cx),
            Screen::SignIn => {
                self.sign_in_view(f32::from(window.viewport_size().height - top - bottom), cx)
            }
            Screen::Remote if now => div().into_any_element(),
            Screen::Remote if carousel => div().into_any_element(),
            Screen::Remote if home => self.home_view(cx),
            Screen::Remote if dual => self.home_view(cx),
            Screen::Remote => self.tab_view(width, cx),
            Screen::HubPage => self.hub_page_view(cx),
            Screen::Remotes => self.remotes_view(width, cx),
            Screen::Plugins => self.plugins_view(width, cx),
        };
        #[cfg(target_os = "android")]
        let show_sheet = remote || matches!(self.sheet, Some(Sheet::AndroidHelp | Sheet::Privacy));
        #[cfg(not(target_os = "android"))]
        let show_sheet = remote;
        let sheet = self
            .sheet
            .filter(|_| show_sheet && !dual)
            .map(|s| self.sheet_view(s, width, safe_bottom, cx));
        // The tabs sit under the remote, out of the way while the keyboard is up.
        let tabs_shown = remote && sidebar == 0. && insets.ime.bottom <= safe_bottom;
        let tab_bar = (tabs_shown && !dual).then(|| self.tab_bar(safe_bottom, cx));
        // A receiver's volume stays in reach, under the scrolling sections.
        let dock = if tabs_shown && !dual && self.sheet.is_none() && !self.wide_panel() {
            self.receiver_dock(cx)
        } else {
            None
        };
        // A swipe in from the left edge goes back, as it does everywhere on the phone.
        let edge = (sidebar == 0. && self.sheet.is_none() && !now && !dual && self.can_swipe_back()).then(|| {
            let end = cx.entity().downgrade();
            crate::press::pull(
                div().absolute().left_0().top(top + px(52.)).bottom(safe_bottom + px(60.)).w(px(14.)),
                self.pull_from.clone(),
                |_, _, _| {},
                move |by, window, cx| {
                    if by.x > px(60.) && by.x > by.y.abs() {
                        end.update(cx, |this, cx| this.swipe_back(window, cx)).ok();
                    }
                },
            )
        });
        let snack_bottom = if tabs_shown && !dual {
            safe_bottom + px(68.)
        } else {
            safe_bottom + px(16.)
        };
        let snack = self.snack.as_ref().map(|s| {
            // On an iPhone or iPad under the bar, so that it covers no keys while they are used.
            let place = div().absolute().left_4().right_4().flex().justify_center();
            let place = if cfg!(target_os = "ios") {
                place.top(top + px(56.))
            } else {
                place.bottom(snack_bottom)
            };
            let note = div()
                .w_full()
                .max_w(px(520.))
                .px_4()
                .py_3()
                .flex()
                .items_center()
                .gap_3()
                .rounded(px(18.))
                .bg(theme::key_raised())
                .border_1()
                .border_color(theme::border())
                .text_size(px(size::SUBTITLE))
                .shadow_lg()
                .child(if s.error {
                    ui::icon("alert", 20., theme::warning())
                } else {
                    ui::icon("check", 20., theme::live())
                })
                .child(div().flex_1().min_w_0()
                    .children(crate::platform_actions::control(&s.text, crate::platform_actions::Control::Text))
                    .child(s.text.clone()))
                .when_some(s.problem.clone(), |d, p| {
                    d.child(
                        div()
                            .id("snack-copy")
                            .children(crate::platform_actions::control("Copy", crate::platform_actions::Control::Button))
                            .flex_none()
                            .px_2()
                            .py_1()
                            .text_color(theme::accent())
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Copy")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.copy_problem(&p, cx)
                            })),
                    )
                })
                .with_animation(
                    SharedString::from(format!("snack-{}", s.text)),
                    Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                    |el, t| el.opacity(t).mt(px(-10. * (1. - t))),
                );
            place.child(note)
        });

        #[cfg(target_os = "android")]
        if dual && !now && !home {
            return self.dual_view(scroll_id, body, snack, insets, cx);
        }
        // In a resizable iPad window, iPadOS draws its window controls over the bar's left end.
        #[cfg(target_os = "ios")]
        let clear = {
            let margin = (f32::from(window.viewport_size().width) - width) / 2.;
            let inset = f32::from(gpui_platform_ios::ios::window_controls_inset());
            if inset > margin { (inset - margin + 8.).max(16.) } else { 0. }
        };
        #[cfg(not(target_os = "ios"))]
        let clear = 0.;
        let top_bar = self
            .top_bar(clear == 0. || width - clear >= 340., cx)
            .when(clear > 0. && sidebar == 0., |d| d.pl(px(clear)));
        // The sidebar says which Hub it is, and goes everywhere the bar does.
        let top_bar = if sidebar > 0. && matches!(self.screen, Screen::Remote | Screen::HubPage) {
            div().h(px(20.))
        } else {
            top_bar
        };
        #[cfg(not(target_os = "android"))]
        let side = (sidebar > 0. && !now && !carousel).then(|| {
            self.sidebar(top, safe_bottom, cx)
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(insets.safe_area.left + px(sidebar))
                .pl(insets.safe_area.left)
        });
        // On a tablet the first screens stand a little above the middle, not at the top.
        let lowered = if matches!(self.screen, Screen::Hubs | Screen::SignIn | Screen::Loading)
            && (crate::wall::is_ipad()
                || cfg!(target_os = "android")
                    && f32::from(window.viewport_size().width)
                        .min(f32::from(window.viewport_size().height))
                        >= 600.)
        {
            (f32::from(window.viewport_size().height) - 620.).max(0.) * 0.35
        } else {
            0.
        };
        let side_margin = if cfg!(any(target_os = "android", target_os = "ios")) {
            ((f32::from(window.viewport_size().width - insets.safe_area.left
                - insets.safe_area.right) - sidebar - width) / 2.).max(0.)
        } else {
            0.
        };
        // The remote's page with nothing on offers the same cards, and shows one starting.
        let choosing = remote
            && self.tab == Tab::Activity
            && self.loaded
            && (self.switching() || self.running_activity().is_none());
        // The page takes a little of the running activity's colour.
        let first = matches!(self.screen, Screen::Hubs | Screen::SignIn | Screen::Loading);
        let glow = ((!first || sidebar > 0.) && !now).then(|| {
            if home || choosing { self.home_light() } else { self.page_glow() }
        });
        #[cfg(target_os = "android")]
        let side = None::<Div>;

        let now_playing = now.then(|| self.now_playing_view(window, cx));
        let carousel = carousel.then(|| self.carousel_view(window, &insets, cx));

        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if this.focus.is_focused(window) {
                    this.hardware_key(&e.keystroke, true, e.is_held, cx);
                }
            }))
            .capture_any_mouse_down(cx.listener(|this, _, _, _| this.now_playing_touched()))
            .on_key_up(cx.listener(|this, e: &KeyUpEvent, window, cx| {
                if this.focus.is_focused(window) {
                    this.hardware_key(&e.keystroke, false, false, cx);
                }
            }))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme::canvas())
            .when(
                matches!(self.screen, Screen::Hubs | Screen::SignIn | Screen::Loading),
                |d| {
                    d.bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(gpui::rgb(0x102b42), 0.),
                        gpui::linear_color_stop(theme::canvas(), 0.58),
                    ))
                },
            )
            .text_color(theme::text())
            .text_size(px(size::ROW))
            .pt(top)
            .when(cfg!(any(target_os = "android", target_os = "ios")), |d| {
                d.pl(insets.safe_area.left + px(sidebar + side_margin))
                    .pr(insets.safe_area.right + px(side_margin))
            })
            .children(glow)
            .children(side)
            // The carousel has its own. Two with the same ids would take each other's taps.
            .when(carousel.is_none(), |d| d.child(top_bar).children(self.banner()))
            .child(
                div().id(scroll_id).flex_1().overflow_y_scroll().track_scroll(&page_scroll).child(
                    // At least the screen's height, so the remote can sit at its bottom.
                    div()
                        .min_h_full()
                        .flex()
                        .flex_col()
                        .px_4()
                        .pt_2()
                        .when(lowered > 0., |d| d.pt(px(lowered)))
                        .pb(if tabs_shown {
                            px(if self.compact_remote() { 6. } else { 16. })
                        } else {
                            bottom + px(16.)
                        })
                        .child(body)
                        // A page rises into place; Reduce Motion shows it at once.
                        .with_animation(
                            page_id,
                            Animation::new(Duration::from_millis(280)).with_easing(ease_out_quint()),
                            move |el, t| {
                                // The carousel left the artwork standing where this page has it.
                                if steady { el } else { el.relative().top(px(10. * (1. - t))).opacity(t) }
                            },
                        ),
                ),
            )
            .children(edge)
            .when(cfg!(target_os = "android") && !tabs_shown && safe_bottom > px(0.), |d| {
                d.child(fade_out(theme::canvas(), safe_bottom))
            })
            .children(dock)
            // Edge to edge, also where the column above is narrower.
            .children(tab_bar.map(|bar| bar.mx(-px(side_margin)).px(px(side_margin))))
            .when(sheet.is_some(), |d| d.children(crate::platform_actions::modal_start()))
            .children(sheet)
            .children(now_playing)
            .children(carousel)
            .children(snack)
    }
}

/// What scrolls on behind Android's navigation buttons goes out of sight below them.
fn fade_out(ground: Hsla, buttons: gpui::Pixels) -> Div {
    div().absolute().bottom_0().left_0().right_0().h(buttons + px(20.)).bg(gpui::linear_gradient(
        180.,
        gpui::linear_color_stop(ground.opacity(0.), 0.),
        gpui::linear_color_stop(ground, 0.5),
    ))
}

/// The remote key a keyboard key stands for: arrows, Return (OK), Escape or Delete (Back), Space
/// (Play), and letters and digits for the rest. Keys with Command, Control or Option are left to
/// the app (Command-Q).
fn keyboard_key(k: &gpui::Keystroke) -> Option<Key> {
    let m = &k.modifiers;
    if m.platform || m.control || m.alt || m.function {
        return None;
    }
    Some(match k.key.as_str() {
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "enter" => Key::Select,
        "escape" | "backspace" => Key::Back,
        "space" => Key::Play,
        "p" => Key::Pause,
        "[" => Key::Rewind,
        "]" => Key::FastForward,
        "h" => Key::Home,
        "x" => Key::Exit,
        "m" => Key::Mute,
        "i" => Key::Info,
        "g" => Key::Guide,
        "=" | "+" => Key::VolumeUp,
        "-" => Key::VolumeDown,
        "pageup" => Key::ChannelUp,
        "pagedown" => Key::ChannelDown,
        d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => {
            Key::Number(d.as_bytes()[0] - b'0')
        }
        _ => return None,
    })
}

// ---- Pieces -------------------------------------------------------------------------------------

/// The group a list's rows sit in.
fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(20.))
        .bg(theme::card())
        .border_1()
        .border_color(theme::border())
        .overflow_hidden()
}

/// A list row, 64 px or more, with a hairline above all but the first.
fn row(id: impl Into<ElementId>, hairline: bool) -> Stateful<Div> {
    div()
        .id(id)
        .min_h(px(68.))
        .px_4()
        .py_3()
        .flex()
        .items_center()
        .gap_3()
        .when(hairline, |d| d.border_t_1().border_color(theme::border()))
        .active(|s| s.bg(theme::key_raised()))
}

fn row_text(title: impl Into<SharedString>, detail: impl Into<SharedString>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(
            div()
                .text_size(px(size::ROW))
                .font_weight(FontWeight::MEDIUM)
                .truncate()
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(size::SUBTITLE))
                .text_color(theme::muted())
                .truncate()
                .child(detail.into()),
        )
}

/// A small pill button: Copy, Copy report, Clear.
fn copy_chip(id: &'static str) -> Stateful<Div> {
    copy_chip_id(id)
}

fn copy_chip_id(id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px_3()
        .py_1p5()
        .rounded_full()
        .bg(theme::key())
        .text_size(px(size::CAPTION))
        .active(|s| s.bg(theme::key_raised()))
}

fn sheet_title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(22.))
        .line_height(px(28.))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}

/// What the middle of a rocker holds: a label, or a key of its own with its icon.
enum Middle {
    Label(&'static str),
    Key(Key, &'static str),
}

fn key_id(key: Key) -> SharedString {
    format!("key-{key:?}").into()
}

/// "LG OLED TV" → "TV", "Denon AVR" → "AVR": the last word, for the state chips.
/// A key's icon on a larger key: a lit circle behind it while it is down.
fn lit(icon: &'static str, size: f32, side: f32, down: bool) -> Div {
    div()
        .size(px(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .when(down, |d| d.bg(theme::pressed()))
        .child(ui::icon(icon, size, if down { theme::accent() } else { theme::text() }))
}

fn short_name(name: &str) -> &str {
    // Without a note in brackets, as "Apple TV (network)" has.
    let cut = name.split('(').next().unwrap_or(name).trim();
    let name = if cut.is_empty() { name } else { cut };
    match name.split_whitespace().last() {
        // "Cinema 50" is better whole than as "50".
        Some(last) if !last.chars().any(|c| c.is_ascii_digit()) => last,
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names_leave_out_notes() {
        assert_eq!(short_name("LG OLED TV"), "TV");
        assert_eq!(short_name("Marantz Cinema (network)"), "Cinema");
        assert_eq!(short_name("Cinema 50"), "Cinema 50");
        assert_eq!(short_name("(network)"), "(network)");
        assert_eq!(short_name(""), "");
    }

    #[test]
    fn keyboard_keys() {
        let k = |s: &'static str| keyboard_key(&gpui::Keystroke::parse(s).unwrap());
        assert_eq!(k("up"), Some(Key::Up));
        assert_eq!(k("enter"), Some(Key::Select));
        assert_eq!(k("escape"), Some(Key::Back));
        assert_eq!(k("space"), Some(Key::Play));
        assert_eq!(k("7"), Some(Key::Number(7)));
        assert_eq!(k("cmd-q"), None);
        assert_eq!(k("ctrl-up"), None);
        assert_eq!(k("z"), None);
    }
}

fn sign_out_warning(
    started: u64,
    current: u64,
    removed: bool,
    confirmed: bool,
) -> Option<&'static str> {
    if started != current {
        return None;
    }
    match (removed, confirmed) {
        (true, true) => None,
        (true, false) => {
            Some("Signed out here. The Hub didn’t confirm sign-out. Access may still be active.")
        }
        (false, true) if cfg!(target_os = "android") => Some("Couldn’t remove the saved login from this device."),
        (false, false) if cfg!(target_os = "android") => Some("Couldn’t remove the saved login. The Hub didn’t confirm sign-out."),
        (false, true) => Some("Couldn’t remove the saved login from Keychain."),
        (false, false) => {
            Some("Couldn’t remove the saved login from Keychain. The Hub didn’t confirm sign-out.")
        }
    }
}

#[test]
fn sign_out_notices_are_scoped_to_the_original_screen() {
    assert!(sign_out_warning(1, 1, true, true).is_none());
    assert!(
        sign_out_warning(1, 1, true, false)
            .unwrap()
            .contains("didn’t confirm")
    );
    assert!(
        sign_out_warning(1, 1, false, true)
            .unwrap()
            .contains("Keychain")
    );
    assert!(
        sign_out_warning(1, 1, false, false)
            .unwrap()
            .contains("didn’t confirm")
    );
    assert!(sign_out_warning(1, 2, false, false).is_none());
}

fn announce_status(error: &HubError) {
    #[cfg(target_vendor = "apple")]
    if matches!(
        error,
        HubError::Unauthorized | HubError::Status(403 | 502..=504, _) | HubError::Unreachable(_)
    ) {
        announce_message(&error.to_string());
    }
    #[cfg(not(target_vendor = "apple"))]
    let _ = error;
}

fn announce_message(text: &str) {
    #[cfg(target_vendor = "apple")]
    {
        unsafe extern "C" {
            fn hng_announce_status(message: *const std::ffi::c_char);
        }
        let Ok(message) = std::ffi::CString::new(text) else {
            return;
        };
        // Only called from GPUI's main-thread update closures. Swift copies synchronously.
        unsafe { hng_announce_status(message.as_ptr()) };
    }
    #[cfg(not(target_vendor = "apple"))]
    let _ = text;
}
