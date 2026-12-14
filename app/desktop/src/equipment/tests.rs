use super::*;
use serde_json::json;

fn profile(demo: bool) -> Profile {
    let brands = archive::browse(None, demo).unwrap();
    let b = brands
        .iter()
        .find(|b| b.title.eq_ignore_ascii_case("Sony"))
        .unwrap();
    let models = archive::browse(Some(b), demo).unwrap();
    for model in models.iter().take(8) {
        if let Ok(p) = Profile::lookup(b, model, demo) {
            return p;
        }
    }
    panic!("no supported Sony profiles");
}
#[test]
#[ignore = "read-only check against the public Harmony IR Archive"]
fn public_archive() {
    let p = profile(false);
    println!("{} {} with {} commands", p.brand, p.model, p.commands.len());
    assert!(!p.commands.is_empty());
    p.install(&Link::preview(vec![], vec![]), "Public archive demo")
        .unwrap();
}
#[test]
fn infrared_add_selection_readback_duplicate_and_remove() {
    let other = json!({"id":"1","name":"Keep me","commands":[{"name":"Learned","raw":"existing"}]});
    let link = Link::preview(vec![other.clone()], vec![]);
    let mut p = profile(true);
    p.commands.remove(0);
    p.install(&link, "Office").unwrap();
    assert!(p.install(&link, " office ").is_err());
    let added = io::inventory(&link).unwrap().pop().unwrap();
    assert_eq!(added["commands"], json!(p.commands));
    let mut stale = added.clone();
    stale["name"] = json!("Earlier");
    assert!(link.delete(&stale).is_err());
    link.delete(&added).unwrap();
    assert_eq!(io::inventory(&link).unwrap(), vec![other]);
}
#[test]
fn multi_batch_only_adds_to_the_verified_record() {
    let mut p = profile(true);
    p.commands = (0..120)
        .map(|i| json!({"name":format!("Code {i}"),"raw":"00AA ".repeat(128)}))
        .collect();
    let link = Link::preview(vec![], vec![]);
    p.install(&link, "Receiver").unwrap();
    let rows = io::inventory(&link).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["commands"], json!(p.commands));
}
#[test]
fn no_blind_retry_after_a_lost_reply() {
    let simulated = Link::preview(vec![], vec![]);
    let transport = simulated.clone();
    let link = Link::live(move |call| {
        let write = call.body.is_some();
        let v = transport.call(call)?;
        if write {
            Err("Disconnected".into())
        } else {
            Ok(v)
        }
    });
    link.pin_panel().unwrap();
    let p = profile(true);
    assert!(p.install(&link, "TV").unwrap_err().contains("Refresh"));
    assert!(p.install(&link, "TV").is_err());
    assert_eq!(io::inventory(&simulated).unwrap().len(), 1);
}
fn plugin(link: &Link, key: &str) -> Entry {
    link.catalog()
        .unwrap()
        .entries
        .into_iter()
        .find(|e| e.id() == key)
        .unwrap()
}
#[test]
fn plugin_roles_and_dependency_checks() {
    let link = Link::preview(
        vec![json!({"id":"8","name":"Den","commands":[{"plugin":"apple-tv"}]})],
        vec!["apple-tv".into(), p::PS3_BD_REMOTE_ID.into()],
    );
    let apple = plugin(&link, "apple-tv");
    assert_eq!(apple.kind(), Some(p::Kind::Device));
    assert_eq!(
        plugin(&link, p::PS3_BD_REMOTE_ID).kind(),
        Some(p::Kind::Remote)
    );
    assert!(link.plugins(&apple, true).is_err());
    let roku = plugin(&link, "roku-ecp");
    link.plugins(&roku, false).unwrap();
    assert!(link.plugins(&roku, false).is_err());
    link.plugins(&plugin(&link, "roku-ecp"), true).unwrap();
    assert!(link.catalog().unwrap().installed.active("apple-tv"));
}
#[test]
fn bluetooth_unpair_then_remove_restore_and_pair() {
    let link = Link::preview(vec![], vec![p::PS3_BD_REMOTE_ID.into()]);
    let entry = plugin(&link, p::PS3_BD_REMOTE_ID);
    assert!(link.plugins(&entry, true).is_err());
    let hands = link.remotes().unwrap();
    let sony = hands.list.ps3.as_ref().unwrap();
    assert!(link.unpair(sony, "stale").is_err());
    link.unpair(sony, &hands.identity(sony).unwrap()).unwrap();
    link.plugins(&entry, true).unwrap();
    link.activate(p::BundledAction::Restore).unwrap();
    link.pair(true).unwrap();
    assert!(link.remotes().unwrap().list.ps3.is_some())
}
#[test]
fn harmony_pairing_rechecks_the_slot() {
    let link = Link::preview(vec![], vec![]);
    let hands = link.remotes().unwrap();
    let remote = &hands.list.rf[0];
    assert!(link.unpair(remote, "different").is_err());
    link.unpair(remote, &hands.identity(remote).unwrap())
        .unwrap();
    assert_eq!(link.remotes().unwrap().list.rf.len(), 1);
    link.pair(false).unwrap();
    assert_eq!(link.remotes().unwrap().list.rf.len(), 2);
}
