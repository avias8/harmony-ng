# Native Hub access • handoff for the Apple clients

This is an implementation reference for the owner and Mac agent. No Hub contract, Apple entitlement, association file, DNS record or hosting change is part of the Windows work.

## What to compare

The Windows work is on two **local** Opal branches. The trees are intentionally separate.

| Branch | Starting point | Application change |
| --- | --- | --- |
| `opal/windows-hub-auth` | `integration/fork-setup-v4` at `23419151` | `b1674e4d` includes Setup, GPUI Companion and the local account flow |
| `opal/windows-shell-auth` | `spike/gpui-ios` through `0bf83d22` | `228baadd` combines the Apple picker and the Windows Tauri client |

The offline daemon test landed in `98c28e7c` and `4644f614`. Both branches have the same `app/hub-account` tree at `1dc92eee62bb53080cc9f0ef31a0477110e674a0`. The shared HTTP and WebSocket service changes are equivalent (`f613c2e2` and `0b8dd158`). Review them once. Integrate the Windows shell changes separately from the desktop work. Avoid replacing either Apple checkout or merging both histories wholesale. The refreshed shell includes the published Apple commits `574a859c` and `372372f5`, plus the standalone Watch app. The Windows changes leave the Apple targets, association and entitlements as received. The separate Mac Setup commit `d441fd30` was still unavailable to Opal. Preserve its native selection and Keychain support when integrating the desktop changes.

## Sign in from Setup through the living room

1. On authorized installation, keep the existing owner-key, verified-backup and device identity gates. Only offer normal account setup after a verified boot. The account password and a personal access token never authorize installation.
2. Bind any selection to the current Hub identity, endpoint, account and flow generation. Display the name, address and HTTP warning. Dismiss or discard pending selections on a switch, cancellation, flow change or sign-out. Restore normal manual entry after cancellation. Always require a deliberate action before sending a filled password.
3. Use `https://harmony-ng.downwithmusk.ca/` for password-manager matching only. Keep the support site separate. Block the public name in API and socket targets. A shared domain cannot disambiguate multiple Hubs. Use distinct named entries and a second local URI as shown in [the Windows guide](WINDOWS_HUB_ACCOUNTS.md).
4. Give each remembered app instance its own same-role token. Setup recognizes the iPhone and legacy shell convention `Harmony-NG app (<device>, <date>)` (up to 63 UTF-8 bytes), the exact tvOS name `Harmony-NG · Apple TV` and the watchOS name `Harmony-NG · Apple Watch`, alongside Windows labels. Fixed names can repeat. The Setup list shows a creation time when supplied and a short public reference. Revoke by verified token ID and owner, never by label or plugin ID.
5. On iPhone, iPad and Apple TV, offer normal sign-in and the supported native password selector. Where available, show the remembered app list and allow revocation. The standalone watchOS client connects directly and keeps its own access in Keychain. Do not share the phone’s bearer with Watch or TV. Confirm physical sign-in and revocation. Confirm a remembered endpoint is still the same Hub before reusing a token, especially if DHCP reassigned an IP. The fetched TV and Watch implementations describe storage keyed by origin. Review stable ID and account binding on those clients before rollout.
6. Verify actual events, activity control and sign-out on approved test equipment. Recheck Windows **Hub access → Refresh remembered apps** after remembering an Apple device. Revoke that single grant, verify only that device needs a new login and confirm its next command requires user action. A grant in the list does not indicate current online presence.

## Existing Hub 4.0.2 contract

See [the account handler](../payload/source/http_api_auth.c), [permissions and sessions](../payload/source/http_auth.c), [the Windows-independent account logic](../app/hub-account/src/lib.rs) and [the Windows vault adapter](../app/hub-account/src/vault.rs). No firmware change is required for these operations.

| Intent | Request and checks |
| --- | --- |
| Identify the peer | Windows selects a local numeric address, rechecks a directed DNS-SD reply on that peer, and compares the factory ID with the installer when available. The port, address, identity and auth flag must agree. An authenticated `GET /api/status` independently confirms `hub_id` before persistent access. |
| Determine sign-in state | `GET /api/auth/me` without credentials distinguishes an open Hub from a protected one. An open Hub can grant admin access. Never mint a remembered token for it. |
| Set the first admin | Setup alone uses the existing `POST /api/system-action` auth action after verifying sign-in is off. A second write is never automatic. Allow time for the cached DNS-SD auth flag to refresh. Check the returned `to_check` warning about other users or tokens. |
| Sign in once | `POST /api/auth/token` over the selected connection. Treat the returned bearer as transient. Never store the raw password. The Hub enforces permissions and expiry. |
| Remember | Confirm the signed-in name, role and unit. `POST /api/auth/tokens` with the same role and a per-app label. Verify the grant using `GET /api/auth/me` and `GET /api/auth/tokens`, including the full name, ID, owner and role. The reported `pat:<name>` display string can be truncated to 31 bytes. End the short session with `POST /api/auth/logout`. If persistent access is unsupported, prefer an explicitly identified one-time session. |
| Reconnect | Match the protected record for that account, app and exact Hub. Select explicitly on ambiguity. Recheck the peer before authenticated HTTP or WebSocket connections. A transient outage keeps the protected entry. A definite rejection requires a fresh sign-in. Do not retry device actions silently. |
| Sign out or revoke | Use `POST /api/auth/logout` for a short session or `DELETE /api/auth/tokens?id=<id>` for a remembered grant. For other devices, re-read the inventory and compare owner, role, ID, label, creation metadata and Hub after explicit confirmation. Handle unconfirmed removal visibly. Local Forget does not revoke. |

HTTP and local discovery are **not cryptographic proof of identity**. A populated address or successful discovery alone is insufficient. Use a trusted LAN. The checks guard against routine address recycling and stale selections. They cannot defeat an active network impersonator. Keep secrets out of URLs, screenshots, crash reports, analytics, logs and source control.

## Windows boundaries

- Windows uses [generic credentials](https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw) with `CRED_PERSIST_LOCAL_MACHINE` via [CredWriteW](https://learn.microsoft.com/en-us/windows/win32/api/wincred/nf-wincred-credwritew). Stored grants are scoped by app, unit, account, address and token ID. Storage belongs to the signed-in Windows user on this machine. Other processes running as that user are part of the trust boundary.
- [Windows Hello desktop verification](https://learn.microsoft.com/en-us/windows/win32/api/userconsentverifierinterop/nf-userconsentverifierinterop-iuserconsentverifierinterop-requestverificationforwindowasync) could add a local consent prompt. It does not retrieve a Bitwarden password or replace Hub authentication. [Windows credential providers](https://learn.microsoft.com/en-us/windows/win32/secauthn/credential-providers-in-windows) are a different OS authentication interface. This build adds neither a provider nor a Hello prompt.
- GPUI uses labeled, masked fields with manual paste, a keyboard-accessible reveal control and a copy-only AutoFill URL. There is no claim of automatic Bitwarden matching. The legacy Windows shell disables the plaintext login fallback. On first launch it removes previous local shell-origin login records without reusing them. Old server-side grants should be reviewed separately. Apple Keychain handling remains separate.
- Native clients use a bearer header on HTTP and WebSocket handshakes. The Windows shell restricts account IPC to the main local view and checks the view again before returning the result. It holds its grant in Rust. The shared UI receives a temporary marker, and only the socket adapter passes the bearer transiently to the Tauri WebSocket plugin as a header. Browser-only transports remain a separate compatibility case.
- Keep account state independent of Wi-Fi, new account fields, Apple TV pairing, Matter commissioning, remote Bluetooth credentials, automation keys and signing material.

## Verify the client against Hub code without hardware

With a local Docker engine and an existing Linux `gcc:13` image, run this from either checkout on Windows.

```powershell
cargo test --locked --manifest-path app/Cargo.toml -p hng-hub-account first_account_to_other_devices_on_the_c_daemon -- --ignored
```

The test runs the checkout’s C test daemon in an isolated container with no external network or published ports. It uses a synthetic factory identity, mock hardware, an in-memory vault and the desktop’s real account logic. A private pipe carries the test requests to the loopback HTTP, WebSocket and mDNS harness. The test checks first admin creation, restored access, role restrictions, identically named TV grants, per-device revocation, plugin and remote status, wrong passwords and one-time logout. It passed on both Windows branches. It does not exercise Windows network drivers, Apple clients, a physical boot or an installation.

For the separate real Windows Credential Manager check, run `cargo test --locked --manifest-path app/Cargo.toml -p hng-hub-account windows_setup_relaunches_without_password_and_revokes_its_own_grant -- --ignored`. This uses a disposable test namespace in the current Windows account and a simulated Hub. It verifies restoration in a second process and removes the test record.

## Remote addresses and future work

Windows Companion accepts explicit HTTPS origins, keeps the chosen port for HTTPS and WSS, and checks the Hub health response. It does not silently append 8089 to HTTPS. Custom addresses are one-time sessions. Redirects, HTML challenges and gateways requiring separate user authentication must stop before any Hub password is sent. The UI should differentiate a gateway response from a rejected Hub login. Do not import browser cookies or distribute shared service credentials. Support for an interactive gateway requires its own approved design and an end-to-end HTTP and WebSocket test.

The current contract supports a confirmed login on each client. A future experience where a trusted phone approves a new TV or Watch **without entering the Hub password on it** would need a separate owner-reviewed enrollment protocol. Consider expiring one-use requests bound to the Hub, device, account and requested role, with approval on an authenticated device, cancellation, replay protection and per-device revocation. Keep ordinary login available to older Hubs. No such API is implemented or required by these Windows builds.
