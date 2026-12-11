//! The install: the phases of `docs/APP_TOOLS_DESIGN.md` 8.1 after Wi-Fi, run one after the
//! other, each with a one-line result or a reason to stop.
//!
//! In the app today: the network check before anything changes, and the check at the end that
//! Harmony-NG answers. Both only read. The phases between them change the Hub (root, backup,
//! the Linux 6.18 system, the deploy) and are still the command-line tools: on a real Hub the
//! install stops after the network check and gives those commands. The simulated Hub
//! (`HNG_SIMULATE=1`) runs every phase, for trying the screens.

use std::time::Duration;

use hng_core::hub::status::{self, System};
use hng_core::net::Host;

use crate::detect::Backend;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Network,
    Key,
    Root,
    Backup,
    System,
    Deploy,
    Check,
}

pub const PHASES: [Phase; 7] = [
    Phase::Network,
    Phase::Key,
    Phase::Root,
    Phase::Backup,
    Phase::System,
    Phase::Deploy,
    Phase::Check,
];

impl Phase {
    pub fn title(self) -> &'static str {
        match self {
            Self::Network => "Find the Hub on your network",
            Self::Key => "Make this computer's key for the Hub",
            Self::Root => "Open the Hub for the install",
            Self::Backup => "Back up everything on the Hub",
            Self::System => "Switch the Hub to its new system",
            Self::Deploy => "Install Harmony-NG",
            Self::Check => "Check that Harmony-NG answers",
        }
    }

    /// What it is doing, shown while it runs.
    pub fn doing(self) -> &'static str {
        match self {
            Self::Network => "asking the Hub",
            Self::Key => "making the key",
            Self::Root => "the Hub restarts",
            Self::Backup => "copying to this computer",
            Self::System => "writing; the Hub restarts",
            Self::Deploy => "copying files",
            Self::Check => "asking Harmony-NG",
        }
    }
}

/// What the install needs to know about the Hub.
#[derive(Debug, Clone)]
pub struct Target {
    /// The Hub's address on the network.
    pub address: String,
}

/// What a finished install found.
#[derive(Debug, Clone)]
pub struct Installed {
    pub address: String,
    pub version: Option<String>,
    pub web_ui: Option<String>,
}

/// A phase that went through: its result in a few words, and at the end what was installed.
#[derive(Debug, Clone)]
pub struct Ran {
    pub summary: String,
    pub installed: Option<Installed>,
}

impl Ran {
    fn done(summary: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            installed: None,
        }
    }
}

/// Why the install stopped, and what to do: commands to run, when there are.
#[derive(Debug, Clone)]
pub struct Stop {
    pub title: String,
    pub detail: String,
    pub commands: Vec<String>,
    /// The phase is not in the app yet: it did not run, rather than failed.
    pub not_in_app: bool,
}

impl Stop {
    fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            commands: Vec::new(),
            not_in_app: false,
        }
    }
}

/// Runs one phase; blocking, so it runs off the UI thread.
pub fn run(backend: Backend, phase: Phase, target: &Target) -> Result<Ran, Stop> {
    match backend {
        Backend::Simulated => simulated(phase, target),
        Backend::Usb => match phase {
            Phase::Network => find_on_network(target),
            Phase::Check => check_installed(target),
            _ => Err(not_in_app_yet(target)),
        },
    }
}

/// The phases that change the Hub are still the command-line tools.
pub fn not_in_app_yet(target: &Target) -> Stop {
    Stop {
        title: "The next steps are not in this app yet".to_owned(),
        detail: "Opening the Hub, the backup and the install are being moved into this app. \
                 Until then, finish with these commands, run in the Harmony-NG folder on this \
                 computer, one after the other. Keep the Hub plugged in."
            .to_owned(),
        commands: vec![
            format!("python tools/root_hub_usb.py --hub-ip {}", target.address),
            format!("python tools/install_kernel6.py {}", target.address),
        ],
        not_in_app: true,
    }
}

fn host(target: &Target) -> Result<Host, Stop> {
    Host::parse(&target.address).map_err(|e| {
        Stop::new(
            "The Hub's address is not usable",
            format!("{e}. Go back to the Wi-Fi step and check that the Hub has an address."),
        )
    })
}

/// The install talks to the Hub over the network from here on: check that this computer
/// reaches it, and that it runs the stock firmware.
fn find_on_network(target: &Target) -> Result<Ran, Stop> {
    let found = status::over_network(&host(target)?).map_err(|e| {
        Stop::new(
            format!("This computer cannot reach the Hub at {}", target.address),
            format!(
                "{e}. This computer and the Hub must be on the same network. Some routers keep \
                 Wi-Fi devices apart (a guest network, or \"AP isolation\"): join this computer \
                 to the Hub's network and try again."
            ),
        )
    })?;
    match found.system {
        System::Stock { .. } => Ok(Ran::done(format!("at {}", target.address))),
        System::HarmonyNg => Err(Stop::new(
            "This Hub runs Harmony-NG already",
            "There is nothing to install. Its web UI updates it.",
        )),
        System::Unknown => Err(Stop::new(
            "The Hub's answer is not the stock firmware's",
            "Unplug it, plug it in again and start over.",
        )),
    }
}

/// The end: Harmony-NG answers at the address, with its version and web UI.
fn check_installed(target: &Target) -> Result<Ran, Stop> {
    let found = status::over_network(&host(target)?).map_err(|e| {
        Stop::new(
            "Harmony-NG does not answer yet",
            format!("{e}. Give the Hub a minute after its restart, then try again."),
        )
    })?;
    if found.system != System::HarmonyNg {
        return Err(Stop::new(
            "The Hub still runs the stock firmware",
            "The install did not take. Try again; the backup on this computer is kept.",
        ));
    }
    Ok(Ran {
        summary: found
            .version
            .as_ref()
            .map_or_else(|| "answers".to_owned(), |v| format!("version {v}")),
        installed: Some(Installed {
            address: target.address.clone(),
            version: found.version,
            web_ui: found.web_ui,
        }),
    })
}

fn simulated(phase: Phase, target: &Target) -> Result<Ran, Stop> {
    let (seconds, summary) = match phase {
        Phase::Network => (2, format!("at {}", target.address)),
        Phase::Key => (1, "made".to_owned()),
        Phase::Root => (5, "SSH open".to_owned()),
        Phase::Backup => (4, "2.1 MB saved".to_owned()),
        Phase::System => (6, "Linux 6.18".to_owned()),
        Phase::Deploy => (5, "Harmony-NG 4.0.0".to_owned()),
        Phase::Check => (2, "version 4.0.0".to_owned()),
    };
    std::thread::sleep(Duration::from_secs(seconds));
    let installed = (phase == Phase::Check).then(|| Installed {
        address: target.address.clone(),
        version: Some("4.0.0".to_owned()),
        web_ui: Some(format!("http://{}:8089/", target.address)),
    });
    Ok(Ran { summary, installed })
}
