use super::*;
use std::cell::{Cell, RefCell};
use vault::Entry;

#[derive(Default)]
struct Memory {
    items: RefCell<Vec<(App, Entry)>>,
    fail: Cell<bool>,
}
impl Vault for Memory {
    fn entries(&self, a: App) -> Result<Vec<Entry>, Error> {
        Ok(self
            .items
            .borrow()
            .iter()
            .filter(|(app, _)| *app == a)
            .map(|(_, e)| e.clone())
            .collect())
    }
    fn put(&self, a: App, item: &Entry) -> Result<(), Error> {
        if self.fail.get() {
            return Err(Error::Storage);
        }
        self.items.borrow_mut().push((a, item.clone()));
        Ok(())
    }
    fn delete(&self, a: App, p: &Profile) -> Result<(), Error> {
        self.items
            .borrow_mut()
            .retain(|(app, e)| *app != a || e.profile != *p);
        Ok(())
    }
}
fn found(id: &str, last: u8) -> mdns::FoundHub {
    mdns::FoundHub {
        id: id.into(),
        name: "TV Room".into(),
        address: [192, 168, 11, last].into(),
        version: None,
        auth: true,
    }
}
struct Fake {
    peer: RefCell<mdns::FoundHub>,
    user: Cell<&'static str>,
    role: Cell<&'static str>,
    calls: RefCell<Vec<(&'static str, String, bool)>>,
    fail: Cell<Option<Error>>,
    old: Cell<bool>,
    revoked: Cell<bool>,
    mismatch: Cell<bool>,
    wrong_role: Cell<bool>,
    auth_off: Cell<bool>,
    stale_after_create: Cell<u8>,
    labels: RefCell<Vec<(String, String, String, String)>>,
    cancel: RefCell<Option<Attempt>>,
}
impl Fake {
    fn new() -> Self {
        Self {
            peer: RefCell::new(found("unit-a", 1)),
            user: Cell::new("admin"),
            role: Cell::new("admin"),
            calls: Default::default(),
            fail: Cell::new(None),
            old: Cell::new(false),
            revoked: Cell::new(false),
            mismatch: Cell::new(false),
            wrong_role: Cell::new(false),
            auth_off: Cell::new(false),
            stale_after_create: Cell::new(0),
            labels: Default::default(),
            cancel: Default::default(),
        }
    }
    fn target(&self) -> Target {
        let h = self.peer.borrow();
        Target::from_probe(h.address.into(), None, Some(h.clone())).unwrap()
    }
    fn count(&self, key: &str) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|(_, p, _)| p.starts_with(key))
            .count()
    }
    fn client<'a>(&'a self, v: &'a Memory) -> Accounts<'a> {
        Accounts {
            wire: self,
            vault: v,
            app: App::Setup,
        }
    }
    fn save(&self, v: &Memory) -> Access {
        let access = self
            .client(v)
            .sign_in(
                &self.target(),
                self.user.get(),
                "fixture",
                Mode::Remember,
                &Attempt::default(),
            )
            .unwrap();
        assert!(access.profile().is_some());
        access
    }
}
impl Wire for Fake {
    fn identity(&self, _: IpAddr) -> Option<mdns::FoundHub> {
        let mut answer = self.peer.borrow().clone();
        let remaining = self.stale_after_create.get();
        if answer.auth && remaining > 0 {
            answer.auth = false;
            self.stale_after_create.set(remaining - 1)
        }
        Some(answer)
    }
    fn exchange(
        &self,
        addr: IpAddr,
        method: &'static str,
        path: &str,
        token: Option<&str>,
        body: Option<&str>,
    ) -> Result<(u16, Vec<u8>), Error> {
        assert!(self.peer.borrow().address == addr);
        self.calls
            .borrow_mut()
            .push((method, path.into(), token.is_some()));
        if let Some(e) = self.fail.get() {
            return Err(e);
        }
        let reply = |code, v: Value| Ok((code, serde_json::to_vec(&v).unwrap()));
        let user = self.user.get();
        let role = self.role.get();
        if self.revoked.get() && token.is_some() {
            return reply(401, json!({}));
        }
        let body = || serde_json::from_str::<Value>(body.unwrap()).unwrap();
        match (method, path) {
            ("GET", "/api/auth/me") if self.auth_off.get() => {
                reply(200, json!({"auth_enabled":false}))
            }
            ("GET", "/api/auth/me") if token.is_none() => reply(401, json!({})),
            ("GET", "/api/auth/me") => {
                let mut name = user.to_string();
                if let Some(bearer) = token.and_then(|s| s.strip_prefix("pat_")) {
                    let i = usize::from_str_radix(bearer, 16).unwrap();
                    name = format!("pat:{}", self.labels.borrow()[i - 1].1);
                    name.truncate(31);
                }
                reply(
                    200,
                    json!({"auth_enabled":true,"authenticated":true,"username":name,"role":role}),
                )
            }
            ("POST", "/api/system-action") => {
                assert!(self.auth_off.get() && token.is_none());
                let input = body();
                assert!(
                    input["action"] == "auth"
                        && input["authEnabled"] == true
                        && input["authUsername"] == user
                        && input["authPassword"] == "fixture"
                );
                self.auth_off.set(false);
                self.peer.borrow_mut().auth = true;
                reply(200, json!({"ok":true}))
            }
            ("POST", "/api/auth/token") => {
                assert!(token.is_none());
                if body()["username"] != user || body()["password"] != "fixture" {
                    return reply(401, json!({"error":"discard server text"}));
                }
                reply(
                    200,
                    json!({"access_token":"hht_fixture","username":user,"role":role,"expires_in":86400}),
                )
            }
            ("GET", "/api/status") => {
                let id = if self.mismatch.get() {
                    "other-unit".to_owned()
                } else {
                    self.peer.borrow().id.clone()
                };
                reply(200, json!({"hub_id":id}))
            }
            ("POST", "/api/auth/tokens") => {
                if self.old.get() {
                    return reply(403, json!({}));
                }
                assert!(token == Some("hht_fixture") && body()["role"] == role);
                if let Some(x) = self.cancel.borrow().as_ref() {
                    x.cancel()
                }
                let mut labels = self.labels.borrow_mut();
                let i = labels.len() + 1;
                let id = format!("tok_{i:08x}");
                let name = body()["name"].as_str().unwrap().to_string();
                labels.push((id.clone(), name.clone(), user.into(), role.into()));
                let assigned = if self.wrong_role.get() { "admin" } else { role };
                reply(
                    201,
                    json!({"id":id,"role":assigned,"name":name,"token":format!("pat_{i:032x}")}),
                )
            }
            ("GET", "/api/auth/tokens") => {
                let list = self
                    .labels
                    .borrow()
                    .iter()
                    .map(|(id, name, u, r)| json!({"id":id,"name":name,"owner":u,"role":r}))
                    .collect::<Vec<_>>();
                reply(200, json!({"tokens":list}))
            }
            ("POST", "/api/auth/logout") => {
                assert!(token == Some("hht_fixture"));
                reply(200, json!({"ok":true}))
            }
            ("DELETE", p) if p.starts_with("/api/auth/tokens?id=tok_") => {
                assert!(token.is_some_and(|s| hex(s, "pat_", 32)));
                reply(200, json!({"ok":true}))
            }
            _ => panic!("unexpected account route"),
        }
    }
}

#[test]
fn network_identity_must_match_the_installed_unit_before_credentials() {
    use sha2::{Digest, Sha256};
    let hub = Fake::new();
    let target = hub.target();
    let fingerprint: [u8; 32] = Sha256::digest(b"unit-a").into();
    assert!(target.matches_factory_digest(&fingerprint));
    *hub.peer.borrow_mut() = found("unit-b", 1);
    assert!(!hub.target().matches_factory_digest(&fingerprint));
    let manual = Target::from_probe(target.ip(), None, None).unwrap();
    assert!(!manual.matches_factory_digest(&fingerprint));
    assert!(hub.calls.borrow().is_empty());
}

#[test]
fn password_manager_is_never_a_login_target() {
    assert_eq!(AUTOFILL_URL, "https://harmony-ng.downwithmusk.ca/");
    for input in [
        AUTOFILL_URL,
        AUTOFILL_HOST,
        "HARMONY-NG.DOWNWITHMUSK.CA.",
        "https://www.avivarma.ca/harmony-ng-ios/",
        "example.com/path",
        "192.168.0.1@public.example",
        "198.51.100.3",
        "2001:db8::1",
    ] {
        assert!(matches!(local_address(input), Err(Error::Address)))
    }
    for input in ["10.0.0.3", "192.168.1.5", "fd01::4", "169.254.0.1"] {
        assert!(local_address(input).is_ok())
    }
}

#[test]
fn admin_uses_a_session_once_and_can_revoke_it() {
    let hub = Fake::new();
    let vault = Memory::default();
    let a = hub.client(&vault);
    let h = hub.target();
    let access = a
        .sign_in(&h, " admin ", "fixture", Mode::Once, &Attempt::default())
        .unwrap();
    assert!(access.profile().is_none());
    assert_eq!(hub.count("/api/auth/tokens"), 0);
    assert!(a.profiles().unwrap().is_empty());
    a.sign_out(&access).unwrap();
    assert_eq!(hub.count("/api/auth/logout"), 1);
}

#[test]
fn operator_saved_as_operator_reopens_and_signs_out() {
    let hub = Fake::new();
    hub.user.set("guest");
    hub.role.set("user");
    let vault = Memory::default();
    drop(hub.save(&vault));
    assert_eq!(hub.count("/api/auth/logout"), 1);
    let restarted = hub.client(&vault);
    let got = restarted
        .restore(&hub.target(), None, &Attempt::default())
        .unwrap()
        .unwrap();
    assert_eq!(got.username(), "guest");
    assert_eq!(got.role(), "user");
    assert_eq!(
        hub.calls
            .borrow()
            .iter()
            .filter(|(_, p, _)| p == "/api/auth/token")
            .count(),
        1
    );
    restarted.sign_out(&got).unwrap();
    assert_eq!(hub.count("/api/auth/tokens?id="), 1);
    assert!(restarted.profiles().unwrap().is_empty());
}

#[test]
fn wrong_password_and_disabled_auth_never_create_access() {
    let hub = Fake::new();
    let v = Memory::default();
    let a = hub.client(&v);
    let h = hub.target();
    assert!(matches!(
        a.sign_in(&h, "admin", "bad", Mode::Remember, &Attempt::default()),
        Err(Error::Rejected)
    ));
    hub.auth_off.set(true);
    assert!(matches!(
        a.sign_in(&h, "admin", "fixture", Mode::Remember, &Attempt::default()),
        Err(Error::AuthOff)
    ));
    assert_eq!(hub.count("/api/auth/tokens"), 0);
    assert!(a.profiles().unwrap().is_empty());
}

#[test]
fn same_address_replacement_and_cancelled_selection_never_send_credentials() {
    let hub = Fake::new();
    let v = Memory::default();
    let a = hub.client(&v);
    let h = hub.target();
    let access = hub.save(&v);
    let marker = hub.calls.borrow().len();
    *hub.peer.borrow_mut() = found("unit-b", 1);
    assert!(matches!(
        a.restore(&h, None, &Attempt::default()),
        Err(Error::Changed)
    ));
    assert!(a
        .restore(&hub.target(), None, &Attempt::default())
        .unwrap()
        .is_none());
    assert!(matches!(
        a.sign_in(&h, "admin", "fixture", Mode::Once, &Attempt::default()),
        Err(Error::Changed)
    ));
    let c = Attempt::default();
    c.cancel();
    assert!(matches!(
        a.sign_in(&hub.target(), "admin", "fixture", Mode::Once, &c),
        Err(Error::Cancelled)
    ));
    assert!(!c.current(&Attempt::default()));
    assert!(matches!(a.sign_out(&access), Err(Error::Unconfirmed)));
    assert_eq!(hub.calls.borrow().len(), marker);
}

#[test]
fn named_profiles_stay_separate_and_multiple_accounts_require_selection() {
    let hub = Fake::new();
    let vault = Memory::default();
    let a = hub.client(&vault);
    let h1 = hub.target();
    let a1 = hub.save(&vault);
    *hub.peer.borrow_mut() = found("unit-b", 2);
    let b = hub.save(&vault);
    let restored = a
        .restore(&hub.target(), None, &Attempt::default())
        .unwrap()
        .unwrap();
    assert!(restored.profile() == b.profile() && restored.bearer() != a1.bearer());
    *hub.peer.borrow_mut() = found("unit-a", 1);
    hub.user.set("casey");
    hub.role.set("user");
    let operator = hub.save(&vault);
    let before = hub.calls.borrow().len();
    assert!(a.restore(&h1, None, &Attempt::default()).unwrap().is_none());
    assert!(a
        .restore(&h1, b.profile(), &Attempt::default())
        .unwrap()
        .is_none());
    assert_eq!(hub.calls.borrow().len(), before);
    let selected = a
        .restore(&h1, operator.profile(), &Attempt::default())
        .unwrap()
        .unwrap();
    assert_eq!(selected.username(), "casey");
    a.forget(selected.profile().unwrap()).unwrap();
    assert_eq!(a.for_hub(&h1).unwrap().len(), 1);
    assert_eq!(a.profiles().unwrap().len(), 2);
    assert_eq!(hub.count("/api/auth/tokens?id="), 0);
}

#[test]
fn offline_keeps_saved_login_and_revocation_clears_it() {
    let hub = Fake::new();
    let v = Memory::default();
    hub.save(&v);
    let a = hub.client(&v);
    let h = hub.target();
    hub.fail.set(Some(Error::Unreachable));
    assert!(matches!(
        a.restore(&h, None, &Attempt::default()),
        Err(Error::Unreachable)
    ));
    assert_eq!(a.profiles().unwrap().len(), 1);
    hub.fail.set(None);
    hub.revoked.set(true);
    assert!(matches!(
        a.restore(&h, None, &Attempt::default()),
        Err(Error::Revoked)
    ));
    assert!(a.profiles().unwrap().is_empty());
    assert!(a.restore(&h, None, &Attempt::default()).unwrap().is_none());
}

#[test]
fn old_firmware_storage_denial_and_role_mismatch_do_not_persist_or_escalate() {
    let hub = Fake::new();
    let v = Memory::default();
    let a = hub.client(&v);
    let h = hub.target();
    hub.user.set("guest");
    hub.role.set("user");
    hub.old.set(true);
    let login = || {
        a.sign_in(&h, "guest", "fixture", Mode::Remember, &Attempt::default())
            .unwrap()
    };
    assert_eq!(login().notice, Some(ONCE_ONLY));
    hub.old.set(false);
    v.fail.set(true);
    assert_eq!(login().notice, Some(STORAGE_ONCE));
    v.fail.set(false);
    hub.wrong_role.set(true);
    let once = login();
    assert_eq!(once.role(), "user");
    assert!(once.profile().is_none());
    assert!(a.profiles().unwrap().is_empty());
    assert_eq!(hub.count("/api/auth/tokens?id="), 2);
}

#[test]
fn no_identity_means_no_auto_reuse_or_persistent_grant() {
    let hub = Fake::new();
    let v = Memory::default();
    let a = hub.client(&v);
    let h = Target::from_probe(hub.target().ip(), None, None).unwrap();
    assert!(!h.identified());
    let s = a
        .sign_in(&h, "admin", "fixture", Mode::Remember, &Attempt::default())
        .unwrap();
    assert_eq!(s.notice, Some(ONCE_ONLY));
    assert!(a.restore(&h, None, &Attempt::default()).unwrap().is_none());
    assert_eq!(hub.count("/api/auth/tokens"), 0);
}

#[test]
fn stale_reply_and_status_identity_change_cannot_commit() {
    let hub = Fake::new();
    let v = Memory::default();
    let a = hub.client(&v);
    let h = hub.target();
    let attempt = Attempt::default();
    hub.mismatch.set(true);
    assert!(matches!(
        a.sign_in(&h, "admin", "fixture", Mode::Remember, &attempt),
        Err(Error::Changed)
    ));
    assert_eq!(hub.count("/api/auth/tokens"), 0);
    hub.mismatch.set(false);
    *hub.cancel.borrow_mut() = Some(attempt.clone());
    assert!(matches!(
        a.sign_in(&h, "admin", "fixture", Mode::Remember, &attempt),
        Err(Error::Cancelled)
    ));
    assert_eq!(hub.count("/api/auth/tokens?id="), 1);
    assert!(a.profiles().unwrap().is_empty());
}

#[test]
fn fresh_setup_creates_a_local_admin_once_without_a_saved_selection() {
    let hub = Fake::new();
    let vault = Memory::default();
    let a = hub.client(&vault);
    hub.peer.borrow_mut().auth = false;
    hub.auth_off.set(true);
    hub.stale_after_create.set(1);
    let target = hub.target();
    let attempt = Attempt::default();
    assert!(a
        .create_admin(&target, "admin", "fixture", "other", &attempt)
        .is_err());
    let cancelled = Attempt::default();
    cancelled.cancel();
    assert!(a
        .create_admin(&target, "admin", "fixture", "fixture", &cancelled)
        .is_err());
    assert_eq!(hub.count("/api/system-action"), 0);
    let signed = a
        .create_admin(&target, "admin", "fixture", "fixture", &attempt)
        .unwrap();
    assert_eq!(hub.stale_after_create.get(), 0);
    assert_eq!(signed.username(), "admin");
    assert!(signed.profile().is_none() && a.profiles().unwrap().is_empty());
    assert!(a
        .create_admin(&target, "admin", "fixture", "fixture", &attempt)
        .is_err());
    assert_eq!(hub.count("/api/system-action"), 1);
    assert_eq!(hub.count("/api/auth/tokens"), 0);
}

#[test]
fn revoke_only_a_confirmed_sibling_app_for_the_same_owner_on_this_hub() {
    let hub = Fake::new();
    let vault = Memory::default();
    let a = hub.client(&vault);
    let own = hub.save(&vault);
    for (i, label, owner) in [
        (2, "Harmony-NG app (Phone, 2026-12-11)", "admin"),
        (3, "Home Assistant", "admin"),
        (4, "Harmony-NG Companion (Windows 050505)", "other"),
        (5, "Harmony-NG app (TV)", "admin"),
    ] {
        hub.labels.borrow_mut().push((
            format!("tok_{i:08x}"),
            label.into(),
            owner.into(),
            "admin".into(),
        ));
    }
    let devices = a.other_devices(&own).unwrap();
    assert_eq!(devices.len(), 2);
    let attempt = Attempt::default();
    hub.labels.borrow_mut()[1].1 = "Harmony-NG app (changed)".into();
    assert_eq!(
        a.revoke_device(&own, &devices[0], &attempt),
        Err(Error::Changed)
    );
    let cancelled = Attempt::default();
    cancelled.cancel();
    assert_eq!(
        a.revoke_device(&own, &devices[1], &cancelled),
        Err(Error::Cancelled)
    );
    assert_eq!(hub.count("/api/auth/tokens?id="), 0);
    a.revoke_device(&own, &devices[1], &attempt).unwrap();
    assert_eq!(hub.count("/api/auth/tokens?id=tok_00000005"), 1);
    assert_eq!(a.profiles().unwrap().len(), 1);
}
