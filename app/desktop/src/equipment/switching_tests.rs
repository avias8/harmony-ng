use super::*;
use gpui::TestAppContext;
use std::sync::{
    atomic::{AtomicUsize, Ordering::SeqCst},
    Arc, Mutex,
};

type Log = Arc<Mutex<Vec<(String, Value)>>>;
fn tv(key: &str, profile: Value) -> Value {
    let mut row = json!({"id":key,"name":"Samsung TV","manufacturer":"Samsung","type":"TV","controlPort":7,"private":{"keep":[1]},
        "commands":["Source","DirectionDown","DirectionUp","Select","InputNext","PowerOn",
            {"name":"InputHDMI1","commandId":"a"},"InputHdmi2","InputTV","Twin","twin"]});
    if !profile.is_null() {
        row["inputSwitching"] = profile;
    }
    row
}
fn menu() -> Value {
    json!({"mode":"current","inputs":["TV","HDMI 1","HDMI 2","HDMI 3"],"open":"Source","next":"DirectionDown",
        "previous":"DirectionUp","confirm":"Select","menuDelayMs":700,"stepDelayMs":300})
}
fn activity(key: &str, name: &str, members: Value, targets: Value) -> Value {
    json!({"id":key,"name":name,"type":"Custom","icon":"Default","order":1,"deviceIds":members,"custom":{"keep":key},
        "startSequence":[{"type":"Command","deviceId":"1","command":"PowerOn","commandId":"p","hold":90}],
        "stopSequence":[{"type":"Command","deviceId":"1","command":"PowerOn"}],"inputTargets":targets})
}
/// Two identical televisions and a receiver, so only IDs tell them apart.
fn demo() -> Link {
    let mut receiver = tv(
        "3",
        json!({"mode":"direct","inputs":["InputTV","InputHDMI1"]}),
    );
    receiver["name"] = json!("Receiver");
    Link::preview(vec![tv("1", menu()), tv("2", menu()), receiver], vec![]).with_activities(
        vec![
            activity(
                "10",
                "Watch",
                json!(["1", "3"]),
                json!({"1":"TV","3":"InputTV"}),
            ),
            activity("11", "Play", json!(["1", "2"]), json!({"1":"HDMI 2"})),
            activity("12", "Bedroom", json!(["2"]), json!({"2":"HDMI 1"})),
        ],
        &[("1", "TV")],
    )
}
/// A live link to the simulated Hub. `meddle` can answer a call itself.
fn live(
    hub: &Link,
    meddle: impl Fn(&Link, &str, &Value) -> Option<Result<Value>> + Send + Sync + 'static,
) -> (Link, Log) {
    let log = Log::default();
    let (seen, hub) = (log.clone(), hub.clone());
    let link = Link::live(move |call| {
        let body: Value = call
            .body
            .as_deref()
            .map_or(Value::Null, |b| serde_json::from_str(b).unwrap());
        if !body.is_null() {
            seen.lock().unwrap().push((call.path.into(), body.clone()));
        }
        meddle(&hub, call.path, &body).unwrap_or_else(|| hub.call(call))
    });
    (link, log)
}
fn plain(hub: &Link) -> (Link, Log) {
    live(hub, |_, _, _| None)
}
fn form(link: &Link, key: &str) -> Form {
    Form::new(Snapshot::read(link, key).unwrap())
}
fn stored(hub: &Link, key: &str) -> Value {
    device(hub, key).unwrap().unwrap()
}
fn stored_activity(hub: &Link, key: &str) -> Value {
    activities(hub)
        .unwrap()
        .into_iter()
        .find(|a| activity_id(a) == key)
        .unwrap()
}
fn entry(form: &Form, name: &str) -> u32 {
    form.entries().iter().find(|e| e.name == name).unwrap().key
}
fn writes(log: &Log) -> Vec<String> {
    log.lock()
        .unwrap()
        .iter()
        .filter(|(path, _)| path != "/api/input-position")
        .map(|(path, _)| path.clone())
        .collect()
}

#[test]
fn every_method_round_trips_and_only_sends_what_it_uses() {
    for (profile, method) in [
        (
            json!({"mode":"direct","inputs":["InputTV","InputHDMI1"]}),
            Method::Direct,
        ),
        (menu(), Method::Current),
        (
            json!({"mode":"fixed","inputs":["TV","HDMI 1"],"open":"Source","next":"DirectionDown"}),
            Method::Fixed,
        ),
        (
            json!({"mode":"cycle","inputs":["TV","HDMI 1"],"next":"InputNext","menuDelayMs":900}),
            Method::Cycle,
        ),
    ] {
        let hub = demo();
        let (link, log) = plain(&hub);
        hub.write(
            "device-save",
            json!({"deviceId":"2","inputSwitching":profile}),
        )
        .unwrap();
        let mut f = form(&link, "2");
        assert_eq!(f.method, Some(method));
        assert_eq!(f.profile(), profile, "opening must not look like an edit");
        assert!(!f.dirty() && writes(&log).is_empty());
        f.step_ms = "410".into();
        assert!(f.ready(), "{:?}", f.issues());
        assert!(matches!(f.save(&link), Report::Saved(_)));
        let after = stored(&hub, "2");
        assert_eq!(after["inputSwitching"]["stepDelayMs"], 410);
        assert_eq!(after["private"], json!({"keep":[1]}));
        assert_eq!(after["commands"], tv("2", Value::Null)["commands"]);
        assert_eq!(stored(&hub, "1"), tv("1", menu()));
        assert_eq!(writes(&log), ["/api/device-save"]);
    }
}
#[test]
fn a_new_profile_is_guided_by_suggestions_and_then_checked() {
    let hub = Link::preview(vec![tv("1", Value::Null)], vec![]).with_activities(vec![], &[]);
    let (link, log) = plain(&hub);
    let mut f = form(&link, "1");
    assert!(f.method.is_none() && !f.dirty());
    f.set_method(Some(Method::Direct));
    assert_eq!(f.suggestions(), ["InputHDMI1", "InputHdmi2", "InputTV"]);
    assert!(
        f.entries().is_empty(),
        "a suggestion is never added by itself"
    );
    assert!(f.add("HDMI9").unwrap_err().contains("isn’t one"));
    assert!(f.add("twin").unwrap_err().contains("more than one"));
    assert!(f.add("PowerOn").unwrap_err().contains("power"));
    f.add("InputTV").unwrap();
    f.set_method(Some(Method::Current));
    assert_eq!(f.command(Slot::Open), Some("Source"));
    assert_eq!(f.command(Slot::Next), Some("DirectionDown"));
    assert_eq!(f.command(Slot::Confirm), None);
    assert!(!f.ready());
    for name in ["TV", "HDMI 1"] {
        f.add(name).unwrap();
    }
    for bad in ["", "tv", "a<b", &"x".repeat(64)] {
        assert!(f.add(bad).is_err(), "{bad}");
    }
    assert!(f.ready(), "{:?}", f.issues());
    f.menu_ms = "99".into();
    assert!(f.issues()[0].contains("menu delay"));
    // A delay that the method doesn't use can't block saving.
    f.set_method(Some(Method::Cycle));
    assert!(f.ready(), "{:?}", f.issues());
    f.set_command(Slot::Cycle, Some("Twin".into()));
    assert!(f.issues()[0].contains("more than one"));
    assert!(matches!(f.save(&link), Report::Rejected(_)));
    assert!(writes(&log).is_empty());
}
#[test]
fn targets_follow_renamed_and_moved_inputs_on_this_device_only() {
    let hub = demo();
    let (link, log) = plain(&hub);
    let mut f = form(&link, "1");
    let hdmi = entry(&f, "HDMI 2");
    f.rename(hdmi, "Console").unwrap();
    f.shift(hdmi, -1);
    f.shift(entry(&f, "TV"), -1);
    let before = ["10", "11", "12"].map(|k| stored_activity(&hub, k));
    let Report::Saved(now) = f.save(&link) else {
        panic!()
    };
    assert_eq!(
        now.estimate,
        Estimate::Unknown,
        "new settings reset the estimate"
    );
    assert_eq!(
        stored(&hub, "1")["inputSwitching"]["inputs"],
        json!(["TV", "Console", "HDMI 1", "HDMI 3"])
    );
    let mut play = before[1].clone();
    play["inputTargets"] = json!({"1":"Console"});
    assert_eq!(
        stored_activity(&hub, "11"),
        play,
        "only the target may change"
    );
    assert_eq!(stored_activity(&hub, "10"), before[0]);
    assert_eq!(stored_activity(&hub, "12"), before[2]);
    assert_eq!(writes(&log), ["/api/device-save", "/api/activity-save"]);
}
#[test]
fn assigning_an_input_leaves_the_profile_and_the_receiver_alone() {
    let hub = demo();
    let (link, log) = plain(&hub);
    let mut f = form(&link, "1");
    f.choose("10", Choice::Entry(entry(&f, "HDMI 3"))).unwrap();
    f.choose("11", Choice::Leave).unwrap();
    assert!(!f.profile_changed() && f.dropped().is_empty());
    let Report::Saved(now) = f.save(&link) else {
        panic!()
    };
    assert_eq!(now.estimate, Estimate::At("TV".into()));
    assert_eq!(writes(&log), ["/api/activity-save"; 2]);
    assert_eq!(
        stored_activity(&hub, "10")["inputTargets"],
        json!({"1":"HDMI 3","3":"InputTV"})
    );
    assert!(inputs::same_targets(
        &stored_activity(&hub, "11"),
        &Value::Null
    ));
}
#[test]
fn turning_it_off_clears_its_targets_and_says_which() {
    let hub = demo();
    let (link, _) = plain(&hub);
    let mut f = form(&link, "1");
    f.set_method(None);
    let mut lost = f.dropped();
    lost.sort();
    assert_eq!(lost, ["Play", "Watch"]);
    assert!(matches!(f.save(&link), Report::Saved(_)));
    assert!(stored(&hub, "1").get("inputSwitching").is_none());
    assert_eq!(
        stored_activity(&hub, "10")["inputTargets"],
        json!({"3":"InputTV"})
    );
    assert_eq!(
        stored_activity(&hub, "12")["inputTargets"],
        json!({"2":"HDMI 1"})
    );
}
#[test]
fn removing_a_used_input_is_reported_and_an_old_name_stays_visible() {
    let hub = demo();
    let mut f = form(&plain(&hub).0, "1");
    f.remove(entry(&f, "HDMI 2"));
    assert_eq!(f.dropped(), ["Play"]);
    let hub = demo().with_activities(
        vec![activity("10", "Watch", json!(["1"]), json!({"1":"Gone"}))],
        &[],
    );
    let mut f = form(&plain(&hub).0, "1");
    assert_eq!(f.choice("10"), Choice::Missing("Gone".into()));
    assert!(!f.dirty());
    f.add("Gone").unwrap();
    assert!(matches!(f.choice("10"), Choice::Entry(_)));
}
#[test]
fn old_firmware_and_read_only_users_get_no_writes() {
    for (status, supported) in [
        (json!({"hub_id":"demo","role":"admin"}), false),
        (
            json!({"hub_id":"demo","role":"user","capabilities":["input_switching"]}),
            true,
        ),
    ] {
        let hub = demo();
        let (link, log) = live(&hub, move |_, path, _| {
            (path == "/api/status").then(|| Ok(status.clone()))
        });
        let mut f = form(&link, "1");
        assert!(!f.editable() && f.saved.supported == supported);
        assert_eq!(f.saved.estimate, Estimate::Unavailable);
        f.step_ms = "400".into();
        assert!(!f.ready());
        assert!(matches!(f.save(&link), Report::Rejected(_)));
        assert!(sync(&link, &f.saved, Some("TV")).is_err());
        assert!(log.lock().unwrap().is_empty(), "{:?}", log.lock().unwrap());
    }
}
#[test]
fn a_different_hub_never_receives_the_draft() {
    let hub = demo();
    let reads = Arc::new(AtomicUsize::new(0));
    let count = reads.clone();
    let (link, log) = live(&hub, move |_, path, _| {
        // The address starts answering as another Hub after the draft opens.
        (path == "/api/status" && count.fetch_add(1, SeqCst) >= 2).then(|| {
            Ok(json!({"hub_id":"other","role":"admin","capabilities":["input_switching"]}))
        })
    });
    let mut f = form(&link, "1");
    log.lock().unwrap().clear();
    f.step_ms = "400".into();
    assert!(!matches!(f.save(&link), Report::Saved(_)));
    assert!(sync(&link, &f.saved, Some("TV")).is_err());
    assert!(log.lock().unwrap().is_empty());
}
#[test]
fn concurrent_changes_stop_the_save_before_any_write() {
    let edits: [(&str, Value); 4] = [
        (
            "device-save",
            json!({"deviceId":"1","inputSwitching":{"mode":"direct","inputs":["InputTV"]}}),
        ),
        ("device-save", json!({"deviceId":"1","commands":["Source"]})),
        (
            "activity-save",
            activity("11", "Play", json!(["1", "2"]), json!({"1":"TV"})),
        ),
        (
            "activity-save",
            activity("11", "Renamed", json!(["1", "2"]), json!({"1":"HDMI 2"})),
        ),
    ];
    for (path, body) in edits {
        let hub = demo();
        let (link, log) = plain(&hub);
        let mut f = form(&link, "1");
        f.step_ms = "400".into();
        f.choose("11", Choice::Leave).unwrap();
        hub.write(path, body.clone()).unwrap();
        assert!(matches!(f.save(&link), Report::Stale(_)), "{body}");
        assert!(writes(&log).is_empty());
    }
    // Unrelated settings can change. They are kept, not overwritten.
    let hub = demo();
    let (link, _) = plain(&hub);
    let mut f = form(&link, "1");
    f.step_ms = "400".into();
    hub.write("device-save", json!({"deviceId":"1","powerOnDelay":9}))
        .unwrap();
    assert!(matches!(f.save(&link), Report::Saved(_)));
    assert_eq!(stored(&hub, "1")["powerOnDelay"], 9);
}
#[test]
fn a_lost_reply_is_verified_by_reading_and_never_resent() {
    // The Hub saved it but the reply was lost. Readback settles it.
    let hub = demo();
    let (link, log) = live(&hub, |hub, path, body| {
        (path == "/api/device-save").then(|| {
            hub.write("device-save", body.clone()).unwrap();
            Err("lost".into())
        })
    });
    let mut f = form(&link, "1");
    f.step_ms = "400".into();
    assert!(matches!(f.save(&link), Report::Saved(_)));
    assert_eq!(writes(&log).len(), 1);

    // Readback fails too, so the result stays open until Check Hub.
    let hub = demo();
    let down = Arc::new(Mutex::new(false));
    let flag = down.clone();
    let (link, log) = live(&hub, move |hub, path, body| {
        let mut down = flag.lock().unwrap();
        if path == "/api/device-save" {
            hub.write("device-save", body.clone()).unwrap();
            *down = true;
        }
        down.then(|| Err("offline".into()))
    });
    let mut f = form(&link, "1");
    f.step_ms = "400".into();
    assert!(matches!(f.save(&link), Report::Uncertain(_)));
    assert!(f.check(&link).is_err());
    *down.lock().unwrap() = false;
    assert!(matches!(f.check(&link), Ok(Report::Saved(_))));
    assert_eq!(writes(&log).len(), 1, "checking only reads");
}
#[test]
fn a_refused_save_keeps_the_draft_and_a_partial_one_can_continue() {
    let hub = demo();
    let (link, _) = live(&hub, |_, path, _| {
        (path == "/api/device-save").then(|| Err("Refused.".into()))
    });
    let mut f = form(&link, "1");
    f.step_ms = "400".into();
    assert!(matches!(f.save(&link), Report::Rejected(m) if m == "Refused."));
    assert_eq!(stored(&hub, "1"), tv("1", menu()));

    let hub = demo();
    let tries = AtomicUsize::new(0);
    let (link, log) = live(&hub, move |_, path, _| {
        (path == "/api/activity-save" && tries.fetch_add(1, SeqCst) == 0)
            .then(|| Err("Refused.".into()))
    });
    let mut f = form(&link, "1");
    f.rename(entry(&f, "HDMI 2"), "Console").unwrap();
    let Report::Partial(message, now) = f.save(&link) else {
        panic!()
    };
    assert!(message.contains("“Play”"));
    f.rebase(now);
    assert!(!f.profile_changed() && f.ready());
    assert!(matches!(f.save(&link), Report::Saved(_)));
    assert_eq!(
        stored_activity(&hub, "11")["inputTargets"],
        json!({"1":"Console"})
    );
    assert_eq!(
        writes(&log),
        [
            "/api/device-save",
            "/api/activity-save",
            "/api/activity-save"
        ]
    );
}
#[test]
fn another_apps_edits_survive_a_partial_save() {
    let hub = demo();
    let tries = AtomicUsize::new(0);
    let (link, _) = live(&hub, move |hub, path, _| {
        (path == "/api/activity-save" && tries.fetch_add(1, SeqCst) == 0).then(|| {
            let edit = activity("10", "Watch", json!(["1", "3"]), json!({"1":"HDMI 1"}));
            hub.write("activity-save", edit).unwrap();
            let mut new = activity("", "Games", json!(["1"]), json!({"1":"HDMI 3"}));
            new.as_object_mut().unwrap().remove("id");
            hub.write("activity-save", new).unwrap();
            Err("Refused.".into())
        })
    });
    let mut f = form(&link, "1");
    f.choose("11", Choice::Leave).unwrap();
    f.step_ms = "400".into();
    let Report::Partial(_, now) = f.save(&link) else {
        panic!()
    };
    f.rebase(now);
    assert_eq!(f.changes(), [("11".to_owned(), None)]);
    assert!(matches!(f.save(&link), Report::Saved(_)));
    assert_eq!(
        stored_activity(&hub, "10")["inputTargets"],
        json!({"1":"HDMI 1"})
    );
    let games = activities(&hub).unwrap().pop().unwrap();
    assert_eq!(games["inputTargets"], json!({"1":"HDMI 3"}));
}
#[test]
fn turning_it_off_can_finish_after_a_partial_or_lost_save() {
    for lost in [false, true] {
        let hub = demo();
        let tries = AtomicUsize::new(0);
        let (link, _) = live(&hub, move |_, path, _| {
            let first = path == "/api/activity-save" && tries.fetch_add(1, SeqCst) == 0;
            first.then(|| Err("Refused.".into()))
        });
        let mut f = form(&link, "1");
        f.set_method(None);
        let Report::Partial(_, mut now) = f.save(&link) else {
            panic!()
        };
        if lost {
            let Ok(Report::Partial(_, checked)) = f.check(&link) else {
                panic!()
            };
            now = checked;
        }
        f.rebase(now);
        assert!(f.ready() && f.dropped().len() == 2);
        assert!(matches!(f.save(&link), Report::Saved(_)));
        for key in ["10", "11"] {
            assert_eq!(inputs::target(&stored_activity(&hub, key), "1"), None);
        }
    }
}
#[test]
fn a_new_profile_can_be_undone_after_a_partial_save() {
    let hub = Link::preview(vec![tv("1", Value::Null)], vec![]).with_activities(
        vec![
            activity("10", "Watch", json!(["1"]), json!({})),
            activity("11", "Play", json!(["1"]), json!({})),
        ],
        &[],
    );
    let tries = AtomicUsize::new(0);
    let (link, _) = live(&hub, move |_, path, _| {
        (path == "/api/activity-save" && tries.fetch_add(1, SeqCst) == 1)
            .then(|| Err("Refused.".into()))
    });
    let mut f = form(&link, "1");
    f.set_method(Some(Method::Direct));
    f.add("InputTV").unwrap();
    for key in ["10", "11"] {
        f.choose(key, Choice::Entry(entry(&f, "InputTV"))).unwrap();
    }
    let Report::Partial(_, now) = f.save(&link) else {
        panic!()
    };
    f.rebase(now);
    f.set_method(None);
    assert_eq!(f.changes().len(), 1);
    assert!(matches!(f.save(&link), Report::Saved(_)));
    for key in ["10", "11"] {
        assert_eq!(inputs::target(&stored_activity(&hub, key), "1"), None);
    }
}
#[test]
fn syncing_only_touches_the_hubs_record() {
    let hub = demo();
    let (link, log) = plain(&hub);
    let seen = Snapshot::read(&link, "1").unwrap();
    assert_eq!(seen.estimate, Estimate::At("TV".into()));
    assert_eq!(
        Snapshot::read(&link, "2").unwrap().estimate,
        Estimate::Unknown
    );
    log.lock().unwrap().clear();
    assert_eq!(
        sync(&link, &seen, Some("HDMI 3")),
        Ok(Estimate::At("HDMI 3".into()))
    );
    assert_eq!(sync(&link, &seen, None), Ok(Estimate::Unknown));
    assert!(sync(&link, &seen, Some("Nope")).is_err());
    assert_eq!(
        *log.lock().unwrap(),
        [json!("HDMI 3"), json!(""), json!("Nope")].map(|input| (
            "/api/input-position".to_owned(),
            json!({"deviceId":"1","input":input})
        ))
    );
    hub.write("device-save", json!({"deviceId":"1","inputSwitching":null}))
        .unwrap();
    assert_eq!(sync(&link, &seen, Some("TV")), Err(STALE.into()));
}
#[test]
fn the_simulated_hub_remembers_inputs_and_explains_failures() {
    let hub = demo();
    assert!(hub.demo_start("11").iter().all(|s| s.problem.is_none()));
    assert_eq!(position(&hub, "1", None), Ok(Estimate::At("HDMI 2".into())));
    let failed = hub.demo_start("12");
    assert!(failed[0]
        .problem
        .as_deref()
        .unwrap()
        .contains("current input"));
    assert_eq!(position(&hub, "2", None), Ok(Estimate::Unknown));
    position(&hub, "2", Some("TV")).unwrap();
    assert!(hub.demo_start("12")[0].problem.is_none());
    assert_eq!(position(&hub, "2", None), Ok(Estimate::At("HDMI 1".into())));
    for bad in [
        json!({"mode":"fixed"}),
        json!({"mode":"cycle","inputs":["TV"],"next":"Source"}),
    ] {
        assert!(hub
            .write("device-save", json!({"deviceId":"1","inputSwitching":bad}))
            .is_err());
    }
    assert!(hub.write("device-delete", json!({"deviceId":"3"})).is_err());
}

/// The same two televisions on a Hub that lists a device's inputs by themselves.
fn listed() -> Link {
    let mut set_up = tv("1", json!({"mode":"cycle","next":"InputNext"}));
    set_up["inputs"] = json!([{"name":"TV"},{"name":"HDMI 1","command":"InputHDMI1"}]);
    Link::preview(vec![set_up, tv("2", Value::Null)], vec![])
        .with_activities(
            vec![activity(
                "10",
                "Watch",
                json!(["1", "2"]),
                json!({"1":"TV"}),
            )],
            &[("1", "TV")],
        )
        .with_input_lists()
}
#[test]
fn a_newer_hub_gets_the_names_as_the_devices_own_list() {
    let hub = listed();
    let (link, log) = plain(&hub);
    let mut f = form(&link, "1");
    assert_eq!(f.method, Some(Method::Cycle));
    assert!(!f.dirty() && f.saved.estimate == Estimate::At("TV".into()));
    f.add("USB").unwrap();
    f.rename(entry(&f, "TV"), "Tuner").unwrap();
    assert!(matches!(f.save(&link), Report::Saved(_)));
    let sent = log
        .lock()
        .unwrap()
        .iter()
        .find(|(p, _)| p == "/api/device-save")
        .cloned();
    assert_eq!(
        sent.unwrap().1,
        json!({"deviceId":"1","inputSwitching":{"mode":"cycle","next":"InputNext"},
            "inputs":[{"name":"Tuner"},{"name":"HDMI 1","command":"InputHDMI1"},{"name":"USB"}]})
    );
    assert_eq!(
        stored_activity(&hub, "10")["inputTargets"],
        json!({"1":"Tuner"})
    );
    assert!(hub.demo_start("10")[0].problem.is_some(), "it needs a sync");
    // The old shape is what this Hub refuses, and the other way round.
    let old = json!({"deviceId":"1","inputSwitching":menu()});
    assert!(hub.write("device-save", old).is_err());
    let new = json!({"deviceId":"1","inputSwitching":{"mode":"cycle","next":"InputNext"}});
    assert!(demo().write("device-save", new).is_err());
}
#[test]
fn direct_commands_on_a_newer_hub_have_names_and_no_profile() {
    let hub = listed();
    let (link, _) = plain(&hub);
    let mut f = form(&link, "2");
    f.set_method(Some(Method::Direct));
    f.add("InputHDMI1").unwrap();
    f.add("InputTV").unwrap();
    assert!(f.add("InputTV").is_err());
    assert_eq!(f.suggestions(), ["InputHdmi2"]);
    f.rename(entry(&f, "HDMI 1"), "Console").unwrap();
    f.step_ms = "no".into();
    f.choose("10", Choice::Entry(entry(&f, "Console"))).unwrap();
    assert!(
        matches!(f.save(&link), Report::Saved(_)),
        "{:?}",
        f.issues()
    );
    let list = json!([{"name":"Console","command":"InputHDMI1"},{"name":"TV","command":"InputTV"}]);
    let after = stored(&hub, "2");
    assert_eq!(after["inputs"], list);
    assert!(after.get("inputSwitching").is_none());
    assert!(hub.demo_start("10").iter().all(|s| s.problem.is_none()));

    // Its list carries over to a menu, and only its commands come back.
    let mut f = form(&link, "2");
    assert!(f.method == Some(Method::Direct) && !f.dirty());
    f.set_method(Some(Method::Cycle));
    f.add("USB").unwrap();
    assert_eq!(f.profile()["inputs"][0], list[0]);
    let mut f = form(&link, "1");
    f.set_method(Some(Method::Direct));
    assert_eq!(f.entries().len(), 1);
    f.set_method(None);
    assert!(matches!(f.save(&link), Report::Saved(_)));
    let after = stored(&hub, "1");
    assert!(after.get("inputSwitching").is_none() && after.get("inputs").is_none());
}

fn open(app: &mut TestAppContext, link: Link, key: &str) -> gpui::WindowHandle<Panel> {
    let key = key.to_owned();
    let win = app.add_window(|_, cx| Panel::inputs(link, false, "Desk".into(), key, cx));
    app.run_until_parked();
    app.refresh().unwrap();
    win
}
fn editor(panel: &mut Panel) -> &mut Editor {
    match &mut panel.screen {
        Screen::Switching(e) => e,
        _ => panic!("the input switching screen isn't open"),
    }
}
#[test]
fn the_screen_saves_a_draft_then_offers_to_set_the_current_input() {
    let mut app = TestAppContext::single();
    let hub = demo();
    let (link, log) = plain(&hub);
    let win = open(&mut app, link, "1");
    win.update(&mut app, |p, _, cx| {
        p.switching_edit(cx, |e, cx| {
            e.add.update(cx, |f, cx| f.set_text("USB", cx));
            Ok(())
        });
        p.save_switching(cx);
        assert!(p.problem.as_deref().unwrap().contains("Add the input"));
        p.switching_edit(cx, |e, cx| {
            e.form.add("USB")?;
            e.add.update(cx, |f, cx| f.set_text("", cx));
            e.step_ms.update(cx, |f, cx| f.set_text("350", cx));
            Ok(())
        });
    })
    .unwrap();
    app.run_until_parked();
    win.update(&mut app, |p, _, cx| {
        assert_eq!(editor(p).form.step_ms, "350");
        p.sync_input(Some("TV".into()), cx);
        assert!(p.busy.is_none(), "sync waits until the profile is saved");
        p.save_switching(cx);
        assert!(p.busy.is_some() && p.changed());
        p.save_switching(cx);
    })
    .unwrap();
    app.run_until_parked();
    app.refresh().unwrap();
    win.update(&mut app, |p, _, cx| {
        assert!(p
            .notice
            .as_deref()
            .unwrap()
            .contains("Set the current input"));
        assert_eq!(editor(p).form.saved.estimate, Estimate::Unknown);
        p.sync_input(Some("USB".into()), cx);
    })
    .unwrap();
    app.run_until_parked();
    win.update(&mut app, |p, _, _| {
        assert_eq!(editor(p).form.saved.estimate, Estimate::At("USB".into()));
        assert_eq!(writes(&log), ["/api/device-save"]);
    })
    .unwrap();
}
#[test]
fn a_sync_against_changed_settings_offers_a_reload() {
    let mut app = TestAppContext::single();
    let hub = demo();
    let win = open(&mut app, plain(&hub).0, "1");
    hub.write("device-save", json!({"deviceId":"1","inputSwitching":{"mode":"cycle","inputs":["A","B"],"next":"InputNext"}}))
        .unwrap();
    win.update(&mut app, |p, _, cx| p.sync_input(Some("TV".into()), cx))
        .unwrap();
    app.run_until_parked();
    win.update(&mut app, |p, _, cx| {
        assert!(editor(p).gate == Gate::Stale && p.problem.is_some());
        p.reload_switching(cx);
    })
    .unwrap();
    app.run_until_parked();
    win.update(&mut app, |p, _, _| {
        assert!(editor(p).gate == Gate::Open && p.problem.is_none());
        assert_eq!(editor(p).form.method, Some(Method::Cycle));
    })
    .unwrap();
}
#[test]
fn leaving_with_unsaved_changes_asks_first() {
    let mut app = TestAppContext::single();
    let win = open(&mut app, demo(), "1");
    win.update(&mut app, |p, _, cx| {
        p.switching_edit(cx, |e, cx| {
            e.use_method(Some(Method::Direct), cx);
            Ok(())
        });
        p.leave(Exit::Back, cx);
        assert_eq!(editor(p).leaving, Some(Exit::Back));
        p.leave(Exit::Close, cx);
        assert_eq!(
            editor(p).leaving,
            Some(Exit::Close),
            "a second click still asks"
        );
        assert!(editor(p).form.dirty());
        p.discard(Exit::Area(Area::Remotes), cx);
        assert!(matches!(p.screen, Screen::Overview) && p.area == Area::Remotes);
    })
    .unwrap();
}
#[test]
fn every_state_renders_at_wide_and_narrow_sizes() {
    let mut app = TestAppContext::single();
    let old = live(&demo(), |_, path, _| {
        (path == "/api/status").then(|| Ok(json!({"hub_id":"demo","role":"admin"})))
    })
    .0;
    let viewer = live(&demo(), |_, path, _| {
        (path == "/api/status")
            .then(|| Ok(json!({"hub_id":"demo","role":"user","capabilities":["input_switching"]})))
    })
    .0;
    for link in [demo(), old, viewer, listed()] {
        let win = open(&mut app, link, "1");
        for wide in [true, false] {
            for method in std::iter::once(None).chain(Method::ALL.map(Some)) {
                for picker in [
                    None,
                    Some(Picker::Command(Slot::Next)),
                    Some(Picker::Direct),
                    Some(Picker::Activity("10".into())),
                ] {
                    for gate in [Gate::Open, Gate::Stale, Gate::Uncertain] {
                        win.update(&mut app, |p, _, cx| {
                            p.wide = wide;
                            let e = editor(p);
                            e.form.set_method(method);
                            e.picker = picker.clone();
                            e.renaming = e.form.entries().first().map(|x| x.key);
                            e.gate = gate;
                            cx.notify()
                        })
                        .unwrap();
                        app.run_until_parked();
                        app.refresh().unwrap();
                    }
                }
            }
        }
    }
}
