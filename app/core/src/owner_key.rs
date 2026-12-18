//! This computer's SSH key for its Hubs: the key a rooted Hub lets in.
//!
//! Picked as `tools/root_hub_usb.py` picks it: the newest Ed25519 `harmony_owner_*.pub` in
//! `~/.ssh`, so the Python tools and these tools log in with the same key. When there is none,
//! a new pair `harmony_owner_ed25519` and `harmony_owner_ed25519.pub` is made here, in the
//! OpenSSH format `ssh-keygen` writes (the Python tool runs `ssh-keygen` for it; here no
//! program outside is needed). The private key never leaves its file.
//!
//! One computer can hold several owner keys: a Hub and a remote opened at different times, or
//! keys from an older layout in `~/.ssh/harmony/`. The key a device takes is remembered for it in
//! `~/.ssh/harmony_ng_owner_keys` (see [`Device`]), so a newer `harmony_owner_*` key does not
//! lock Setup out of a device that was opened with an older one.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use sha2::{Digest as _, Sha256};

use crate::hub::ssh_key::PublicKey;

/// The name of a new key, and the start of the names looked for.
const NEW_KEY: &str = "harmony_owner_ed25519";
const PREFIX: &str = "harmony_owner_";
/// The comment of a new key, as the Python tool gives it.
const COMMENT: &str = "harmony-hub-owner";

/// The key, and where its files are.
#[derive(Debug, Clone)]
pub struct OwnerKey {
    pub public: PublicKey,
    pub public_path: PathBuf,
    pub private_path: PathBuf,
    /// Made by this call; otherwise found.
    pub created: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum KeyFileError {
    #[error("the home folder is not known (HOME or USERPROFILE is not set)")]
    NoHome,
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} is not an Ed25519 key: the Hub's SSH server takes Ed25519 keys only")]
    NotEd25519 { path: PathBuf },
    #[error(
        "{path} has no private key next to it ({private}): pass a key whose private half is here"
    )]
    NoPrivateKey { path: PathBuf, private: PathBuf },
}

/// `~/.ssh` of the current user.
pub fn ssh_dir() -> Result<PathBuf, KeyFileError> {
    #[cfg(target_os = "android")]
    let home = crate::android::files().ok_or(KeyFileError::NoHome)?;
    #[cfg(not(target_os = "android"))]
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|h| !h.is_empty())
        .ok_or(KeyFileError::NoHome)?;
    Ok(PathBuf::from(home).join(".ssh"))
}

/// The key in `dir`, made when there is none.
pub fn find_or_create(dir: &Path) -> Result<OwnerKey, KeyFileError> {
    match find(dir)? {
        Some(key) => Ok(key),
        None => create(dir),
    }
}

/// The newest Ed25519 `harmony_owner_*.pub` in `dir`, if any.
///
/// A `harmony_owner_*.pub` of another type is passed over when an Ed25519 one is there, and an
/// error when it is the only kind, as in the Python tool.
pub fn find(dir: &Path) -> Result<Option<OwnerKey>, KeyFileError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(KeyFileError::Io {
                path: dir.to_owned(),
                source,
            })
        }
    };
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with(PREFIX) && name.ends_with(".pub")
        })
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            Some((meta.modified().ok()?, e.path()))
        })
        .collect();
    // the newest first
    candidates.sort_by_key(|c| std::cmp::Reverse(c.0));

    let mut other_type = None;
    for (_, path) in candidates {
        let text = fs::read_to_string(&path).map_err(|source| KeyFileError::Io {
            path: path.clone(),
            source,
        })?;
        match PublicKey::parse(&text) {
            Ok(public) => {
                let private_path = private_path(&path);
                if !private_path.is_file() {
                    return Err(KeyFileError::NoPrivateKey {
                        path,
                        private: private_path,
                    });
                }
                return Ok(Some(OwnerKey {
                    public,
                    public_path: path,
                    private_path,
                    created: false,
                }));
            }
            Err(_) => other_type = other_type.or(Some(path)),
        }
    }
    match other_type {
        Some(path) => Err(KeyFileError::NotEd25519 { path }),
        None => Ok(None),
    }
}

/// The private key of a `.pub` file: its name without `.pub`, as `ssh-keygen` names them.
fn private_path(public: &Path) -> PathBuf {
    let name = public.file_name().unwrap_or_default().to_string_lossy();
    public.with_file_name(name.strip_suffix(".pub").unwrap_or(&name))
}

/// Makes `harmony_owner_ed25519` and its `.pub` in `dir`; never replaces a file.
pub fn create(dir: &Path) -> Result<OwnerKey, KeyFileError> {
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| KeyFileError::Io { path, source }
    };
    fs::create_dir_all(dir).map_err(io(dir))?;
    let pair = ed25519_compact::KeyPair::generate();
    let (private_pem, public_line) = encode(&pair, COMMENT);

    let private_path = dir.join(NEW_KEY);
    let public_path = dir.join(format!("{NEW_KEY}.pub"));
    write_new(&private_path, private_pem.as_bytes(), true).map_err(io(&private_path))?;
    write_new(&public_path, format!("{public_line}\n").as_bytes(), false)
        .map_err(io(&public_path))?;
    let public = PublicKey::parse(&public_line).expect("a key made here parses");
    Ok(OwnerKey {
        public,
        public_path,
        private_path,
        created: true,
    })
}

/// Writes a file that must not exist yet; a private one readable by its owner only.
fn write_new(path: &Path, data: &[u8], private: bool) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    // made empty first, closed to others, then filled: the key is never readable by others
    #[cfg(windows)]
    if private {
        owner_only(path)?;
    }
    let _ = private;
    file.write_all(data)?;
    file.sync_all()
}

/// Windows: the file readable by its owner only, as `ssh-keygen` leaves a private key. OpenSSH
/// refuses a key that others may read, and a new file takes the permissions of its folder.
#[cfg(windows)]
fn owner_only(path: &Path) -> std::io::Result<()> {
    let user = match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
        (Ok(domain), Ok(name)) if !domain.is_empty() => format!("{domain}\\{name}"),
        (_, Ok(name)) => name,
        _ => return Err(std::io::Error::other("USERNAME is not set")),
    };
    let icacls = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join("icacls.exe"))
        .unwrap_or_else(|| PathBuf::from("icacls"));
    let out = std::process::Command::new(icacls)
        .arg(path)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("{user}:F"))
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "could not limit the key to its owner (icacls: {})",
            String::from_utf8_lossy(&out.stdout).trim()
        )))
    }
}

/// The private key in the `openssh-key-v1` format, unencrypted, and the public key line.
fn encode(pair: &ed25519_compact::KeyPair, comment: &str) -> (String, String) {
    fn string(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        out.extend_from_slice(bytes);
    }
    let public = pair.pk.as_ref();
    let mut blob = Vec::new();
    string(&mut blob, b"ssh-ed25519");
    string(&mut blob, public);

    // the two equal check numbers: any value; derived from the key so the output is stable
    let check = &Sha256::digest(public)[..4];
    let mut secret = Vec::new();
    secret.extend_from_slice(check);
    secret.extend_from_slice(check);
    string(&mut secret, b"ssh-ed25519");
    string(&mut secret, public);
    // OpenSSH keeps the seed and the public key together, 64 bytes
    let mut seed_and_public = pair.sk.seed().as_ref().to_vec();
    seed_and_public.extend_from_slice(public);
    string(&mut secret, &seed_and_public);
    string(&mut secret, comment.as_bytes());
    let mut pad = 1u8;
    while secret.len() % 8 != 0 {
        secret.push(pad);
        pad += 1;
    }

    let mut whole = b"openssh-key-v1\0".to_vec();
    string(&mut whole, b"none");
    string(&mut whole, b"none");
    string(&mut whole, b"");
    whole.extend_from_slice(&1u32.to_be_bytes());
    string(&mut whole, &blob);
    string(&mut whole, &secret);

    let b64 = base64::engine::general_purpose::STANDARD;
    let body = b64.encode(&whole);
    let mut pem = String::from("-----BEGIN OPENSSH PRIVATE KEY-----\n");
    for line in body.as_bytes().chunks(70) {
        pem.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
        pem.push('\n');
    }
    pem.push_str("-----END OPENSSH PRIVATE KEY-----\n");
    let public_line = format!("ssh-ed25519 {} {comment}", b64.encode(&blob));
    (pem, public_line)
}

/// The folder in `~/.ssh` where older tools and guides kept owner keys.
pub const LEGACY_DIR: &str = "harmony";
/// The file in `~/.ssh` that remembers which key each device takes.
pub const CHOICES_FILE: &str = "harmony_ng_owner_keys";

/// A device a key choice is remembered for, by a fingerprint of its factory serial: the serial
/// itself is never written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Device(String);

impl Device {
    /// A Hub, by its factory unit fingerprint ([`crate::hub::unit_id::UnitId::fingerprint`]).
    pub fn hub(unit: crate::hub::unit_id::UnitId) -> Self {
        Self(format!("hub-{}", unit.fingerprint()))
    }

    /// A touchscreen remote, by its factory token (a SHA-256 of its serial).
    pub fn remote(token: &str) -> Option<Self> {
        let token = token.trim();
        (!token.is_empty() && token.bytes().all(|b| b.is_ascii_hexdigit())).then(|| {
            Self(format!(
                "remote-{}",
                token[..token.len().min(32)].to_ascii_lowercase()
            ))
        })
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The remembered choices: device, then the private key's path, one per line.
fn read_choices(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(text) = fs::read_to_string(dir.join(CHOICES_FILE)) else {
        return Vec::new();
    };
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (device, path) = l.split_once(char::is_whitespace)?;
            let path = path.trim();
            (!path.is_empty()).then(|| (device.to_owned(), PathBuf::from(path)))
        })
        .collect()
}

fn write_choices(dir: &Path, choices: &[(String, PathBuf)]) -> Result<(), KeyFileError> {
    let path = dir.join(CHOICES_FILE);
    let io = |source| KeyFileError::Io {
        path: path.clone(),
        source,
    };
    fs::create_dir_all(dir).map_err(io)?;
    let mut text = String::from(
        "# Which owner key Harmony-NG Setup uses for each Hub and remote (by a fingerprint of its\n\
         # factory serial). Delete a line to go back to the newest harmony_owner_* key.\n",
    );
    for (device, key) in choices {
        text.push_str(&format!("{device} {}\n", key.display()));
    }
    let temporary = dir.join(format!("{CHOICES_FILE}.{}.tmp", std::process::id()));
    fs::write(&temporary, text).map_err(io)?;
    fs::rename(&temporary, &path).map_err(|e| {
        let _ = fs::remove_file(&temporary);
        io(e)
    })
}

/// The private key remembered for `device`, if any (whether or not it is still there).
pub fn chosen(dir: &Path, device: &Device) -> Option<PathBuf> {
    read_choices(dir)
        .into_iter()
        .find(|(d, _)| d == device.as_str())
        .map(|(_, path)| path)
}

/// Remembers that `device` takes the key at `private`. Writes only when that changes it.
pub fn remember(dir: &Path, device: &Device, private: &Path) -> Result<(), KeyFileError> {
    let mut choices = read_choices(dir);
    if let Some(entry) = choices.iter_mut().find(|(d, _)| d == device.as_str()) {
        if entry.1 == private {
            return Ok(());
        }
        entry.1 = private.to_owned();
    } else {
        choices.push((device.as_str().to_owned(), private.to_owned()));
    }
    write_choices(dir, &choices)
}

/// Forgets the key remembered for `device`: it takes the default key again.
pub fn forget(dir: &Path, device: &Device) -> Result<(), KeyFileError> {
    let mut choices = read_choices(dir);
    let before = choices.len();
    choices.retain(|(d, _)| d != device.as_str());
    if choices.len() == before {
        return Ok(());
    }
    write_choices(dir, &choices)
}

/// A key chosen by its file: the private key, or its `.pub` (the private key next to it is
/// taken). The public key comes from the `.pub` next to the private key, or from the private key
/// itself when there is no `.pub`. Ed25519 only, as the Hub's SSH server.
pub fn open(path: &Path) -> Result<OwnerKey, KeyFileError> {
    let is_pub = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pub"));
    let private_path = if is_pub {
        private_path(path)
    } else {
        path.to_owned()
    };
    if !private_path.is_file() {
        return Err(KeyFileError::NoPrivateKey {
            path: path.to_owned(),
            private: private_path,
        });
    }
    let public_path = private_path.with_file_name(format!(
        "{}.pub",
        private_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
    ));
    let text = match fs::read_to_string(&public_path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => derive_public(&private_path)?,
        Err(source) => {
            return Err(KeyFileError::Io {
                path: public_path,
                source,
            })
        }
    };
    let public = PublicKey::parse(&text).map_err(|_| KeyFileError::NotEd25519 {
        path: private_path.clone(),
    })?;
    Ok(OwnerKey {
        public,
        public_path,
        private_path,
        created: false,
    })
}

/// The public key line of an unencrypted OpenSSH private key.
#[cfg(not(target_os = "android"))]
fn derive_public(private: &Path) -> Result<String, KeyFileError> {
    let not_usable = |reason: String| KeyFileError::Io {
        path: private.to_owned(),
        source: std::io::Error::new(std::io::ErrorKind::InvalidData, reason),
    };
    let key = russh::keys::load_secret_key(private, None).map_err(|e| not_usable(e.to_string()))?;
    key.public_key()
        .to_openssh()
        .map_err(|e| not_usable(e.to_string()))
}

#[cfg(target_os = "android")]
fn derive_public(private: &Path) -> Result<String, KeyFileError> {
    Err(KeyFileError::NoPrivateKey {
        path: private.to_owned(),
        private: private.to_owned(),
    })
}

/// The key for `device`: the one remembered for it, else the newest `harmony_owner_*` key.
/// A remembered key that is gone or broken is an error, not a silent switch to another key.
pub fn for_device(dir: &Path, device: Option<&Device>) -> Result<Option<OwnerKey>, KeyFileError> {
    match device.and_then(|d| chosen(dir, d)) {
        Some(path) => open(&path).map(Some),
        None => find(dir),
    }
}

/// [`for_device`], with a new key made when there is none at all.
pub fn find_or_create_for(dir: &Path, device: Option<&Device>) -> Result<OwnerKey, KeyFileError> {
    match for_device(dir, device)? {
        Some(key) => Ok(key),
        None => create(dir),
    }
}

/// Every usable Ed25519 owner key on this computer, the likeliest first: the keys remembered
/// for any device, then `harmony_owner_*` in `dir` (newest first), then the keys in the older
/// `dir/harmony/` folder, then `id_ed25519` (which the Python tools also try). Each private key
/// once; keys that cannot be read are left out.
pub fn candidates(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = read_choices(dir).into_iter().map(|(_, p)| p).collect();
    let newest_pubs = |folder: &Path, owner_only: bool| -> Vec<PathBuf> {
        let mut found: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.ends_with(".pub") && (!owner_only || name.starts_with(PREFIX))
            })
            .filter_map(|e| {
                let meta = e.metadata().ok().filter(|m| m.is_file())?;
                Some((meta.modified().ok()?, e.path()))
            })
            .collect();
        found.sort_by_key(|c| std::cmp::Reverse(c.0));
        found.into_iter().map(|(_, p)| private_path(&p)).collect()
    };
    paths.extend(newest_pubs(dir, true));
    paths.extend(newest_pubs(&dir.join(LEGACY_DIR), false));
    paths.push(dir.join("id_ed25519"));

    let mut seen = std::collections::HashSet::new();
    paths
        .into_iter()
        .filter(|p| p.is_file())
        .filter(|p| {
            match fs::read_to_string(p.with_file_name(format!(
                "{}.pub",
                p.file_name().unwrap_or_default().to_string_lossy()
            ))) {
                // with a .pub, only an Ed25519 one; without, the login will tell
                Ok(text) => PublicKey::parse(&text).is_ok(),
                Err(_) => true,
            }
        })
        .filter(|p| seen.insert(fs::canonicalize(p).unwrap_or_else(|_| p.clone())))
        .collect()
}

/// Logs in with the first of `keys` the device accepts: `connect` is tried with each in turn
/// while the device answers that it does not know the key, or a key cannot be loaded (such as
/// one with a passphrase). Any other failure stops at once: a changed host
/// key or no answer is the same with every key. Returns the session and the key it took; with
/// none accepted, the first key's refusal.
pub fn try_keys<S>(
    keys: impl IntoIterator<Item = PathBuf>,
    mut connect: impl FnMut(&Path) -> Result<S, crate::hub_ssh::SshError>,
) -> Result<(S, PathBuf), crate::hub_ssh::SshError> {
    use crate::hub_ssh::SshError;
    let mut first_error = None;
    let mut tried = std::collections::HashSet::new();
    for key in keys {
        if !tried.insert(key.clone()) {
            continue;
        }
        match connect(&key) {
            Ok(session) => return Ok((session, key)),
            Err(e @ (SshError::NotAuthorized { .. } | SshError::Key { .. })) => {
                first_error.get_or_insert(e);
            }
            Err(e) => return Err(e),
        }
    }
    Err(first_error.unwrap_or_else(|| SshError::Key {
        path: PathBuf::from("~/.ssh/harmony_owner_ed25519"),
        reason: "no owner key was found on this computer".to_owned(),
    }))
}

/// Ephemeral owner fixture for Android Keystore round trips. No file is created.
#[cfg(all(target_os = "android", feature = "android-lab"))]
pub fn lab_fixture() -> zeroize::Zeroizing<Vec<u8>> {
    let pair = ed25519_compact::KeyPair::generate();
    zeroize::Zeroizing::new(encode(&pair, "android-lab").0.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "hng-owner-key-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// The fields of an `openssh-key-v1` private key.
    fn fields(pem: &str) -> Vec<Vec<u8>> {
        let body: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
        let raw = base64::engine::general_purpose::STANDARD
            .decode(body)
            .unwrap();
        assert!(raw.starts_with(b"openssh-key-v1\0"));
        fn take(raw: &[u8], at: &mut usize) -> Vec<u8> {
            let len = u32::from_be_bytes(raw[*at..*at + 4].try_into().unwrap()) as usize;
            let field = raw[*at + 4..*at + 4 + len].to_vec();
            *at += 4 + len;
            field
        }
        let mut at = 15;
        let cipher = take(&raw, &mut at);
        let kdf = take(&raw, &mut at);
        let kdf_options = take(&raw, &mut at);
        at += 4; // the key count
        let blob = take(&raw, &mut at);
        let secret = take(&raw, &mut at);
        vec![cipher, kdf, kdf_options, blob, secret]
    }

    #[test]
    fn a_new_key_is_an_unencrypted_openssh_ed25519_pair() {
        let dir = scratch("new");
        let key = find_or_create(&dir).unwrap();
        assert!(key.created);
        assert_eq!(key.private_path, dir.join("harmony_owner_ed25519"));
        assert_eq!(key.public.comment(), Some("harmony-hub-owner"));

        let pem = fs::read_to_string(&key.private_path).unwrap();
        let f = fields(&pem);
        assert_eq!(
            (&f[0][..], &f[1][..], &f[2][..]),
            (&b"none"[..], &b"none"[..], &b""[..])
        );
        let secret = &f[4];
        assert_eq!(secret.len() % 8, 0);
        assert_eq!(secret[0..4], secret[4..8], "the check numbers match");
        // the seed in the file gives back the public key of the .pub file
        let seed_at = 8 + 4 + 11 + 4 + 32 + 4;
        let seed = ed25519_compact::Seed::from_slice(&secret[seed_at..seed_at + 32]).unwrap();
        let again = ed25519_compact::KeyPair::from_seed(seed);
        let public_blob = &f[3];
        assert_eq!(&public_blob[public_blob.len() - 32..], again.pk.as_ref());
        assert!(key.public.line().starts_with("ssh-ed25519 "));

        // OpenSSH itself reads the private key back to the same public key, where it is here
        if let Ok(out) = std::process::Command::new("ssh-keygen")
            .arg("-y")
            .arg("-f")
            .arg(&key.private_path)
            .output()
        {
            assert!(out.status.success(), "ssh-keygen -y: {out:?}");
            let derived = String::from_utf8(out.stdout).unwrap();
            let derived_key = derived.split_whitespace().take(2).collect::<Vec<_>>();
            let ours = key
                .public
                .line()
                .split_whitespace()
                .take(2)
                .collect::<Vec<_>>();
            assert_eq!(derived_key, ours);
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&key.private_path)
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_existing_key_is_found_and_never_replaced() {
        let dir = scratch("existing");
        let made = create(&dir).unwrap();
        let found = find_or_create(&dir).unwrap();
        assert!(!found.created);
        assert_eq!(found.public, made.public);
        assert!(matches!(create(&dir), Err(KeyFileError::Io { .. })));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_another_key_type_is_an_error_and_a_lone_pub_file_too() {
        let dir = scratch("rsa");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("harmony_owner_rsa.pub"),
            "ssh-rsa AAAAB3NzaC1yc2E x\n",
        )
        .unwrap();
        assert!(matches!(find(&dir), Err(KeyFileError::NotEd25519 { .. })));

        let made = create(&dir).unwrap();
        assert_eq!(find(&dir).unwrap().unwrap().public, made.public);

        fs::remove_file(&made.private_path).unwrap();
        assert!(matches!(find(&dir), Err(KeyFileError::NoPrivateKey { .. })));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A key pair named `name` in `dir`, as `ssh-keygen -f dir/name` leaves it.
    fn pair_at(dir: &Path, name: &str) -> OwnerKey {
        let made = create(&scratch(name)).unwrap();
        fs::create_dir_all(dir).unwrap();
        let private = dir.join(name);
        let public = dir.join(format!("{name}.pub"));
        fs::copy(&made.private_path, &private).unwrap();
        fs::copy(&made.public_path, &public).unwrap();
        fs::remove_dir_all(made.private_path.parent().unwrap()).unwrap();
        OwnerKey {
            public: made.public,
            public_path: public,
            private_path: private,
            created: false,
        }
    }

    #[test]
    fn a_choice_is_remembered_per_device_and_wins_over_the_newest_key() {
        let dir = scratch("choices");
        let hub_key = pair_at(&dir.join(LEGACY_DIR), "hub_ed25519");
        std::thread::sleep(std::time::Duration::from_millis(20));
        let newest = create(&dir).unwrap();
        let hub = Device("hub-0123".into());
        let elite = Device::remote(&"ab".repeat(32)).unwrap();
        assert_eq!(elite.as_str(), format!("remote-{}", "ab".repeat(16)));

        assert_eq!(
            for_device(&dir, Some(&hub)).unwrap().unwrap().public,
            newest.public
        );
        remember(&dir, &hub, &hub_key.private_path).unwrap();
        assert_eq!(chosen(&dir, &hub), Some(hub_key.private_path.clone()));
        assert_eq!(
            for_device(&dir, Some(&hub)).unwrap().unwrap().public,
            hub_key.public
        );
        // another device, and no device, keep the default
        assert_eq!(
            for_device(&dir, Some(&elite)).unwrap().unwrap().public,
            newest.public
        );
        assert_eq!(
            find_or_create_for(&dir, None).unwrap().public,
            newest.public
        );

        // a remembered key that is gone is an error, not another key
        let moved = dir.join("moved");
        fs::rename(&hub_key.private_path, &moved).unwrap();
        assert!(for_device(&dir, Some(&hub)).is_err());
        fs::rename(&moved, &hub_key.private_path).unwrap();

        remember(&dir, &elite, &newest.private_path).unwrap();
        forget(&dir, &hub).unwrap();
        assert_eq!(chosen(&dir, &hub), None);
        assert_eq!(chosen(&dir, &elite), Some(newest.private_path.clone()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_key_opens_from_either_file_and_without_its_pub() {
        let dir = scratch("open");
        let key = pair_at(&dir, "elite");
        assert_eq!(open(&key.private_path).unwrap().public, key.public);
        let by_pub = open(&key.public_path).unwrap();
        assert_eq!(by_pub.private_path, key.private_path);
        fs::remove_file(&key.public_path).unwrap();
        let derived = open(&key.private_path).unwrap();
        let two = |l: &str| l.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        assert_eq!(two(derived.public.line()), two(key.public.line()));
        assert!(matches!(
            open(&dir.join("missing")),
            Err(KeyFileError::NoPrivateKey { .. })
        ));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn candidates_cover_choices_owner_keys_and_the_older_folder_once_each() {
        let dir = scratch("candidates");
        let legacy = pair_at(&dir.join(LEGACY_DIR), "hub_ed25519");
        let owner = create(&dir).unwrap();
        let chosen_key = pair_at(&dir.join("elsewhere"), "elite");
        remember(&dir, &Device("remote-1".into()), &chosen_key.private_path).unwrap();
        remember(&dir, &Device("hub-2".into()), &owner.private_path).unwrap();
        fs::write(
            dir.join(LEGACY_DIR).join("old_rsa.pub"),
            "ssh-rsa AAAAB3NzaC1yc2E x\n",
        )
        .unwrap();
        fs::write(dir.join(LEGACY_DIR).join("old_rsa"), "private").unwrap();
        assert_eq!(
            candidates(&dir),
            vec![
                chosen_key.private_path,
                owner.private_path,
                legacy.private_path
            ]
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn keys_are_tried_until_one_is_taken() {
        use crate::hub_ssh::SshError;
        let refused = |key: &Path| SshError::NotAuthorized {
            host: "hub".into(),
            key: key.to_owned(),
        };
        let keys = || vec![PathBuf::from("a"), PathBuf::from("b"), PathBuf::from("c")];
        let mut tried = Vec::new();
        let (session, key) = try_keys(keys(), |k| {
            tried.push(k.to_owned());
            if k == Path::new("b") {
                Ok(7)
            } else {
                Err(refused(k))
            }
        })
        .unwrap();
        assert_eq!((session, key), (7, PathBuf::from("b")));
        assert_eq!(tried, [PathBuf::from("a"), PathBuf::from("b")]);

        // none taken: the first refusal
        let error = try_keys(keys(), |k| Err::<(), _>(refused(k))).unwrap_err();
        assert!(matches!(error, SshError::NotAuthorized { key, .. } if key == Path::new("a")));

        // no answer is the same with every key: stop at once
        let mut count = 0;
        let error = try_keys(keys(), |_| {
            count += 1;
            Err::<(), _>(SshError::Connect {
                host: "hub".into(),
                reason: "x".into(),
            })
        })
        .unwrap_err();
        assert!(matches!(error, SshError::Connect { .. }));
        assert_eq!(count, 1);
    }

    #[test]
    fn no_folder_is_no_key() {
        assert!(find(&scratch("missing")).unwrap().is_none());
    }
}
