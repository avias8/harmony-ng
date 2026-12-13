//! Local, read-only diagnostics and the same setup data used by the apps.
use crate::{api::Reply, policy::Config};
use hng_core::hub::{
    backup, deploy, discover,
    plugins::{
        self,
        devices::Thing,
        text::{self, Device, HomeApp},
    },
    preflight,
    remotes::{design::DecorKind, Model},
    rollback, status,
};
use serde_json::{json, Value};

pub fn usb(cfg: &Config) -> Reply {
    let hub = status::over_usb().map_err(|_| {
        "USB Hub unavailable. Check the data cable, close competing USB tools and wait for startup."
    })?;
    let alias = hub
        .unit
        .and_then(|unit| cfg.hubs.iter().find(|(_, h)| h.matches(unit)));
    let ip = hub.wifi.as_ref().and_then(|w| w.address.as_deref());
    let connected = hub.wifi.as_ref().is_some_and(|w| w.is_connected());
    Ok(
        json!({"model":hub.model.name(),"system":hub.system,"wifi_connected":connected,
            "matched_alias":alias.map(|(name,_)|name),
            "address_matches":alias.map(|(_,h)|Some(h.address.to_string()).as_deref()==ip),
            "guidance":if !connected {"Check Wi-Fi in Setup."} else if alias.is_some() {"Check the release and backups. The owner starts installation in Setup."} else {"No stock USB identity match. Verify enrollment or use network diagnostics for an installed Hub."}
        }),
    )
}

pub fn discovery(cfg: &Config) -> Reply {
    if cfg.hubs.is_empty() {
        return Ok(json!({"hubs":[]}));
    }
    let found = discover::discover(discover::LISTEN);
    let hubs = cfg
        .hubs
        .iter()
        .map(|(alias, hub)| {
            let same = found.iter().find(|f| hub.matches_serial(&f.id));
            json!({"hub":alias,"advertised":same.is_some(),
            "address_matches":same.map(|f|f.address==hub.address),
            "auth_enabled":same.map(|f|f.auth)})
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"hubs":hubs,"note":"Stock Logitech firmware does not advertise Harmony-NG. An absent reply can also mean multicast is unavailable."}),
    )
}

pub fn preflight_report(cfg: &Config) -> Reply {
    let release = cfg
        .release
        .as_deref()
        .ok_or("No release folder configured.")?;
    let payload = deploy::Payload::in_folder(release);
    preflight::validate_files(release)
        .map_err(|_| "Release files failed validation. Run Setup for the local file details.")?;
    let base = release.join(backup::BACKUP_DIR);
    let backups=cfg.hubs.iter().map(|(alias,hub)|{
        let matches=rollback::fingerprint_backups(&base, &hub.fingerprint);
        let valid=matches.first().map(|entry|rollback::RollbackRequest::new(&entry.dir,release,false).load().is_ok());
        json!({"hub":alias,"matching_partition_sets":matches.len(),"newest_passes_offline_checks":valid})
    }).collect::<Vec<_>>();
    Ok(
        json!({"files_valid":true,"version":payload.version(),"platform":payload.platform(),"recovery":backups,
        "scope":"Local files only. Setup checks write access and the connected Hub before installation. Only the owner may start it."}),
    )
}

pub fn models() -> Value {
    let models=Model::ALL.map(|model|{
        let design=model.design();
        json!({"name":model.name(),"family":model.family().name(),"screen":design.screen.is_some(),
            "physical_keys":design.keys.len(),"printed_touch_keys":design.decor.iter().filter(|d|d.kind==DecorKind::TouchKey).map(|d|d.caption).collect::<Vec<_>>()})
    });
    json!({"models":models,"notes":["Printed touch keys do not light.","Companion uses HA1 and HA2 for lights down the left column and HA3 and HA4 for plugs down the right.","The Pro 2400 body still needs physical confirmation."]})
}

pub fn guide() -> Value {
    let equipment=Thing::ALL.map(|thing|json!({"device":text::thing_name(thing),
        "plugins":thing.plugins().iter().map(|(id,role)|json!({"id":id,"role":format!("{role:?}")})).collect::<Vec<_>>(),
        "note":text::thing_note(thing).map(|note|note.detail)}));
    let built_in = plugins::built_in()
        .into_iter()
        .map(|o| json!({"id":o.id,"version":o.version}))
        .collect::<Vec<_>>();
    json!({
        "steps":["Connect one Hub by USB data cable. Confirm the intended Hub and Wi-Fi in Setup.",
            "Check the release and backups. Keep the computer awake and the USB cable connected.",
            "Windows owner-key Setup requires a Hub that already accepts the owner key. The owner confirms the target and starts installation. Stop if the backup fails.",
            "After restart check discovery and the Hub version. Set up Matter before optional plugins. Check touchscreen firmware separately."],
        "equipment":equipment,"built_in":built_in,
        "source_warning":"The same plugin ID can have different publishers. Never replace a paired plugin based on version alone.",
        "matter":{"privacy":"Only the owner scans or enters the code in the home app. Never paste it into chat.",
            "apple_home":text::home_steps(HomeApp::Apple,Device::Computer),
            "google_home":text::home_steps(HomeApp::Google,Device::Computer),
            "alexa":text::home_steps(HomeApp::Alexa,Device::Computer)}
    })
}
