//! Linux Setup and Companion. Never create/unlock a collection or fall back to a file
//! with an application-supplied key. Sandbox keys come from the Secret portal.
use hng_core::hub::account::{App, Error, Profile, Vault, VaultEntry};
use oo7::{dbus::Service, Keyring};
use std::{future::Future, time::Duration};
use zeroize::Zeroizing;

pub struct LinuxVault;
const COMPANION: (&str, &str) = ("application", "io.github.avias8.harmonyng.companion.hub.v1");
fn scope(app: App) -> Result<(&'static str, &'static str), Error> {
    match app {
        App::Setup => Ok(("application", "io.github.avias8.harmonyng.setup.hub.v1")),
        App::Companion => Ok(COMPANION),
        App::Shell => Err(Error::Storage),
    }
}

const RECORD: &str = "record";

async fn open() -> Result<Keyring, Error> {
    let ring = if oo7::ashpd::is_sandboxed() {
        Keyring::sandboxed().await.map_err(|_| Error::Storage)?
    } else {
        let service = Service::encrypted().await.map_err(|_| Error::Storage)?;
        let collection = service
            .with_alias(Service::DEFAULT_COLLECTION)
            .await
            .map_err(|_| Error::Storage)?
            .ok_or(Error::Storage)?;
        Keyring::DBus(collection)
    };
    if ring.is_locked().await.map_err(|_| Error::Storage)? {
        return Err(Error::Storage);
    }
    Ok(ring)
}

// Called only from GPUI's background executor. A stalled keyring must not
// prevent a one-time login or keep discovery waiting indefinitely.
fn bounded<T>(app: App, operation: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
    scope(app)?;
    smol::block_on(smol::future::or(operation, async {
        smol::Timer::after(Duration::from_secs(6)).await;
        Err(Error::Storage)
    }))
}

async fn read(ring: &Keyring, app: App) -> Result<Vec<VaultEntry>, Error> {
    let mut entries = vec![];
    let mut seen = std::collections::HashSet::new();
    for item in ring
        .search_items(&[scope(app)?])
        .await
        .map_err(|_| Error::Storage)?
    {
        let attrs = item.attributes().await.map_err(|_| Error::Storage)?;
        let key = attrs.get(RECORD).ok_or(Error::Storage)?;
        if !seen.insert(key.clone()) || item.is_locked().await.map_err(|_| Error::Storage)? {
            return Err(Error::Storage);
        }
        let secret = item.secret().await.map_err(|_| Error::Storage)?;
        let entry: VaultEntry =
            serde_json::from_slice(secret.as_bytes()).map_err(|_| Error::Storage)?;
        if entry.storage_key()? != *key {
            return Err(Error::Storage);
        }
        entries.push(entry);
    }
    Ok(entries)
}

async fn store(ring: &Keyring, app: App, item: &VaultEntry) -> Result<(), Error> {
    let key = item.storage_key()?;
    let attrs = [scope(app)?, (RECORD, key.as_str())];
    let data = Zeroizing::new(serde_json::to_vec(item).map_err(|_| Error::Storage)?);
    ring.create_item(app.label(), &attrs, oo7::Secret::blob(&*data), true)
        .await
        .map_err(|_| Error::Storage)?;
    let stored = ring
        .search_items(&attrs)
        .await
        .map_err(|_| Error::Storage)?;
    let [result] = stored.as_slice() else {
        return Err(Error::Storage);
    };
    if result
        .secret()
        .await
        .map_err(|_| Error::Storage)?
        .as_bytes()
        != data.as_slice()
    {
        return Err(Error::Storage);
    }
    Ok(())
}

async fn forget(ring: &Keyring, app: App, profile: &Profile) -> Result<(), Error> {
    let key = profile.storage_key()?;
    let attrs = [scope(app)?, (RECORD, key.as_str())];
    ring.delete(&attrs).await.map_err(|_| Error::Storage)?;
    if !ring
        .search_items(&attrs)
        .await
        .map_err(|_| Error::Storage)?
        .is_empty()
    {
        return Err(Error::Storage);
    }
    Ok(())
}

impl Vault for LinuxVault {
    fn entries(&self, app: App) -> Result<Vec<VaultEntry>, Error> {
        bounded(app, async { read(&open().await?, app).await })
    }
    fn put(&self, app: App, item: &VaultEntry) -> Result<(), Error> {
        bounded(app, async { store(&open().await?, app, item).await })
    }
    fn delete(&self, app: App, profile: &Profile) -> Result<(), Error> {
        bounded(app, async { forget(&open().await?, app, profile).await })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture(unit: &str, grant: u32) -> (Profile, VaultEntry) {
        let profile = json!({
            "unit": unit, "address":"127.0.0.1", "name":"Fictional Hub", "username":"admin",
            "role":"admin", "id":format!("tok_{grant:08x}"), "label":"Fixture",
        });
        let entry = json!({"profile": profile, "secret": format!("pat_{grant:032x}")});
        (
            serde_json::from_value(profile).unwrap(),
            serde_json::from_value(entry).unwrap(),
        )
    }

    #[test]
    fn isolated_encrypted_keyring_round_trip_and_exact_deletion() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("test.keyring");
        let key = oo7::Secret::random().unwrap();
        let (old, first) = fixture("one", 1);
        let (new, replacement) = fixture("one", 2);
        let (other, second) = fixture("two", 1);
        let reopen = || Keyring::sandboxed_with_path(&file, key.clone());
        smol::block_on(async {
            let ring = reopen().await.unwrap();
            for entry in [&first, &replacement, &second] {
                store(&ring, App::Companion, entry).await.unwrap();
            }
            store(&ring, App::Setup, &first).await.unwrap();
            assert_eq!(read(&ring, App::Setup).await.unwrap().len(), 1);
            forget(&ring, App::Setup, &old).await.unwrap();
            assert!(read(&ring, App::Setup).await.unwrap().is_empty());
            store(&ring, App::Setup, &first).await.unwrap();
            drop(ring);
            let bytes = std::fs::read(&file).unwrap();
            for marker in ["Fictional Hub", "pat_00000000", "127.0.0.1", "admin"] {
                assert!(!bytes.windows(marker.len()).any(|w| w == marker.as_bytes()));
            }
            let ring = reopen().await.unwrap();
            assert_eq!(read(&ring, App::Companion).await.unwrap().len(), 3);
            forget(&ring, App::Companion, &old).await.unwrap();
            forget(&ring, App::Companion, &old).await.unwrap();
            drop(ring);
            let ring = reopen().await.unwrap();
            let remaining: Vec<_> = read(&ring, App::Companion)
                .await
                .unwrap()
                .iter()
                .map(|e| e.storage_key().unwrap())
                .collect();
            assert_eq!(remaining.len(), 2);
            assert!(remaining.contains(&new.storage_key().unwrap()));
            assert!(remaining.contains(&other.storage_key().unwrap()));
            assert_eq!(read(&ring, App::Setup).await.unwrap().len(), 1);
            // A partial record must never lead to automatic account selection.
            ring.create_item(
                "Invalid",
                &[COMPANION, (RECORD, "bad")],
                b"{}".as_slice(),
                true,
            )
            .await
            .unwrap();
            assert!(matches!(
                read(&ring, App::Companion).await,
                Err(Error::Storage)
            ));
        });
    }

    #[test]
    #[ignore = "requires a disposable D-Bus session and unlocked test collection"]
    fn native_secret_service_isolates_matching_records() {
        assert_eq!(std::env::var("HNG_DISPOSABLE_KEYRING").as_deref(), Ok("1"));
        let (profile, entry) = fixture("native-test", 42);
        for app in [App::Setup, App::Companion] {
            assert!(crate::account_form::supports_saved(app));
            let vault = crate::account_form::accounts(app).vault;
            assert!(vault.entries(app).unwrap().is_empty());
            vault.put(app, &entry).unwrap();
            assert_eq!(vault.entries(app).unwrap().len(), 1);
        }
        LinuxVault.delete(App::Setup, &profile).unwrap();
        assert!(LinuxVault.entries(App::Setup).unwrap().is_empty());
        assert_eq!(LinuxVault.entries(App::Companion).unwrap().len(), 1);
        LinuxVault.delete(App::Companion, &profile).unwrap();
    }

    #[test]
    fn only_desktop_grants_and_verified_profiles_can_be_stored() {
        assert!(matches!(
            LinuxVault.entries(App::Shell),
            Err(Error::Storage)
        ));
        let (_, valid) = fixture("one", 1);
        let mut record = serde_json::to_value(valid).unwrap();
        record["secret"] = json!("temporary-session");
        let temporary: VaultEntry = serde_json::from_value(record).unwrap();
        assert!(temporary.storage_key().is_err());
        assert!(fixture("unknown", 2).1.storage_key().is_err());
    }
}
