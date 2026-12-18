//! Payload preparation for the stock firmware's LAN installer.
//!
//! The LAN installer uses individual files rather than the USB self-extracting
//! script: the latter assumes it was installed at `/usr/sbin/dropbearmulti`.

use std::collections::BTreeMap;

use crate::hub::{root::DROPBEAR, ssh_key::PublicKey};

const CHUNK_SIZE: usize = 1000;
const STAGER: &str = include_str!("lan_stager.lua");

#[derive(Debug)]
pub struct File {
    pub id: &'static str,
    pub path: &'static str,
    pub mode: &'static str,
    pub optional: bool,
    pub bytes: usize,
    pub chunks: usize,
}

#[derive(Debug)]
pub struct Payload {
    pub files: Vec<File>,
    pub chunks: BTreeMap<String, String>,
}

/// Build the same file set and hex chunks as `tools/root_hub_lan.py`.
pub fn build(key: &PublicKey) -> Payload {
    let authorized = format!("{}\n", key.line().trim()).into_bytes();
    let wrapper = b"#!/bin/sh\nexec /data/dropbearmulti dropbear -s -g -D /data/dropbear -r /data/dropbear/dropbear_ed25519_host_key \"$@\"\n";
    let inputs: [(&str, &str, &str, &[u8], bool); 5] = [
        ("f1", "/data/dropbearmulti", "755", DROPBEAR, false),
        (
            "f2",
            "/data/dropbear/authorized_keys",
            "600",
            &authorized,
            false,
        ),
        ("f3", "/usr/sbin/dropbear", "755", wrapper, true),
        (
            "f4",
            "/etc/dropbear/authorized_keys",
            "600",
            &authorized,
            true,
        ),
        ("f5", "/etc/tdeenable", "644", b"1\n", true),
    ];
    let mut files = Vec::new();
    let mut chunks = BTreeMap::new();
    for (id, path, mode, data, optional) in inputs {
        let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
        let parts: Vec<_> = hex.as_bytes().chunks(CHUNK_SIZE).collect();
        for (index, part) in parts.iter().enumerate() {
            chunks.insert(
                format!("{id}.{}", index + 1),
                String::from_utf8(part.to_vec()).unwrap(),
            );
        }
        files.push(File {
            id,
            path,
            mode,
            optional,
            bytes: data.len(),
            chunks: parts.len(),
        });
    }
    Payload { files, chunks }
}

/// Substitute a JSON-quoted path into the Lua installer template.
pub fn stager(stage_path: &str) -> String {
    STAGER.replace(
        "__STAGE_JSON__",
        &serde_json::to_string(stage_path).unwrap(),
    )
}

const COMMANDS: &[&str] = &[
    "mkdir -p /data/dropbear && chmod 700 /data/dropbear",
    "chmod 755 /data/dropbearmulti && chmod 600 /data/dropbear/authorized_keys",
    "[ -f /data/dropbear/dropbear_ed25519_host_key ] || /data/dropbearmulti dropbearkey -t ed25519 -f /data/dropbear/dropbear_ed25519_host_key",
    "mkdir -p /etc/dropbear /root/.ssh /home/root/.ssh 2>/dev/null || true",
    "cp /data/dropbear/authorized_keys /root/.ssh/authorized_keys 2>/dev/null || true",
    "cp /data/dropbear/authorized_keys /home/root/.ssh/authorized_keys 2>/dev/null || true",
    "chmod 700 /root /root/.ssh /home/root /home/root/.ssh 2>/dev/null || true",
    "chmod 600 /etc/dropbear/authorized_keys /root/.ssh/authorized_keys /home/root/.ssh/authorized_keys 2>/dev/null || true",
    "sed -i 's/^root:[^:]*:/root::/' /etc/passwd 2>/dev/null || true",
    "touch /etc/nowatchdog && chmod 644 /etc/nowatchdog 2>/dev/null || true",
    "chmod 755 /usr/sbin/dropbear 2>/dev/null || true",
    "ln -sf /data/dropbearmulti /usr/sbin/dropbearkey 2>/dev/null || true",
    "ln -sf /data/dropbearmulti /usr/sbin/scp 2>/dev/null || true",
    "([ -f /etc/dropbear/dropbear_ed25519_host_key ] || cp /data/dropbear/dropbear_ed25519_host_key /etc/dropbear/dropbear_ed25519_host_key) 2>/dev/null || true",
    "killall dropbear 2>/dev/null || true",
    "/data/dropbearmulti dropbear -s -g -D /data/dropbear -r /data/dropbear/dropbear_ed25519_host_key -p 0.0.0.0:22",
];

/// Render the standalone Lua manifest consumed by the stock Lua runtime.
pub fn manifest(payload: &Payload) -> String {
    let quote = |s: &str| serde_json::to_string(s).unwrap();
    let files = payload
        .files
        .iter()
        .map(|f| {
            format!(
                "{{id={},path={},mode={},optional={},bytes={},chunks={}}}",
                quote(f.id),
                quote(f.path),
                quote(f.mode),
                f.optional,
                f.bytes,
                f.chunks
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let commands = COMMANDS
        .iter()
        .map(|s| quote(s))
        .collect::<Vec<_>>()
        .join(",");
    format!("return {{\n  version=\"harmony-ng-lan-root\",\n  files={{{files}}},\n  commands={{{commands}}}\n}}\n")
}

/// Small Lua package that assembles the separately uploaded installer pieces.
pub fn loader(stage_path: &str) -> String {
    let quoted = serde_json::to_string(stage_path).unwrap();
    format!(
        r#"local n = ...
module(...,package.seeall)
local S={quoted}
local done=false
local function r(p)
  local f,e=io.open(p,"rb")
  if not f then error("read "..p..": "..tostring(e)) end
  local d=f:read("*a") or ""
  f:close()
  return d
end
local function L()
  if done then return package.loaded[n] end
  local t={{}}
  local c=tonumber(r(S.."/loader.count"))
  for i=1,c do t[#t+1]=r(S.."/loader."..tostring(i)) end
  local f,e=loadstring(table.concat(t,""))
  if not f then error(e) end
  f(n,package.seeall)
  done=true
  return package.loaded[n]
end
function instance(self)
  local m=L()
  return m.instance(m)
end
function discover(self)
  local m=L()
  return m.discover(m)
end
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_preserves_the_binary_and_key() {
        let key = PublicKey::parse("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJr3EJv7cOgxZ+2D/HY7dUPctdxEq8MHt8E9mWNCqJ6K harmony-hub-owner").unwrap();
        let payload = build(&key);
        let binary_hex: String = (1..=payload.files[0].chunks)
            .map(|i| payload.chunks[&format!("f1.{i}")].as_str())
            .collect();
        let expected: String = DROPBEAR.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(binary_hex, expected);
        assert_eq!(payload.files[0].bytes, DROPBEAR.len());
        assert!(!payload.files[0].optional);
        assert!(payload.files[2].optional);
        assert_eq!(payload.chunks["f5.1"], "310a");
        assert_eq!(
            payload.chunks["f2.1"],
            key.line()
                .bytes()
                .chain([b'\n'])
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
    }

    #[test]
    fn stager_matches_the_python_template() {
        let python = include_str!("../../../../tools/root_hub_lan.py").replace("\r\n", "\n");
        let text = python
            .split("STAGER_LUA = r'''\n")
            .nth(1)
            .unwrap()
            .split("'''\n")
            .next()
            .unwrap();
        assert_eq!(STAGER.replace("\r\n", "\n").trim_start_matches('\n'), text);
        assert!(stager("/data/test_stage").contains("local STAGE = \"/data/test_stage\""));
        for command in COMMANDS {
            assert!(
                python.contains(command),
                "missing command from Python reference: {command}"
            );
        }
    }

    #[test]
    fn loader_matches_the_python_template() {
        let python = include_str!("../../../../tools/root_hub_lan.py").replace("\r\n", "\n");
        let template = python
            .split("def build_loader_lua(stage_path: str) -> str:\n    return f'''")
            .nth(1)
            .unwrap()
            .split("'''\n")
            .next()
            .unwrap();
        let expected = template
            .replace("{json.dumps(stage_path)}", "\"/data/test_stage\"")
            .replace("{{}}", "{}");
        assert_eq!(loader("/data/test_stage"), expected);
    }
}
