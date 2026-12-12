# Harmony-NG for AI agents

`hng-mcp` is a local [Model Context Protocol](https://modelcontextprotocol.io/specification/latest/server/tools) server. It shares setup checks, backup identification, plugin recommendations and remote designs with the Harmony-NG apps. It can also query an enrolled Hub running Harmony-NG. It uses standard input and output and opens no listening port. A desktop agent can use it while Setup and the phone app are closed.

## Read-only setup

1. Build on Windows or macOS with current stable Rust. Run these commands from the repository root.

   ```sh
   cargo build --locked --release --manifest-path app/mcp/Cargo.toml
   cargo test --locked --manifest-path app/mcp/Cargo.toml
   ```

2. The executable is under `app/mcp/target/release/`, named `hng-mcp.exe` on Windows or `hng-mcp` on macOS. With a single stock Hub connected, run the executable with `--fingerprint-usb` locally. Do this before installation and outside any ongoing USB operation. The resulting private fingerprint is also the suffix of the matching `backups/hub-<fingerprint>` folder created by Setup. Copy that value privately to a second computer if needed. Confirm which Hub the backup belongs to first.

3. Create a local JSON file outside Git and cloud storage. The example values below are placeholders. Replace the fingerprint with the 32 hexadecimal characters from the previous step. Use absolute paths and a private IPv4 address. The release folder is optional for network tools.

   ```json
   {
     "release": "C:/Harmony/harmony-hub-v4.0.0",
     "blocked_addresses": ["192.168.1.20"],
     "hubs": {
       "living-room": {
         "address": "192.168.1.50",
         "fingerprint": "0123456789abcdef0123456789abcdef"
       }
     }
   }
   ```

4. Configure a stdio MCP client to launch the executable with `--config` and the absolute JSON path. For [Codex](https://developers.openai.com/codex/mcp/), put the following in the trusted project's local `.codex/config.toml`. Keep machine-specific settings out of Git. Restart the client or open a new session after changes.

   ```toml
   [mcp_servers.harmony_ng]
   command = 'C:/Harmony/hng-mcp.exe'
   args = ['--config', 'C:/Harmony/local.json']
   ```

   Without a config, only USB status and offline reference material are available. No Hub is implicitly enrolled. For Hubs with authentication enabled, set the optional per-Hub `token_env` field to a variable name such as `HNG_MCP_TOKEN_LIVING_ROOM`. Supply a least-privilege Hub token through the client's private environment. Keep tokens out of client arguments, source control and chat. Before sending a token the server requires an mDNS match for the configured address and fingerprint. If discovery is unavailable it refuses to send credentials.

## What to ask

| Question | Tools |
| --- | --- |
| Which Hubs and permissions are configured? | `harmony_hubs` |
| Is the USB Hub online and does it match its enrollment? | `harmony_usb_status` |
| Are the release files valid and does the newest matching backup pass offline checks? | `harmony_preflight` |
| Can you see my enrolled Hub over Wi-Fi? | `harmony_discover` |
| Which plugins and Matter steps apply to my equipment? | `harmony_setup_guide` |
| Which remotes have flat touch keys? | `harmony_remote_models` |
| What version is running and which activity is active? | `harmony_status`, `harmony_activities` |
| Which devices, plugins and remotes are configured? | `harmony_devices`, `harmony_plugins`, `harmony_remotes` |

The last five tools accept a configured alias in `hub`. They require Harmony-NG firmware. A Logitech stock Hub can answer USB status before installation. Avoid USB queries while Setup is writing or restarting a Hub. Preflight reads local files without testing write access or starting an installation. Discovery uses multicast and returns only enrolled identities. A changed address requires owner review.

## Optional activity controls

Controls are absent by default. To enable them the owner must **both** pass `--enable-controls` at startup and grant individual permissions inside the chosen Hub entry. For example, `"activities": ["12", "19"]` permits `harmony_start_activity` for just those IDs, and `"power_off": true` separately permits `harmony_power_off` for any current activity on that Hub. Check activity IDs and their sequences locally before opting in. Starting an activity may also end another one. Review the grants after editing activities. Remove the flag and restart the server to disable all controls.

Keep client approval prompts enabled for controls. The server enforces configured grants but cannot determine who requested an action. The Hub's local HTTP API and mDNS are unencrypted. The fingerprint guards against mistaken identity on a trusted network and cannot authenticate a hostile network peer. Treat Hub labels as untrusted data. Do not expose the server to the Internet. If a request times out, check the Hub before retrying.

No tools install firmware, modify accounts or Wi-Fi, change plugins, pair or forget devices, read pairing codes, run shell commands, or accept arbitrary URLs. This adapter does not automate the iPhone UI. The owner handles those operations in the appropriate app.
