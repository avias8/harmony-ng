//! Per-app Keychain items. The account is an opaque key, never a Hub address or username.
//! Only validated, long-lived grants are persisted. No plaintext or shared-file fallback.
use hng_core::hub::account::{App, Error, Profile, Vault, VaultEntry};
use security_framework::{
    item::{ItemClass, ItemSearchOptions, Limit},
    passwords::{delete_generic_password, get_generic_password, set_generic_password},
};
use std::collections::HashSet;
use zeroize::Zeroizing;

pub struct MacVault;
const NOT_FOUND: i32 = -25300; // errSecItemNotFound

fn service(app: App) -> Result<&'static str, Error> {
    match app {
        App::Setup => Ok("org.harmony-ng.setup.hub-access.v1"),
        App::Companion => Ok("org.harmony-ng.companion.hub-access.v1"),
        App::Shell => Err(Error::Storage),
    }
}

fn decode(key: &str, bytes: &[u8]) -> Result<VaultEntry, Error> {
    let entry: VaultEntry = serde_json::from_slice(bytes).map_err(|_| Error::Storage)?;
    if entry.storage_key()? != key {
        return Err(Error::Storage);
    }
    Ok(entry)
}

impl Vault for MacVault {
    fn entries(&self, app: App) -> Result<Vec<VaultEntry>, Error> {
        let service = service(app)?;
        let attrs = match ItemSearchOptions::new()
            .class(ItemClass::generic_password())
            .service(service)
            .load_attributes(true)
            .limit(Limit::All)
            .search()
        {
            Err(e) if e.code() == NOT_FOUND => return Ok(vec![]),
            Err(_) => return Err(Error::Storage),
            Ok(attrs) => attrs,
        };
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        for attr in attrs {
            let attrs = attr.simplify_dict().ok_or(Error::Storage)?;
            let key = attrs.get("acct").ok_or(Error::Storage)?;
            if attrs.get("svce").map(String::as_str) != Some(service)
                || key.len() != 64
                || !key.bytes().all(|b| b.is_ascii_hexdigit())
                || !seen.insert(key.clone())
            {
                return Err(Error::Storage);
            }
            let data =
                Zeroizing::new(get_generic_password(service, key).map_err(|_| Error::Storage)?);
            entries.push(decode(key, &data)?);
        }
        Ok(entries)
    }

    fn put(&self, app: App, entry: &VaultEntry) -> Result<(), Error> {
        let service = service(app)?;
        let key = entry.storage_key()?;
        let data = Zeroizing::new(serde_json::to_vec(entry).map_err(|_| Error::Storage)?);
        set_generic_password(service, &key, &data).map_err(|_| Error::Storage)?;
        let saved =
            Zeroizing::new(get_generic_password(service, &key).map_err(|_| Error::Storage)?);
        if *saved != *data {
            return Err(Error::Storage);
        }
        Ok(())
    }

    fn delete(&self, app: App, profile: &Profile) -> Result<(), Error> {
        let service = service(app)?;
        let key = profile.storage_key()?;
        match delete_generic_password(service, &key) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == NOT_FOUND => Ok(()),
            Err(_) => Err(Error::Storage),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account_form::supports_saved;

    #[test]
    fn app_namespaces_are_separate() {
        assert!(supports_saved(App::Setup) && supports_saved(App::Companion));
        assert_ne!(
            service(App::Setup).unwrap(),
            service(App::Companion).unwrap()
        );
        assert!(service(App::Shell).is_err() && !supports_saved(App::Shell));
    }

    #[test]
    fn only_matching_persistent_grants_are_accepted() {
        let mut record = serde_json::json!({
            "profile": {"unit":"fictional-one","address":"127.0.0.1","name":"Fixture",
              "username":"admin","role":"admin","id":"tok_00000001","label":"Fixture"},
            "secret":format!("pat_{:032x}", 1)
        });
        let entry: VaultEntry = serde_json::from_value(record.clone()).unwrap();
        let key = entry.storage_key().unwrap();
        let bytes = serde_json::to_vec(&record).unwrap();
        assert!(decode(&key, &bytes).is_ok());
        for field in ["unit", "address", "username", "id"] {
            let mut other = record.clone();
            other["profile"][field] = serde_json::json!(match field {
                "unit" => "fictional-two",
                "address" => "127.0.0.2",
                "id" => "tok_00000002",
                _ => "other",
            });
            assert!(decode(&key, &serde_json::to_vec(&other).unwrap()).is_err());
        }
        record["secret"] = serde_json::json!("temporary-session");
        assert!(decode(&key, &serde_json::to_vec(&record).unwrap()).is_err());
        assert!(decode(&key, b"{}").is_err());
    }
}
