//! Every sentence the plugin screens show, so the setup app and the phone app say the same
//! things. Where they differ (what "this" device is, whether it can read the Matter bridge's
//! log) a [`Device`] says which. Change the wording here, never in an app.

use crate::api::Problem;
use crate::{shown_size, Entry, NoRoom, Offer, Pairing, State};

/// Which app is speaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    /// The setup app on a computer, which may hold the Hub's SSH key.
    Computer,
    /// The phone app, which has no SSH.
    Phone,
}

impl Device {
    /// "this computer", "this phone".
    pub fn this(self) -> &'static str {
        match self {
            Self::Computer => "this computer",
            Self::Phone => "this phone",
        }
    }
}

/// A title and the sentence under it: a problem card, a notice, a screen's heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub detail: String,
}

impl Message {
    pub fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
        }
    }
}

/// What was being done when the Hub said no: "The Hub did not <doing>".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    Answer,
    ListPlugins,
    SignIn,
    TurnOnSignIn,
    Install,
    Remove,
    Restart,
}

impl Doing {
    fn words(self) -> &'static str {
        match self {
            Self::Answer => "answer",
            Self::ListPlugins => "list its plugins",
            Self::SignIn => "sign you in",
            Self::TurnOnSignIn => "turn its sign-in on",
            Self::Install => "install it",
            Self::Remove => "remove it",
            Self::Restart => "restart it",
        }
    }
}

/// A sentence from a fragment: a capital first letter and a full stop.
pub fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let mut out: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => return String::new(),
    };
    if !out.ends_with('.') {
        out.push('.');
    }
    out
}

// The flow.

/// The flow's title, over its steps.
pub const FLOW_TITLE: &str = "Plugins for your Hub";
/// The flow's steps.
pub const STEPS: [&str; 3] = ["Hub", "Plugins", "Done"];

/// The choice that opens the library: the setup app's start screen.
pub fn start_choice() -> Message {
    Message::new(
        "Add plugins to a Hub",
        "Such as the Matter bridge for Apple Home and Google Home. Install, update or remove \
         them; none is needed.",
    )
}

/// The optional step at the end of a Hub's setup.
pub fn after_setup(device: Device) -> Message {
    Message::new(
        "Add plugins? (optional)",
        match device {
            Device::Computer => {
                "Such as the Matter bridge for Apple Home and Google Home. You can also add \
                 them later from this app's start screen."
            }
            Device::Phone => {
                "Such as the Matter bridge for Apple Home and Google Home. You can also add \
                 them later from this app."
            }
        },
    )
}

/// The offer an app makes unasked for a built-in plugin the Hub lacks ([`crate::missing`]).
pub fn missing_offer(offer: &Offer) -> Message {
    match offer.pairing {
        Some(Pairing::Matter) => Message::new(
            "Add Matter support",
            "Your Hub has no Matter bridge yet. With it, Apple Home and Google Home show the \
             Hub's activities as switches and the remote's keys as buttons, locally, with no \
             cloud.",
        ),
        None => Message::new(format!("Add {}", offer.name), offer.description.clone()),
    }
}

/// The Hub step: which Hub.
pub fn which_hub(device: Device) -> Message {
    Message::new(
        "Which Hub gets plugins?",
        format!(
            "A Hub that runs Harmony-NG, on the same network as {}.",
            device.this()
        ),
    )
}

// Sign-in.

pub const USER_NAME: &str = "User name";
pub const USER_NAME_HINT: &str = "For example admin";
pub const PASSWORD: &str = "Password";
pub const PASSWORD_HINT: &str = "Its password";
pub const PASSWORD_AGAIN: &str = "Password again";
pub const PASSWORD_AGAIN_HINT: &str = "The same";

/// The sign-in screen's heading, for a Hub with its sign-in off (`turn_on`) or on.
pub fn sign_in_heading(address: &str, turn_on: bool) -> Message {
    if turn_on {
        Message::new(
            "Turn on the Hub's sign-in",
            format!(
                "The Hub at {address} has no admin account yet. Keep the password somewhere safe."
            ),
        )
    } else {
        Message::new(
            "Sign in to your Hub",
            format!("The Hub at {address} asks for an admin account: the one of its web UI."),
        )
    }
}

/// The warning above the form when the Hub's sign-in is off.
pub fn sign_in_off() -> Message {
    Message::new(
        "Sign-in is off on this Hub",
        "Anyone on your network can change it, and a plugin runs with full rights on it, so the \
         Hub installs plugins only with sign-in on. Make its admin account here: the web UI \
         asks for it from then on.",
    )
}

/// The form's button.
pub fn sign_in_button(turn_on: bool) -> &'static str {
    if turn_on {
        "Turn on sign-in"
    } else {
        "Sign in"
    }
}

/// While the sign-in runs.
pub fn signing_in(turn_on: bool) -> &'static str {
    if turn_on {
        "Turning sign-in on…"
    } else {
        "Signing in…"
    }
}

/// The form, checked before anything is sent. A new account (`turn_on`) needs a password of 8
/// characters or more, typed twice.
pub fn check_account(
    username: &str,
    password: &str,
    confirm: &str,
    turn_on: bool,
) -> Result<(), Message> {
    let problem = if username.trim().is_empty() {
        Some(("Type a user name", "The account's name, such as admin."))
    } else if password.is_empty() {
        Some((
            "Type the password",
            "The sign-in needs the account's password.",
        ))
    } else if turn_on && password.chars().count() < 8 {
        Some((
            "Use a longer password",
            "At least 8 characters: the account can install software on the Hub.",
        ))
    } else if turn_on && password != confirm {
        Some((
            "The two passwords differ",
            "Type the same password in both fields.",
        ))
    } else {
        None
    };
    match problem {
        Some((title, detail)) => Err(Message::new(title, detail)),
        None => Ok(()),
    }
}

// Problems.

/// The Hub could not be reached; `detail` is the app's own error.
pub fn no_answer(detail: &str) -> Message {
    Message::new(
        "The Hub did not answer",
        format!(
            "{}. Check that it is on and on this network, then try again.",
            sentence(detail).trim_end_matches('.')
        ),
    )
}

/// `/api/auth/me` answered 404: a Harmony-NG older than plugins.
pub fn no_plugin_support() -> Message {
    Message::new(
        "This Hub's Harmony-NG has no plugins",
        "It is older than the plugin support: update it first, from the start screen.",
    )
}

/// What the screens say about a [`Problem`].
pub fn problem(problem: &Problem, doing: Doing, device: Device) -> Message {
    match problem {
        Problem::SignInOff => Message::new(
            "The Hub's sign-in is off",
            "It installs plugins only with sign-in on, because a plugin runs with full rights on \
             the Hub. Go back and look at the Hub again to turn it on.",
        ),
        Problem::SignInNeeded => Message::new(
            "Signed out",
            "The Hub ended the session (after 24 hours, or a change of accounts). Sign in again.",
        ),
        Problem::WrongPassword => Message::new(
            "Wrong user name or password",
            "Use the account of the Hub's web UI, an admin. Letters are case-sensitive.",
        ),
        Problem::Locked { seconds } => Message::new(
            "Too many wrong passwords",
            format!(
                "The Hub waits {seconds} seconds before it takes another try from {}.",
                device.this()
            ),
        ),
        Problem::Refused { message, .. } => Message::new(
            format!("The Hub did not {}", doing.words()),
            sentence(message),
        ),
        Problem::BadAnswer(detail) => Message::new(
            "The Hub's answer was not understood",
            format!(
                "{} Its Harmony-NG may be older than this app: update it first.",
                sentence(detail)
            ),
        ),
    }
}

/// An install stopped by [`crate::fits`]: nothing was sent.
pub fn no_room(name: &str, no_room: NoRoom) -> Message {
    Message::new(
        format!("Not enough room on the Hub for {name}"),
        format!(
            "It needs {} free and the Hub has {}. Remove a plugin you do not use, or the custom \
             icons you uploaded, then try again. Nothing was changed.",
            shown_size(no_room.need),
            shown_size(no_room.free)
        ),
    )
}

// The library.

/// The library's heading.
pub fn library_heading() -> Message {
    Message::new(
        "Add plugins to your Hub?",
        "Plugins add to what the Hub does; none is needed. The Hub downloads each one itself and \
         checks it against its published checksum before it installs it.",
    )
}

pub const HUB: &str = "Hub";
pub const FREE_FOR_PLUGINS: &str = "Free for plugins";

/// An empty library.
pub fn nothing_to_show() -> Message {
    Message::new(
        "No plugins to show",
        "The Hub lists none, and its repositories did not answer.",
    )
}

/// The line under a plugin's name: its version and state.
pub fn row_line(entry: &Entry) -> String {
    let offered = entry.offer.as_ref().map(|o| o.version.as_str());
    let installed = entry
        .installed
        .as_ref()
        .map(|i| i.version.as_str())
        .unwrap_or_default();
    match (entry.state(), offered) {
        (State::Available, Some(v)) => format!("Version {v} · not installed"),
        (State::Current, _) => format!("Installed, version {installed}"),
        (State::UpdateAvailable { installed }, Some(v)) => {
            format!("Installed, version {installed} · {v} is available")
        }
        (State::InstalledOnly, _) => {
            format!("Installed, version {installed} · not offered by any catalog")
        }
        _ => String::new(),
    }
}

/// Why the Hub cannot run an offer, when it cannot.
pub fn incompatible(entry: &Entry) -> Option<String> {
    entry.offer.as_ref().filter(|o| !o.compatible).map(|o| {
        sentence(
            o.incompatible_reason
                .as_deref()
                .unwrap_or("This Hub cannot run it."),
        )
    })
}

pub const INSTALL: &str = "Install";
pub const UPDATE: &str = "Update";
pub const REMOVE: &str = "Remove";
pub const BACK: &str = "Back";
pub const DONE: &str = "Done";
/// The last button when the library was opened from the end of a Hub's setup.
pub const FINISH: &str = "Finish";
pub const MORE_PLUGINS: &str = "More plugins";

/// The install button of an entry, if it has one.
pub fn install_button(entry: &Entry) -> Option<&'static str> {
    match entry.state() {
        State::Available => Some(INSTALL),
        State::UpdateAvailable { .. } => Some(UPDATE),
        _ => None,
    }
}

pub const INSTALLING: &str = "The Hub downloads and installs it (up to two minutes)…";
pub const REMOVING: &str = "Removing…";

/// After a removal.
pub fn removed(name: &str) -> String {
    format!("{name} was removed. Its settings stay on the Hub, for a later install.")
}

// After an install.

pub const PLUGIN: &str = "Plugin";
pub const VERSION: &str = "Version";

/// The last step's heading.
pub fn done(pairing: Option<Pairing>, updated: bool) -> Message {
    match (pairing, updated) {
        (Some(Pairing::Matter), true) => Message::new(
            "The Matter bridge is updated",
            "It kept its pairings: Apple Home and Google Home find it again by themselves \
             within a minute.",
        ),
        (Some(Pairing::Matter), false) => matter_heading(),
        (None, updated) => Message::new(
            if updated {
                "The plugin is updated"
            } else {
                "The plugin is installed"
            },
            "It runs on the Hub now. Its settings are on the web UI's Plugins page.",
        ),
    }
}

/// The Matter pairing screen's heading.
pub fn matter_heading() -> Message {
    Message::new(
        "Add your Hub to your home app",
        "The Matter bridge runs on the Hub now. Add it to Apple Home or Google Home once: each \
         activity becomes a switch you can ask Siri or Google for, and the remote's smart-home \
         keys become buttons.",
    )
}

/// The home apps the bridge pairs with. The user picks one; either works, and both can share
/// the bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeApp {
    Apple,
    Google,
}

impl HomeApp {
    pub const ALL: [HomeApp; 2] = [HomeApp::Apple, HomeApp::Google];

    pub fn name(self) -> &'static str {
        match self {
            Self::Apple => "Apple Home",
            Self::Google => "Google Home",
        }
    }
}

/// Above the choice of home app.
pub const WHICH_HOME_APP: &str = "Which home app do you use?";
/// The label of the code under the QR code.
pub const SETUP_CODE: &str = "Setup code";
/// While the codes are read from the bridge.
pub const READING_CODE: &str = "Reading the bridge's code…";
/// Under the QR code, on a computer.
pub const SCAN_HINT: &str = "Scan it with your phone's home app.";

/// How to add the bridge in `app`, numbered steps. On a phone the QR code cannot be scanned (it
/// is on the same screen), so the steps say to type the code.
pub fn home_steps(app: HomeApp, device: Device) -> Vec<String> {
    let scan = device == Device::Computer;
    match app {
        HomeApp::Apple => vec![
            "On your iPhone or iPad, open the Home app and tap + › Add Accessory.".to_owned(),
            if scan {
                "Point the camera at the QR code. Or tap More options… and type the setup code."
            } else {
                "Tap More options…, then type the setup code below."
            }
            .to_owned(),
            "It says Uncertified Accessory: tap Add Anyway. The bridge is open source and not \
             certified by the Connectivity Standards Alliance; it talks only to your Hub, on \
             your network."
                .to_owned(),
            "Choose a room and finish. Each activity is a switch: \u{201c}Hey Siri, turn on Watch \
             TV.\u{201d} Away from home and in automations, Apple Home needs a home hub: an Apple \
             TV or a HomePod."
                .to_owned(),
        ],
        HomeApp::Google => vec![
            "Once, before the first pairing: Google Home adds an uncertified bridge only for an \
             account that declares it. At console.home.google.com, signed in with your Google \
             account, create a project and add a Matter integration: Control Bridge, Vendor ID \
             0xFFF1, Product ID 0x8001."
                .to_owned(),
            "In the Google Home app, tap + › Device › New device, choose your home, then \
             Matter-enabled device."
                .to_owned(),
            if scan {
                "Scan the QR code, or tap Set up without QR code and type the setup code."
            } else {
                "Tap Set up without QR code and type the setup code below."
            }
            .to_owned(),
            "Google pairs it through a Google Matter hub on your network, such as a Nest Hub, \
             Nest Hub Max or Nest Mini. Then each activity is a switch: \u{201c}Hey Google, turn on \
             Watch TV.\u{201d}"
                .to_owned(),
        ],
    }
}

/// How the pairing stands, under the steps.
pub fn pairing_status(status: crate::matter::Status, minutes_left: Option<u64>) -> Message {
    use crate::matter::Status;
    match status {
        Status::Unknown => Message::new(
            "Checking the bridge…",
            "This screen asks the Hub every few seconds whether the bridge has joined a home.",
        ),
        Status::Waiting => match minutes_left {
            Some(0) => Message::new(
                "The 15 minutes have passed",
                "The bridge accepts a home only for 15 minutes after it starts. Start pairing \
                 again, then add it in your home app.",
            ),
            Some(n) => Message::new(
                "Waiting for your home app",
                format!(
                    "The bridge accepts a home for {n} more minute{}. This screen notices when \
                     it joins.",
                    if n == 1 { "" } else { "s" }
                ),
            ),
            None => Message::new(
                "Waiting for your home app",
                "The bridge accepts a home for 15 minutes after it starts. If your home app \
                 cannot find it, start pairing again. This screen notices when it joins.",
            ),
        },
        Status::JustPaired => Message::new(
            "Your Hub is in your home",
            "The bridge joined it. The activities show as switches within a minute, and the \
             remote's smart-home keys as buttons.",
        ),
        Status::AlreadyPaired => Message::new(
            "The bridge is in a home already",
            "To add it to another app as well, open pairing from the one it is in: in Apple \
             Home, the bridge's settings › Turn On Pairing Mode; in Google Home, its settings › \
             Linked Matter apps & services. Type the code that shows in the other app.",
        ),
    }
}

/// Restarts the bridge, which opens the 15 minutes again.
pub const PAIR_AGAIN: &str = "Start pairing again";
pub const PAIRING_AGAIN: &str = "Restarting the bridge…";
/// Under that button.
pub const PAIR_AGAIN_DETAIL: &str =
    "Restarts the bridge on the Hub: it accepts a home for 15 more minutes. The code stays the same.";
/// On the library's row of an installed Matter bridge.
pub const PAIR: &str = "Add to home app";

/// When the codes cannot be read.
pub fn no_codes(device: Device) -> Message {
    match device {
        Device::Computer => Message::new(
            "This computer cannot read the bridge's code",
            "It needs the Hub's SSH key, which the install leaves on the computer that set up \
             the Hub. Open this screen in the setup app on that computer.",
        ),
        Device::Phone => Message::new(
            "This phone cannot read the bridge's code",
            "Only the computer that set up the Hub holds its SSH key. Open Plugins in the \
             Harmony-NG setup app on that computer: it shows the QR code and the setup code.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::built_in;
    use crate::tests::{installed, offer};

    #[test]
    fn the_account_is_checked_before_anything_is_sent() {
        assert_eq!(check_account("admin", "pw", "", false), Ok(()));
        assert_eq!(
            check_account(" ", "pw", "", false).unwrap_err().title,
            "Type a user name"
        );
        assert_eq!(
            check_account("admin", "short", "short", true)
                .unwrap_err()
                .title,
            "Use a longer password"
        );
        assert_eq!(
            check_account("admin", "long enough", "long enougj", true)
                .unwrap_err()
                .title,
            "The two passwords differ"
        );
        assert_eq!(
            check_account("admin", "long enough", "long enough", true),
            Ok(())
        );
    }

    #[test]
    fn rows_say_version_and_state() {
        let available = Entry {
            offer: Some(offer("x", "1.1.0")),
            installed: None,
        };
        assert_eq!(row_line(&available), "Version 1.1.0 · not installed");
        assert_eq!(install_button(&available), Some("Install"));
        let update = Entry {
            offer: Some(offer("x", "1.1.0")),
            installed: Some(installed("x", "1.0.0")),
        };
        assert_eq!(
            row_line(&update),
            "Installed, version 1.0.0 · 1.1.0 is available"
        );
        assert_eq!(install_button(&update), Some("Update"));
        let only = Entry {
            offer: None,
            installed: Some(installed("x", "1.0.0")),
        };
        assert_eq!(
            row_line(&only),
            "Installed, version 1.0.0 · not offered by any catalog"
        );
        assert_eq!(install_button(&only), None);
    }

    #[test]
    fn the_devices_differ_only_where_they_must() {
        let locked = Problem::Locked { seconds: 2 };
        assert!(problem(&locked, Doing::SignIn, Device::Phone)
            .detail
            .ends_with("from this phone."));
        let refused = Problem::Refused {
            status: 400,
            message: "currently in use by device 'Lamp'".into(),
        };
        let m = problem(&refused, Doing::Remove, Device::Computer);
        assert_eq!(m.title, "The Hub did not remove it");
        assert_eq!(m.detail, "Currently in use by device 'Lamp'.");
        assert!(no_codes(Device::Computer).detail.contains("SSH key"));
        assert!(no_codes(Device::Phone).title.contains("phone"));
    }

    #[test]
    fn the_home_app_steps_fit_the_device() {
        for app in HomeApp::ALL {
            let computer = home_steps(app, Device::Computer);
            let phone = home_steps(app, Device::Phone);
            assert_eq!(computer.len(), 4);
            assert!(computer.iter().any(|s| s.contains("QR code")), "{app:?}");
            assert!(!phone
                .iter()
                .any(|s| s.contains("Scan") || s.contains("Point the camera")));
        }
        assert!(home_steps(HomeApp::Google, Device::Computer)[0].contains("0xFFF1"));
        use crate::matter::Status;
        assert!(pairing_status(Status::Waiting, Some(1))
            .detail
            .contains("1 more minute."));
        assert!(pairing_status(Status::Waiting, Some(0))
            .title
            .contains("passed"));
        assert_eq!(matter_heading(), done(Some(Pairing::Matter), false));
    }

    #[test]
    fn no_room_gives_both_sizes() {
        let m = no_room(
            "Matter bridge",
            NoRoom {
                need: 2_500_000,
                free: 1_900_000,
            },
        );
        assert_eq!(m.title, "Not enough room on the Hub for Matter bridge");
        assert!(m
            .detail
            .starts_with("It needs 2.4 MB free and the Hub has 1.8 MB."));
    }

    #[test]
    fn matter_is_offered_as_matter_support() {
        assert_eq!(missing_offer(&built_in()[0]).title, "Add Matter support");
    }
}
