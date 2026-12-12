//! USB touchscreen deployment through the packaged, pinned runtime helper.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};

#[derive(Deserialize, Default)]
pub struct Handset {
    pub model: String,
    pub token: String,
}

pub fn run(
    folder: &Path,
    version: &str,
    digest: Option<&str>,
    action: &str,
    target: &str,
) -> Result<Handset, String> {
    if !matches!(action, "check" | "install" | "bundle")
        || (action == "install" && !valid_token(target))
    {
        return Err("request".into());
    }
    let program = folder.join(if cfg!(windows) {
        "hng-remote.exe"
    } else {
        "hng-remote"
    });
    let expected = digest.ok_or("bundle")?;
    let bytes = fs::read(&program).map_err(|_| "bundle")?;
    if format!("{:x}", Sha256::digest(bytes)) != expected {
        return Err("bundle".into());
    }
    let mut command = Command::new(&program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let reply = command
        .arg(action)
        .arg(target)
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "interrupted")?;
    parse(
        &reply.stdout,
        reply.status.success(),
        version,
        action,
        target,
    )
}

fn valid_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse(
    bytes: &[u8],
    ok: bool,
    version: &str,
    action: &str,
    target: &str,
) -> Result<Handset, String> {
    let msg: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| "interrupted")?;
    if !ok || msg.get("error").is_some() {
        return Err(msg["error"].as_str().unwrap_or("interrupted").to_owned());
    }
    if msg["version"] != version {
        return Err("bundle".into());
    }
    if action == "bundle" {
        return Ok(Handset::default());
    }
    let handset: Handset = serde_json::from_value(msg).map_err(|_| "identity")?;
    if !valid_token(&handset.token) || handset.model.is_empty() {
        return Err("identity".into());
    }
    if action == "install" && handset.token != target {
        return Err("changed".into());
    }
    Ok(handset)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_same_unit_version_and_success() {
        let id = "1".repeat(64);
        let data = serde_json::json!({"version":"4.0.2","model":"Ultimate","token":id}).to_string();
        let reply = |ok, ver, token| parse(data.as_bytes(), ok, ver, "install", token);
        assert!(reply(true, "4.0.2", &id).is_ok());
        assert!(reply(false, "4.0.2", &id).is_err());
        assert!(reply(true, "4.0.1", &id).is_err());
        assert!(reply(true, "4.0.2", &"2".repeat(64)).is_err());
        assert!(parse(b"{}", true, "4.0.2", "bundle", "").is_err());
    }
}
