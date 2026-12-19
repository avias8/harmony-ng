<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/icon_dark.png">
    <img src="docs/images/icon.png" alt="Harmony-NG icon" width="160">
  </picture>
</div>

# Harmony-NG

**Control your home theatre locally with a Logitech Harmony Hub.** Start activities, switch inputs and see which button presses the Hub received. Use your physical remote, the web console or a companion app.

[Hub firmware 4.1.2](https://www.avivarma.ca/harmony-ng/firmware/) · [0.63.0 downloads](https://www.avivarma.ca/harmony-ng/#windows) · [Downloads](#downloads) · [Companion apps](#companion-apps) · [Desktop Setup walkthrough](docs/DESKTOP_SETUP_GUIDE.md) · [Setup downloads](#desktop-setup) · [Hub guide](https://www.avivarma.ca/harmony-ng/) · [All releases](https://github.com/avias8/harmony-ng/releases)

## Downloads

[**Harmony-NG 0.63.0**](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0) · [Multi-platform release checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/SHA256SUMS.txt) · [Legacy downloads](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-legacy-2026-12-14)

Use **Setup** for backups and installation. Use **Companion** for everyday control of a Hub running Harmony-NG.

| Platform | Setup | Companion |
| --- | --- | --- |
| Windows x64 | [0.63.0 Build 34 (Unified) · ZIP](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/Harmony-NG-Setup-0.63.0-build34-windows-x64-unsigned.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/Harmony-NG-Setup-0.63.0-build34-windows-x64-unsigned.zip.sha256) | [0.63.0 · ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-windows-x64.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-windows-x64.zip.sha256) |
| Mac · Apple silicon (`arm64`) & Intel (`x86_64`) | [0.63.0 Build 34 Unified · `arm64` (unnotarized)](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/Harmony-NG-Setup-0.63.0-build34-macOS-arm64-unnotarized.zip) · [`x86_64` (unnotarized)](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/Harmony-NG-Setup-0.63.0-build34-macOS-x86_64-unnotarized.zip) · [build 18 · Universal (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/SHA256SUMS.txt) | [0.63.0 GPUI · Universal (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-macOS-universal.zip) · [0.63.0 SwiftUI Universal ZIP (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-Native-0.63.0-macOS-universal.zip) · [1.0 SwiftUI · `arm64` DMG (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-Companion-1.0-arm64.dmg) |
| Pebble | — | [Remote 1.0.0](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-1.0.0.pbw) · [Installation guide](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Pebble-Install.md) |
| Linux · 0.63.0 Build 34 · Intel/AMD (`x86_64`) and ARM64 (`aarch64`) | [Build 34 Unified (`x86_64` `.deb`)](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/harmony-ng-desktop-build34-amd64.deb) · [ARM64 `.deb`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/harmony-ng-desktop-build34-arm64.deb) · [`x86_64` `.tar.gz`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/Harmony-NG-Linux-build34-x86_64.tar.gz) · [ARM64 `.tar.gz`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/Harmony-NG-Linux-build34-aarch64.tar.gz) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build34/SHA256SUMS.txt) | **x86-64**: [`.deb`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-companion-amd64.deb) · [`.flatpak`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-x86_64.flatpak) \| **ARM64**: [`.deb`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-companion-arm64.deb) · [`.flatpak`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-aarch64.flatpak) |
| Android / Meta Quest 3 | [Setup + Companion ARM64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-0.60.0-Android-test-arm64-v8a.apk) · [x86_64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-0.60.0-Android-test-x86_64.apk) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Android-Suite-SHA256SUMS.txt) | [Companion ARM64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-arm64-v8a.apk) · [x86_64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-x86_64.apk) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Android-Companion-SHA256SUMS.txt) · [Notes](app/gpui-android/SUITE.md) |
| iPhone and iPad | — | [TestFlight · build 19](https://testflight.apple.com/join/mATMudD7) · [Build 8 · unsigned IPA](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-iOS-1.0.0-8.ipa) · [0.60 Mobile source](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Apple-Mobile-0.60.0-source.zip) · [AltStore](#installing-apple-previews) |
| Apple Watch · watchOS 10+ | — | [Included in TestFlight · build 19](https://testflight.apple.com/join/mATMudD7) · [Watch guide and screenshots](app/watchos/README.md) |
| Apple TV · tvOS 17+ | — | [TestFlight · build 6](https://testflight.apple.com/join/mATMudD7) · [Beta availability and setup](APPLE-INSTALL.md#testflight) |

**Android testers** can run the GPUI panel on a Quest 3 or a compatible Android device. These locally signed test APKs include the [4.0.3 test runtime](app/gpui-android/firmware/README.md). Physical Hub boot, installation and recovery remain unverified. The [original sample-only APKs](app/gpui-android/README.md) remain available separately.

**Harmony-NG Setup 0.63.0 Build 34** ([`desktop-setup-0.63.0-build34`](https://github.com/avias8/harmony-ng/releases/tag/desktop-setup-0.63.0-build34)) is the unified cross-platform Setup release for **Windows x64**, **Linux (`x86_64` & `ARM64`)**, and **macOS (`arm64` & `x86_64`, unnotarized CI preview)**. It supersedes Build 33, Build 32, Build 29, and Build 18 on Windows and Linux (the Apple Developer ID notarized macOS Build 18 Universal download remains available alongside Build 34). Build 34 automatically resolves SSH host trust across `harmony_ng_known_hosts` ↔ `known_hosts` and same-`/24` private IPv4 relocations without modifying user files, reports clear LAN SSH probe errors, and keeps all Build 33 features (factory Logitech Hub first install, previously rooted Hub resume, Pro 2400 Linux 6.18 resume, post-reboot DHCP IP rediscovery, direct USB and LAN updates, live signed stable-version checks, [Matter pairing](docs/PLUGIN_LIBRARY.md#pairing-help-matter) across all four home platforms, and unified touchscreen remote flows).

Read the [Setup requirements and USB warnings](#desktop-setup) and [end-to-end walkthrough](docs/DESKTOP_SETUP_GUIDE.md) before installing. Setup **0.63.0 Build 34** (unified Windows, Linux, and macOS unnotarized preview) and Mac Setup **0.63.0 build 18** (universal, Developer ID signed and **notarized by Apple**) are pure-Rust end-to-end builds supporting stock Logitech Hubs over USB or LAN/Ethernet (detection, optional stock firmware updates, 2.4 GHz Wi-Fi setup, automatic USB SSH enablement, verified `/cache` & `/data` backup with checkpoint pause, Linux 6.18 switch, and Harmony-NG deployment), plus upgrades and management for existing Harmony-NG Hubs. Both Mac Companion 0.63.0 builds are universal, Developer ID signed and notarized by Apple. These first-install builds install Hub firmware 4.0.5. Use Setup Build 34 or the Hub web page to update to **[4.1.2](https://github.com/avias8/harmony-ng/releases/tag/hub-v4.1.2)** ([step 7](docs/DESKTOP_SETUP_GUIDE.md#7-update-the-hub)). A **Harmony Pro 2400** Hub (or a Hub whose USB won't enumerate) can be installed over Ethernet/LAN from inside Setup ([guide](docs/FIRST_INSTALL_HUB.md#harmony-pro-2400-ethernet)).

[Upstream convergence tracker](#upstream-convergence-tracker-iranlharmony-ngmain) · [Mac and Apple release checklist](to-do.md)

<p align="center">
  <img src=".github/images/iphone-activities.png" width="18%" alt="iPhone activity grid with Watch Apple TV active">
  <img src=".github/images/mac-companion.png" width="58%" alt="Mac Companion with the Apple TV remote, devices and startup sequence">
  <img src=".github/images/iphone-remotes.png" width="18%" alt="iPhone highlighting Play on a paired PS3 Blu-ray remote">
</p>
<p align="center"><em>iPhone activities · Mac Companion · Live button feedback on iPhone</em></p>

This independent, open-source fork builds on [Harmony-NG by iranl and contributors](https://github.com/iranl/harmony-ng). It works with Harmony Companion, Smart Control and [touchscreen remotes](#supported-remote-hardware). The screenshots use sample data.

## Upstream Convergence Tracker (`iranl/harmony-ng:main`)

> [!NOTE]
> **Upstream snapshot · 15 December 2026**
>
> Fork main includes [`iranl/harmony-ng` through `42d05c93`](https://github.com/iranl/harmony-ng/commit/42d05c93) (roadmap 0.66), including our merged low-space plugin staging PR ([#561](https://github.com/iranl/harmony-ng/pull/561)) and the physical-Hub-verified UTF-8 boundary fix ([#592](https://github.com/iranl/harmony-ng/pull/592)). The [upstream roadmap](docs/ROADMAP.md) is at 0.66. The downloadable fork builds are **0.63.0**.
>
> [Compare the current branches](https://github.com/iranl/harmony-ng/compare/main...avias8:main) to check for newer commits.
>
> - **Transition point (2026-12-14 — Roadmap 5.17 Pure-Rust Device Tools)**: Desktop Setup no longer bundles a PyInstaller Python helper (`hng-remote`) or calls external `ssh`, `scp`, `ssh-keygen`, or `ip` (`iproute2`) binaries. Touchscreen rooting, USB Ethernet/route verification, stock backups, and runtime deployment now execute in-process in pure Rust inside [`app/core/src/remote`](app/core/src/remote/mod.rs) against a pinned `Remote files/` payload ([`assets/remote-files.json`](app/desktop/assets/remote-files.json)), and the Linux `.deb` drops `openssh-client` and `iproute2`.
> - **Objective**: Land fork capabilities upstream in ordered waves until `iranl/harmony-ng:main` can completely take over Hub firmware, OTA feeds, plugin registries, and native clients—retiring the hard fork without stranding deployed Hubs.

### Major Deviation Status

| Area | Status | Key Fork Deviations | Upstream Readiness |
| --- | --- | --- | --- |
| **1. Networking (IPv4, IPv6 & LAN Discovery)** | 🟢 Ready | Kernel `CONFIG_IPV6=m` matches upstream; fork adds `plugin_mgr_ipv6_available()`, Hub-side mDNS (`net_discover.c`), `mem_total_kb`/`ram_mb` reporting, and `AUTOFILL_HOST` guard in `Host::parse` | Clean PRs; additive fields degrade cleanly on `4.0.x` Hubs |
| **2. Token Auth, AutoFill & SSH Recovery** | 🟡 PR-Ready | Unified `1–63` `[A-Za-z0-9_.@+-]` usernames across C firmware, `hub_user.sh`, Rust, Swift, Web & Android; `/api/auth/me` `lifecycle`; `app/hub-account` vaults; `hng hub reset-auth` & Setup SSH reset; placeholder AASA `harmony-ng.downwithmusk.ca` | Firmware/UI changes PR-ready; replace AASA domain when upstream hosts one |
| **3. Host Backup, Install & Migration Tooling** | 🟢 Ready | Pure-Rust Hub + touchscreen device tools in `app/core` (zero Python/PyInstaller/OpenSSH/`iproute2`), `backup_stock*.py`, `--start-fresh` / `--import-stock-setup`, offline icon extraction, `daemon_transaction.sh`, and `hng` CLI | Meets Roadmap 5.17 (pure-Rust device tools); ready as independent upstream PRs |
| **4. Remote Firmware, RF Protocol & Bluetooth** | 🟡 Interoperable | Capability-gated RF opcodes `0x37`–`0x3B` (`rf_btpair`, `rf_netpair`, `rf_config_push`, `rf_keymap`), `device_layouts`, touchscreen BT/net pairing & i18n, `bt_bdr.c`, PS3 host/key fixes | Wire-compatible with older peers; needs firmware & remote PR batch for full parity |
| **5. Plugin Library, Runtime & Network Pairing** | 🟠 Blocked | Transactional low-space staging (`plugin_stage.h`), versioned migrations (`plugin_migration.h`), activity-scoped connect, `/api/pair-session`, `ps3-bd-remote`, shared `web-shared/` UI, and `avias8` plugin repo pins | Blocked on upstreaming `/api/pair-session` + staging APIs and publishing plugins under `iranl/harmony-ng-plugins` |
| **6. Native Clients (Desktop, Android, Apple & MCP)** | 🟡 Split | Unified Setup `hub-account` login across Windows/macOS/Linux, Companion (`app/desktop`, `app/gpui-ios`, `app/gpui-android` Android/Quest 3, macOS, tvOS, watchOS, visionOS), `app/apple-shared`, and `hng-mcp` | Control apps work against upstream `4.0.x` Hubs; **#314** proposes Svelte+Tauri in main repo, dedicated native SwiftUI Apple org repo, and separate Pebble/MCP repos |
| **7. OTA Feeds, Signing Keys & Fork Identity** | 🔴 Final Cutover | Single `avias8` Ed25519 key in `ota_keys.h`, disabled dev keys, `hub-v*` / `desktop-setup-*` tags, and active `iranl → avias8` OTA URL rewrite in `ota_source.h`, `update.sh`, and `update_source.js` | Must happen **last** via an `avias8`-signed transition release |

### Upstream Takeover Checklist

**How to read the screenshots.** These examples show the fork with sample data. The checkboxes track upstream work. The touchscreen images use the firmware’s own renderer with simulated Hub responses. Select any image to see it at full size.

[Bluetooth status](#fork-bluetooth) · [Setup and RAM](#fork-setup) · [Handset pairing](#fork-pairing) · [Plugin libraries](#fork-plugins) · [TV and Watch controls](#fork-controls) · [Updates](#fork-updates)

#### Open upstream pull requests · 15 December 2026

| PR | State | Scope and next step | Wave |
| --- | --- | --- | --- |
| [#535](https://github.com/iranl/harmony-ng/pull/535) | On hold | Plugin resource planning. Maintainers proposed starting in `app/ui`; the TypeScript marketplace fit-hint slice is now open as [#601](https://github.com/iranl/harmony-ng/pull/601). | 3 |
| [#562](https://github.com/iranl/harmony-ng/pull/562) | Ready for review | Pin a marketplace update to one release and reject ambiguous sources (rebased onto post-#561 `main`). | 3 |
| [#563](https://github.com/iranl/harmony-ng/pull/563) → [#564](https://github.com/iranl/harmony-ng/pull/564) | Drafts based on #562 | Validate settings corrections and confirm the new executable starts. | 3 |
| [#565](https://github.com/iranl/harmony-ng/pull/565) → [#566](https://github.com/iranl/harmony-ng/pull/566) | On hold with #535 | Plugin manifest checks and resource measurements in `hng-core`. | 3 |
| [#567](https://github.com/iranl/harmony-ng/pull/567) → [#568](https://github.com/iranl/harmony-ng/pull/568) → [#569](https://github.com/iranl/harmony-ng/pull/569) | On hold with #535 | Desktop inventory, visual catalog and Pebble setup previews. | 4 |
| [#571](https://github.com/iranl/harmony-ng/pull/571) | Draft | Web plugin library and network pairing. Depends on #561–#564, Hub account and RAM reporting, and `/api/pair-session`. | 4 |
| [#572](https://github.com/iranl/harmony-ng/pull/572) | Draft (splitting) | Svelte shell hooks & Tauri wiring held for #314 (pieces superseded by #514 to be dropped; `HubHttpClient` slice split into [#608](https://github.com/iranl/harmony-ng/pull/608)). | 4 |
| [#573](https://github.com/iranl/harmony-ng/pull/573) | Draft | Android plugin library, pairing and launcher. Depends on #529, #571 and Hub support. | 4 |
| [#574](https://github.com/iranl/harmony-ng/pull/574) | Draft | Desktop, iOS & Android/Quest GPUI clients (`app/gpui-android` + pure-Rust touchscreen remote port in `hng-core`). Per #314, `hng-core` device flows are wanted as small `#547` PRs (using upstream `OTA_RELEASE_PUBKEYS` and project IDs). | 4 |
| [#575](https://github.com/iranl/harmony-ng/pull/575) | Draft | AppleHubKit and SwiftUI clients (synced with Mac Companion Apple TV/Matter setup and Watch/tvOS plugin status). Standalone Swift package split into [#600](https://github.com/iranl/harmony-ng/pull/600); Apple org-repo & AutoFill domain tracked in [#314](https://github.com/iranl/harmony-ng/discussions/314) & [#584](https://github.com/iranl/harmony-ng/discussions/584). | 4 |
| [#576](https://github.com/iranl/harmony-ng/pull/576) | Draft | Pebble Companion for seven watch platforms (proposed as its own org repo in #314). | 4 |
| [#577](https://github.com/iranl/harmony-ng/pull/577) | Draft | Local MCP server for Hub clients (proposed as its own org repo in #314). | 4 |
| [#593](https://github.com/iranl/harmony-ng/pull/593) | Ready for review | `root_hub_usb`: report a refused Wi-Fi write clearly when the Hub could not join. | 1 |
| [#594](https://github.com/iranl/harmony-ng/pull/594) | Ready for review | `restore_stock`: treat a reboot that drops the SSH session as expected, not a failure. | 1 |
| [#595](https://github.com/iranl/harmony-ng/pull/595) | Ready for review | `deploy_hub`: `--start-fresh` leaves a second-hand Hub's old Logitech setup out. | 1 |
| [#596](https://github.com/iranl/harmony-ng/pull/596) | Ready for review | `tools`: build the offline icon archive from a rooted remote's backup. | 1 |
| [#597](https://github.com/iranl/harmony-ng/pull/597) | Ready for review | `auth`: `GET /api/auth/me` reports session and token lifecycle policy. | 1 |
| [#598](https://github.com/iranl/harmony-ng/pull/598) | Ready for review | `status, mdns`: report Hub RAM total and 32/64 MB class. | 1 |
| [#599](https://github.com/iranl/harmony-ng/pull/599) | Ready for review | `auth`: unified `1–63` `[A-Za-z0-9_.@+-]` username rule on the Hub and in every client. | 1 |
| [#600](https://github.com/iranl/harmony-ng/pull/600) | Draft | Standalone Swift 6 `AppleHubKit` Hub client package (zero app/signing deps; split from #575 pending #314). | 4 |
| [#601](https://github.com/iranl/harmony-ng/pull/601) | Ready for review | `ui`: show non-blocking plugin storage fit hints (`unpacked_bytes + 256 KiB <= storage.free_bytes`) in the marketplace. | 3 |
| [#608](https://github.com/iranl/harmony-ng/pull/608) | Ready for review | `ui`: clear bearer token on Hub origin change, refuse redirects (`redirect: 'error'`), and add atomic `selectHub()` (split from #572). | 1 |

[Discussion #314](https://github.com/iranl/harmony-ng/discussions/314) is converging (awaiting `@iranl`): `@alexdelprete` and `@Triskae` proposed Svelte 5 + Tauri 2 in `iranl/harmony-ng` (Hub web UI, Desktop + `hng-core` device tools, Android), a dedicated native SwiftUI org repo for all Apple platforms (iPhone, iPad, Watch, Apple TV, Vision Pro), and separate org repos for Pebble and MCP. Project domain and Apple Developer Team ownership for AutoFill are tracked in [Discussion #584](https://github.com/iranl/harmony-ng/discussions/584). The [plugin planning discussion](https://github.com/iranl/harmony-ng/pull/535) explains why `#535` and `#565`–`#569` are on hold.

<a name="fork-bluetooth"></a>

#### Wave 0 — Already Converged
- [x] Sync kernel 6.18 `CONFIG_IPV6=m` and `/data/harmony/ipv6` gating in `build/kernel6/` — merged upstream as [#438](https://github.com/iranl/harmony-ng/pull/438) (`c04dd1ed`, 2026-12-14), including the atomic `ipv6` marker refresh in `plugin_mgr.c`, the `ipv6_available()` check, and `-p 0.0.0.0:22` on every Dropbear start — **Achieves**: zero kernel divergence from `iranl/harmony-ng:main`.
- [x] Upstream the Hub-side PS3 host profile fix (generic `l2cap_set_security_exempt_handler()` in `btstack.patch`, `ps3_security_exempt()`, LIAC+GIAC, `0000` PIN, and input-agnostic `PS3:<hex>` routing) — merged upstream as [#437](https://github.com/iranl/harmony-ng/pull/437) (`89f911f4`, 2026-12-14) — **Achieves**: a paired PS3 host stays reachable from any input on upstream Hubs.
- [x] Make i18n checker test run with `file://` URLs on Windows — merged upstream as [#559](https://github.com/iranl/harmony-ng/pull/559) (`e4b450f8`, 2026-12-14).
- [x] Merge upstream `hng-ssh` ([#550](https://github.com/iranl/harmony-ng/pull/550), `fa9ab0e8`) alongside fork `hub_ssh` in `app/core`, plus upstream Svelte RF mapping ([#540](https://github.com/iranl/harmony-ng/pull/540)), save-bar/snackbar ([#555](https://github.com/iranl/harmony-ng/pull/555)), and remote swipe fixes ([#552](https://github.com/iranl/harmony-ng/pull/552)) — **Achieves**: upstream SSH client sits cleanly beside fork `hub_ssh` while `hub/*` callers migrate incrementally.
- [x] Show responsive activity tiles on the idle web remote ([#498](https://github.com/iranl/harmony-ng/pull/498)).
- [x] Document optional plugin `kind` and `unpacked_bytes` fields ([#570](https://github.com/iranl/harmony-ng/pull/570)). A missing size is unknown.
- [x] Stage low-space plugin updates without removing the installed version — merged upstream as [#561](https://github.com/iranl/harmony-ng/pull/561) (`6cb16642`, 2026-12-15), including hard-link reuse of identical files, JFFS2 overlay-aware 64 KiB batching, `.start-failed` rollback, and leftover recovery — **Achieves**: safe low-space plugin updates upstream, unblocking `#562`–`#564`.
- [x] Pack translated strings and limit the web cache on smaller Hubs ([#560](https://github.com/iranl/harmony-ng/pull/560)). Reduce shell nesting during OTA flash checks ([#579](https://github.com/iranl/harmony-ng/pull/579)). These changes are merged upstream. A successful OTA and peak memory use on a physical 32 MB Hub still need verification.
- [x] **Transition point (Roadmap 5.17)**: Port the desktop touchscreen installer and updater from PyInstaller (`hng-remote`) + external `ssh`/`scp`/`ssh-keygen`/`ip` calls into pure Rust in [`app/core/src/remote`](app/core/src/remote/mod.rs), ship pinned `Remote files/` via [`remote-files.json`](app/desktop/assets/remote-files.json), and drop `openssh-client` & `iproute2` from the Linux `.deb` — **Achieves**: both Hub and touchscreen device flows run 100% in-process in Rust with zero external runtime tooling across Windows, macOS, and Linux.
- [x] Integrate `app/gpui-android` (Android & Quest 3 GPUI proof, standalone regression tests, and shared `app/gpui-ios/src/hub/activities.rs` decoder), `release/mac-apple-pebble-060-rc2` (per-app Mac Keychain vault, Mac Companion Matter/Apple TV setup, Watch/tvOS plugin status), and `tools/stock-diagnostic/` into `main`, retiring 69 merged/superseded branches (down from 99 to 30 active branches: `main`, 4 OTA feeds, and 25 open upstream PR branches with zero orphaned branches) — **Achieves**: one clean consolidated fork `main` with zero stale feature or proof branches.
- [x] Make clients treat `/api/auth/me` `lifecycle`, mDNS `ram_mb`, `/api/pair-session`, and legacy 31-byte `pat:`/username replies as optional/backward-compatible — **Achieves**: fork Companion and Apple clients already work safely against stock upstream `4.0.x` Hubs.

<p align="center">
  <a href=".github/images/rollout/watch-bluetooth.png"><img src=".github/images/rollout/watch-bluetooth.png" width="21%" alt="Watch showing a connected PS3 Blu-ray remote and a disconnected handset"></a>
</p>
<p align="center"><em>The Watch shows Bluetooth connection status. Upstream merged the PS3 host profile. Pairing a physical Blu-ray remote to the Hub is a separate feature in Wave 2.</em></p>

<a name="fork-setup"></a>

#### Wave 1 — Standalone Tooling, Auth Hardening & Networking PRs
- [ ] Upstream unified username rules (`1–63` `[A-Za-z0-9_.@+-]` across `http_auth.*`, `http_api_*.c`, `hub_user.sh`, Web, and Android) plus additive `GET /api/auth/me` `lifecycle` metadata — **Achieves**: eliminates email-username lockouts across every client and exposes session/PAT policy uniformly.
- [ ] Upstream `net_discover.c` mDNS helper, additive `mem_total_kb`/`ram_mb` reporting, and `plugin_mgr_ipv6_available()` — **Achieves**: enables pre-install IPv6/RAM checks and Hub-side LAN discovery on upstream firmware.
- [ ] Upstream host tooling (`backup_stock*.py`, `--start-fresh` / `--import-stock-setup`, offline icon extraction, `daemon_transaction.sh`) and `hng` CLI including `hng hub reset-auth` — **Achieves**: delivers owner backups, clean factory re-deploys, and self-service SSH password recovery directly in upstream.

<p align="center">
  <a href=".github/images/rollout/windows-install.png"><img src=".github/images/rollout/windows-install.png" width="53%" alt="Simulated Windows Setup showing the two import choices before installation"></a>
  <a href=".github/images/rollout/watch-status.png"><img src=".github/images/rollout/watch-status.png" width="22%" alt="Apple Watch showing a connected sample Hub running 4.0.3 with 64 MB RAM"></a>
</p>
<p align="center"><em>Windows Setup lets you keep devices and activities or start fresh. On Apple Watch, the connected Hub reports firmware and RAM.</em></p>

<a name="fork-pairing"></a>

#### Wave 2 — Remote Firmware, RF & Bluetooth Parity PRs
- [ ] Upstream `bt_bdr.c` (`POST /api/bt-bd-remote`) and `bt_remote.c` held-key / forget fixes as a separate PR or plugin (the PS3 host-pairing half already landed in [#437](https://github.com/iranl/harmony-ng/pull/437); the maintainer asked for BD Remote input to stay out of that PR) — **Achieves**: full BD Remote pairing reliability on upstream Hubs.
- [ ] Upstream capability-gated RF opcodes `0x37`–`0x3B`, `device_layouts`, and touchscreen remote BT/network pairing & localization UIs — **Achieves**: full on-remote pairing and structured device command layouts while keeping older upstream/fork remotes interoperable.

<p align="center">
  <a href=".github/images/rollout/bd-choose.png"><img src=".github/images/rollout/bd-choose.png" width="25%" alt="Bluetooth Pairing with Sony BD Remote to Hub highlighted"></a>
  <a href=".github/images/rollout/bd-search.png"><img src=".github/images/rollout/bd-search.png" width="25%" alt="Nine seconds left to hold START and ENTER while the Hub searches"></a>
  <a href=".github/images/rollout/bd-paired.png"><img src=".github/images/rollout/bd-paired.png" width="25%" alt="Touchscreen confirming BD Remote registered with a Done button"></a>
</p>
<p align="center"><em>Pairing from the fork’s touchscreen remote. Choose Sony BD Remote to Hub, hold START and ENTER on the Sony handset, then wait for registration.</em></p>

> [!IMPORTANT]
> **Plugin-first constraint (maintainer feedback on [#437](https://github.com/iranl/harmony-ng/pull/437))**: upstream does not want on-remote pairing UI or RF-remote pairing opcodes in core firmware. Pairing is a one-time operation that does not belong on the Harmony remotes, device specifics belong in plugins so only their users carry the flash cost, and a remote plugin system is under consideration. The on-remote pairing parts of Wave 2 therefore stay fork-only until they can be reshaped as plugins or that remote plugin system exists.
>
> **PR etiquette upstream asked for**: draft PRs are not reviewed, so mark them ready when done; answer review feedback in a separate comment that says how each point was addressed and when the PR is ready for review again.

<a name="fork-plugins"></a>

#### Wave 3 — Plugin Runtime, Network Pairing & Shared Library PRs
- [ ] Upstream transactional low-space plugin staging (`plugin_stage.h`), versioned migrations (`plugin_migration.h`), activity-scoped plugin connections (`plugin_connect.c`), and `/api/pair-session` + `expectedPairHost` guards — **Achieves**: safe plugin upgrades on 32 MB Hubs and race-free Apple TV / Matter pairing.
- [ ] Upstream the generic `bluetooth-bd-v1` remote plugin support (the firmware bundles no plugin; `ps3-bd-remote` is a catalog plugin), the `web-shared/` visual plugin library UI, and publish `ps3-bd-remote` and signed `apple-tv` (`1.1.0+`) & `harmony-matter` (`0.3.1+`) packages to `iranl/harmony-ng-plugins` — **Achieves**: removes every `avias8` plugin repository pin from `fork_format()` and `app/plugins/plugins.json`.

<p align="center">
  <a href=".github/images/rollout/remote-plugins.png"><img src=".github/images/rollout/remote-plugins.png" width="21%" alt="iPhone Remote plugins showing the PS3 Blu-ray remote plugin"></a>
  <a href=".github/images/rollout/device-plugins.png"><img src=".github/images/rollout/device-plugins.png" width="21%" alt="iPhone Device plugins showing Apple TV running, a receiver likely to fit and a player needing more space"></a>
  <a href=".github/images/rollout/plugin-usage.png"><img src=".github/images/rollout/plugin-usage.png" width="21%" alt="Expanded Hub details with storage, available memory and Apple TV plugin usage"></a>
</p>
<p align="center"><em>Remote plugins handle incoming button presses. Device plugins control equipment. Open Hub details to check storage and memory before installing.</em></p>

<a name="fork-controls"></a>

#### Wave 4 — Native Clients & AutoFill Domain Handoff
- [ ] Adopt an upstream-owned AutoFill AASA domain (replacing the `harmony-ng.downwithmusk.ca` placeholder) and upstream Linux Flatpak/App IDs across `app/hub-account`, `app/apple-passwords`, `app/apple-shared`, `app/gpui-ios`, and `app/desktop` — **Achieves**: unified Apple Passwords AutoFill association and native packaging with zero fork domains or bundle IDs.
- [ ] Switch Desktop Setup release pins (`package_setup.py`, `upgrade_runtime.py`, `app/desktop/assets/`) to upstream `iranl/harmony-ng` Hub & remote releases and upstream/align Companion, Apple apps, and `hng-mcp` — **Achieves**: fresh Hub/remote installations and all control apps ship directly from upstream.

<p align="center">
  <a href=".github/images/rollout/tvos-control.png"><img src=".github/images/rollout/tvos-control.png" width="61%" alt="Apple TV Companion showing activity selection, playback and navigation"></a>
  <a href="app/watchos/Screenshots/Navigation.png"><img src="app/watchos/Screenshots/Navigation.png" width="21%" alt="Watch navigation pad for Apple TV with Crown volume"></a>
</p>
<p align="center"><em>Apple TV and Watch both offer playback and navigation. Use the Siri Remote to move between controls on the TV, or the Digital Crown to adjust volume from your wrist.</em></p>

<a name="fork-updates"></a>

#### Wave 5 — Final Cutover (Retire the Fork OTA Feed)
- [ ] Publish one **`avias8`-signed transition OTA release** whose `ota_keys.h` trusts upstream `iranl/harmony-ng` `OTA_RELEASE_PUBKEYS` and whose `ota_source.h`, `update.sh`, and `update_source.js` remove the `iranl → avias8` URL rewrite — **Achieves**: every deployed fork Hub seamlessly migrates onto `iranl/harmony-ng:main` via normal OTA without USB or SSH intervention, letting `avias8/harmony-ng` retire into a clean mirror.

<p align="center">
  <a href=".github/images/rollout/windows-upgrade.png"><img src=".github/images/rollout/windows-upgrade.png" width="49%" alt="Windows Setup preview identifying the avias8 upgrade and backup step"></a>
  <a href=".github/images/rollout/remote-update.png"><img src=".github/images/rollout/remote-update.png" width="26%" alt="Touchscreen Firmware Update showing remote version 4.0.3 and Check for Updates"></a>
</p>
<p align="center"><em>Setup identifies the fork supplying the Hub upgrade. The handset checks for its own image on the Hub. The upstream feed transition is still planned.</em></p>

<details>
<summary><strong>Full technical deviation spec (file-level reference)</strong></summary>

### 1. Hard Fork Lock-In (Identity, OTA Feeds, Keys & Versioning)

| Area | Upstream (`iranl/harmony-ng:main`) | Fork (`avias8/harmony-ng:main`) | Files |
| --- | --- | --- | --- |
| **Firmware Version** | `4.0.0` | `4.1.2` (desktop Setup installs `4.0.5`, then the Hub updates itself to `4.1.2`) | [`VERSION`](VERSION), [`harmony_version.h`](payload/source/harmony_version.h), [`hub-version.txt`](app/desktop/assets/hub-version.txt) |
| **OTA Update URLs** | `iranl/harmony-ng/{ota4,ota-beta,ota4-time64,ota-beta-time64,ota-dev}` | `avias8/harmony-ng/*` **plus active rewrite**: `ota_source_normalize()`, `update.sh`, and web `update_source.js` rewrite any `iranl/harmony-ng/ota*` URL back to `avias8` | [`ota_source.h`](payload/source/ota_source.h), [`update.sh`](payload/scripts/update.sh), [`http_api_ota.c`](payload/source/http_api_ota.c), [`update_source.js`](frontend/src/utils/update_source.js) |
| **OTA Signing Keys** | 2 upstream release Ed25519 keys + 1 dev key | **Single `avias8` release Ed25519 key** (`0x0d, 0xc6, ...`); `OTA_DEV_PUBKEYS` disabled | [`ota_keys.h`](payload/source/ota_keys.h), [`fork-ota.pub`](app/core/src/fork-ota.pub) |
| **Release Tag Scheme** | `v<ver>` | `hub-v<ver>` (Hub OTA notices), `desktop-setup-<ver>` / `setup-v<ver>-rc.N` (Setup) | [`http_api_ota.c`](payload/source/http_api_ota.c), [`package_setup.py`](app/desktop/scripts/package_setup.py), [`upgrade_runtime.py`](app/desktop/scripts/upgrade_runtime.py) |
| **Custom Domains / App IDs** | None | `https://harmony-ng.downwithmusk.ca/` (Apple/password-manager AutoFill AASA placeholder), `www.avivarma.ca/harmony-ng/companion/`, Flatpak/Linux ID `io.github.avias8.harmonyng.companion` | [`app/hub-account/src/lib.rs`](app/hub-account/src/lib.rs), [`app/apple-passwords`](app/apple-passwords/README.md), [`app/desktop/linux`](app/desktop/linux/COMPANION_RELEASE.md) |

<p align="center">
  <a href=".github/images/rollout/windows-handset.png"><img src=".github/images/rollout/windows-handset.png" width="49%" alt="Simulated Windows Setup offering to back up and update a Harmony Ultimate"></a>
</p>
<p align="center"><em>The Windows preview identifies the target handset and package version before backup and update. This example shows the earlier 4.0.2 package.</em></p>

### 2. Networking: IPv4, IPv6 & LAN Discovery

- **Kernel IPv6 (`CONFIG_IPV6=m`) — zero deviation**: `build/kernel6/` is identical to `origin/main` (upstream already merged `CONFIG_IPV6=m` in [`harmony_hub.config`](build/kernel6/harmony_hub.config) and `/data/harmony/ipv6` gating in [`modprobe.sh`](build/kernel6/modprobe.sh)). The only fork IPv6 delta is `plugin_mgr_ipv6_available()` in [`plugin_mgr.c`](payload/source/plugin_mgr.c), which verifies IPv6 kernel availability before installing plugins declaring `"needs": ["ipv6"]`.
- **IPv4 & host validation in clients**: [`app/core/src/net.rs`](app/core/src/net.rs) (`Host::parse`) accepts IPv4, IPv6, and `.local` mDNS names while explicitly rejecting `AUTOFILL_HOST` (`harmony-ng.downwithmusk.ca`). [`app/desktop/src/pebble.rs`](app/desktop/src/pebble.rs) restricts Pebble watchapp targets to private IPv4 or single-label `.local` over HTTP port `8089` and blocks token creation over cleartext HTTP when login is enabled.
- **Hub-side LAN discovery**: [`net_discover.c`](payload/source/net_discover.c) (+426 lines) adds Hub-side mDNS discovery used by `/api/pair-session` (e.g., Apple TV `_companion-link`).
- **Additive RAM reporting**: [`hub_info.c`](payload/source/hub_info.c), [`http_api_system.c`](payload/source/http_api_system.c), and [`hub_mdns.c`](payload/source/hub_mdns.c) expose `mem_total_kb` in `GET /api/status` and append optional `ram_mb=32|64` as the last `_harmony-ng._tcp` mDNS TXT record. Clients degrade cleanly when absent.

<p align="center">
  <a href=".github/images/rollout/watch-hubs.png"><img src=".github/images/rollout/watch-hubs.png" width="25%" alt="Watch Hubs list with Check saved Hubs and Add Hub"></a>
  <a href=".github/images/rollout/tv-connection.png"><img src=".github/images/rollout/tv-connection.png" width="19%" alt="Apple TV connection form with a saved tv.local target and a new connection option"></a>
</p>
<p align="center"><em>A saved Hub can be checked again from the Watch. For Apple TV pairing on iPhone, select a saved connection or enter a hostname.</em></p>

### 3. Token Authentication, AutoFill & SSH Recovery

- **Hub firmware ([`http_auth.h`](payload/source/http_auth.h), [`http_api_auth.c`](payload/source/http_api_auth.c), [`http_api_system.c`](payload/source/http_api_system.c), [`hub_user.sh`](payload/scripts/hub_user.sh))**: Unifies username validation (`1–63` ASCII bytes `[A-Za-z0-9_.@+-]`, supporting email-style usernames), returns `"username"` on `POST /api/system-action` `action: "auth"`, and adds the optional static `"lifecycle"` object (`{"version":1,"session_ttl_seconds":86400,"session_sliding":false,"pat_expires":false}`) to `GET /api/auth/me`.
- **Client auth, AutoFill & vault layer**: [`app/hub-account`](app/hub-account/src/lib.rs) and [`docs/AUTH_LIFECYCLE_CONTRACT.md`](docs/AUTH_LIFECYCLE_CONTRACT.md) implement mDNS `hub_id`-bound credential reuse, unified Windows/macOS/Linux Setup login (`hub_login.rs` pre-filling `admin`, preserving entered passwords on failure), OS vault storage (Windows Credential Manager / macOS Keychain / Linux secret store), per-device PAT issuance/revocation (supporting both 63-byte and legacy 31-byte Hub `pat:` truncation), and `verify_setup_update()` release guards. Web, Android, iOS (`app/gpui-ios`), and `app/apple-shared` enforce matching `1–63` `[A-Za-z0-9_.@+-]` validation; [`app/apple-passwords`](app/apple-passwords/README.md) documents `harmony-ng.downwithmusk.ca` as a replaceable AutoFill association placeholder.
- **Self-service SSH auth reset**: [`app/core/src/hub/reset_auth.rs`](app/core/src/hub/reset_auth.rs), `hng hub reset-auth` ([`app/cli/src/main.rs`](app/cli/src/main.rs)), and Setup **Recover your Hub › Reset Hub web UI sign-in over SSH** ([`flows.rs`](app/desktop/src/flows.rs)) allow owners locked out of web auth to disable sign-in or reset an admin password over SSH with stdin secret streaming.

<p align="center">
  <a href=".github/images/rollout/iphone-login.png"><img src=".github/images/rollout/iphone-login.png" width="20%" alt="iPhone Hub sign-in with AutoFill, Sign in and remember, and Sign in once"></a>
  <a href=".github/images/rollout/watch-login.png"><img src=".github/images/rollout/watch-login.png" width="25%" alt="Apple Watch sign-in showing the trusted Wi-Fi warning and AutoFill"></a>
</p>
<p align="center"><em>Choose Sign in once on a shared phone. The Watch sign-in screen shows the AutoFill option.</em></p>

### 4. Plugin Library, Marketplace Pins & Plugin Runtime

| Component | Deviation from `origin/main` | Files |
| --- | --- | --- |
| **Transactional Low-Space Upgrades** | Stages new plugin trees alongside the running version, enforces `PLUGIN_FLASH_RESERVE`, and waits for executable launch before retiring the prior package | [`plugin_mgr.c`](payload/source/plugin_mgr.c), [`plugin_stage.h`](payload/source/plugin_stage.h) |
| **Versioned Settings & Migrations** | Schema validation and versioned device-settings migrations during updates; fails closed without a migration path | [`plugin_migration.h`](payload/source/plugin_migration.h), [`plugin_config.h`](payload/source/plugin_config.h), [`config_store.c`](payload/source/config_store.c) |
| **Activity-Scoped Connections** | Connects/disconnects network plugins (`connect: "activity"`) synchronously with activity start/stop | [`plugin_connect.c`](payload/source/plugin_connect.c) |
| **Network Pairing Session API** | Adds `GET /api/pair-session/devices` & `/api/pair-session` (mDNS discovery, PIN/confirm pairing, activity/remote-key wiring) plus `expectedPairHost` race checks in `POST /api/device-save` | [`pair_session.c`](payload/source/pair_session.c), [`http_api_plugins.c`](payload/source/http_api_plugins.c), [`http_api_devices.c`](payload/source/http_api_devices.c) |
| **Fork Catalog & Release Pinning** | `fork_format()` hardcodes `avias8/harmony-ng-plugins` (`apple-tv-v%s`) and `avias8/harmony-matter` (`v%s`); [`plugins.json`](app/plugins/plugins.json) pins Matter `0.3.1` & Apple TV `1.1.0` by SHA-256 and unpacked byte budget | [`plugin_mgr.c`](payload/source/plugin_mgr.c), [`app/plugins/plugins.json`](app/plugins/plugins.json) |
| **Remote Input Plugins (`ps3-bd-remote`)** | Any data-only `bluetooth-bd-v1` remote plugin from the catalog drives the Hub's BD channel; the firmware and apps ship none. | [`ps3-bd-remote`](https://github.com/avias8/harmony-ng-plugins/tree/main/ps3-bd-remote), [`remote_input.h`](payload/source/remote_input.h) |
| **Shared Visual Plugin Library UI** | Searchable catalog, SVG artwork, update guard, and resource planning shared across WebUI, Android, Desktop, and Apple clients | [`plugin_library.mjs`](web-shared/plugin_library.mjs), [`plugin_update.mjs`](web-shared/plugin_update.mjs), [`docs/PLUGIN_LIBRARY.md`](docs/PLUGIN_LIBRARY.md) |

<p align="center">
  <a href=".github/images/rollout/windows-plugins.png"><img src=".github/images/rollout/windows-plugins.png" width="46%" alt="Windows Setup showing Device plugins, Remote plugins and the Apple TV installation option"></a>
  <a href=".github/images/rollout/tv-pin.png"><img src=".github/images/rollout/tv-pin.png" width="22%" alt="Touchscreen with an empty four-digit Apple TV pairing keypad"></a>
  <a href=".github/images/rollout/tv-paired.png"><img src=".github/images/rollout/tv-paired.png" width="22%" alt="Apple TV pairing confirmation on the handset"></a>
</p>
<p align="center"><em>Windows Setup separates device and remote plugins. On a compatible touchscreen, enter the code displayed by the Apple TV and wait for confirmation.</em></p>

### 5. Remote Firmware, RF Protocol & Bluetooth

`remote/deploy_remote.py` and the `remote/` deployment scripts match `origin/main` (desktop Setup runs the touchscreen installer and updater in-process in pure Rust via [`app/core/src/remote`](app/core/src/remote/mod.rs), with `4.0.2` bundle compatibility handled natively in [`deploy.rs`](app/core/src/remote/deploy.rs)). Firmware modifications live in `payload/source/`:

- **Touchscreen remote UI (`payload/source/remote/`, 22 files)**: On-remote Bluetooth pairing wizard ([`remote_ui_btpair.c`](payload/source/remote/remote_ui_btpair.c)), on-remote network pairing UI ([`remote_ui_netpair.c`](payload/source/remote/remote_ui_netpair.c)), structured device command layouts/groups ([`remote_ui_devices.c`](payload/source/remote/remote_ui_devices.c), [`device_layouts.c`](payload/source/device_layouts.c), [`device_layouts_data.c`](payload/source/device_layouts_data.c), [`gen_device_layouts.py`](tools/gen_device_layouts.py)), remote localization ([`remote_i18n.c`](payload/source/remote/remote_i18n.c)), and state/config sync updates.
- **Capability-gated RF opcodes ([`rf_proto.h`](payload/source/rf_proto.h))**: Adds `0x37` `RF_MSG_BT_PAIR_REQUEST` / `0x38` `RF_MSG_BT_PAIR_STATUS` ([`rf_btpair.c`](payload/source/rf_btpair.c)), `0x39` `RF_MSG_DEVICE_CMD_META` + `RF_DEVICE_PAIRABLE` ([`rf_config_push.c`](payload/source/rf_config_push.c)), `0x3A` `RF_MSG_PAIR_STATUS` / `0x3B` `RF_MSG_PAIR_INPUT` ([`rf_netpair.c`](payload/source/rf_netpair.c)), [`rf_hid_keyboard.h`](payload/source/rf_hid_keyboard.h), and [`rf_keymap.c`](payload/source/rf_keymap.c). Older upstream/fork peers safely ignore unadvertised capabilities.
- **Hub Bluetooth & PS3 BD Remote (`payload/source/hub_btstack/`, [`btstack.patch`](build/patches/btstack.patch), [`http_api_remotes.c`](payload/source/http_api_remotes.c))**: Adds [`bt_bdr.c`](payload/source/hub_btstack/bt_bdr.c), `POST /api/bt-bd-remote` (`pair`/`forget`), `bd_remote` status in `GET /api/bt-status`, PS3 host-pairing fixes, and held-key / forget-during-registration fixes in [`bt_remote.c`](payload/source/hub_btstack/bt_remote.c).

<p align="center">
  <a href=".github/images/rollout/mac-remotes.png"><img src=".github/images/rollout/mac-remotes.png" width="47%" alt="Mac Companion showing Light 2 on a Harmony Companion and a PS3 pairing option"></a>
  <a href=".github/images/rollout/elite-mapping.png"><img src=".github/images/rollout/elite-mapping.png" width="44%" alt="Elite button editor showing InputTV assigned to Red, with on-screen and hidden commands"></a>
</p>
<p align="center"><em>Mac Companion highlights the key you press. In the Elite editor, a command can be mapped to a key, shown on the touchscreen or hidden.</em></p>

### 6. Native Clients, Web UI & Host Tooling

- **Rust device core & CLI**: [`app/core`](app/core/src/lib.rs) and [`app/cli`](app/cli/src/main.rs) implement USB HID, `russh` SSH, root, stock backup + native-only local TAR (`stock_export.rs`), kernel 6.18 switch/rollback, deploy, restore-stock, `reset-auth`, and signed release verification.
- **GPUI, Apple & MCP clients**: [`app/desktop`](app/desktop/README.md) (Setup `0.63.0` & Companion), `app/gpui-ios`, `app/apple-shared`, `app/macos-companion`, `app/tvos`, `app/watchos`, `app/visionos`, `app/input-editor`, `app/remotes`, `app/device-library`, `app/shell`, and [`app/mcp`](app/mcp/README.md).
- The [Svelte Hub UI](app/ui/README.md) provides the activity launcher, network pairing, plugin library and eight languages. The fork uses GPUI for native Android development.
- **Host tooling**: [`backup_stock.py`](tools/backup_stock.py), [`backup_stock_native.py`](tools/backup_stock_native.py), `--start-fresh` / `--import-stock-setup` in [`deploy_hub.py`](build/deploy_hub.py), offline remote-backup icon extraction in [`harmony_firmware.py`](tools/harmony_firmware.py), PS3 BD migration in [`migrate_hub_configs.py`](tools/migrate_hub_configs.py), and [`review_daemon_update.py`](tools/review_daemon_update.py) / [`daemon_transaction.sh`](tools/daemon_transaction.sh).

<p align="center">
  <a href=".github/images/rollout/readyware-import.png"><img src=".github/images/rollout/readyware-import.png" width="18%" alt="iPhone Remote Finder with Open ReadyWare and Import JSON"></a>
  <a href=".github/images/mac-companion.png"><img src=".github/images/mac-companion.png" width="58%" alt="Mac Companion with an Apple TV control pad and startup commands"></a>
</p>
<p align="center"><em>On iPhone, Remote Finder imports a READYWARE JSON file. Mac Companion puts device controls next to the activity sequence.</em></p>

</details>

## Companion apps

**You need a Hub running Harmony-NG.** These apps cannot connect to stock Logitech firmware. If your Hub already runs Harmony-NG, join the same trusted network and select the Hub or enter its address. You can also open `http://<hub-ip>:8089` in a browser.

| Platform | What you can do | Latest direct downloads |
| --- | --- | --- |
| **iPhone & iPad** · iOS or iPadOS 15+ | Switch rooms, start activities, control devices and browse the Device Library. | [TestFlight · build 19](https://testflight.apple.com/join/mATMudD7) · [Unsigned IPA · build 8](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-iOS-1.0.0-8.ipa) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-iOS-1.0.0-8.ipa.sha256) · [Release notes](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.60.0-preview.2) |
| **Apple Watch** · watchOS 10+ | Start activities, control playback and adjust volume with the Digital Crown. | [Join the same beta on your paired iPhone](https://testflight.apple.com/join/mATMudD7) · [Watch guide](app/watchos/README.md) |
| **Windows Companion 0.63.0** · Intel/AMD (`x64`) | Native GPUI remote control, live button feedback, sequence editing, and plugin/Matter management on Windows. | [0.63.0 Windows x64 Companion ZIP (unsigned)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-windows-x64.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-windows-x64.zip.sha256) · [0.63 notes](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0) |
| **Mac Companion** · Universal `0.63.0` (`arm64` + `x86_64`, macOS 12+) · Native SwiftUI `0.63.0` (`arm64` + `x86_64`, macOS 14+) | Start activities from the menu bar, pin a remote and edit command sequences. | [0.63.0 GPUI Universal ZIP (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-macOS-universal.zip) · [0.63.0 SwiftUI Universal ZIP (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-Native-0.63.0-macOS-universal.zip) · [1.0 SwiftUI DMG (`arm64`, notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-Companion-1.0-arm64.dmg) · [0.63 checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/SHA256SUMS.txt) · [0.63 notes](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0) |
| **Linux Companion 0.63.0** · Intel/AMD (`x86_64`) & ARM64 (`aarch64`) | Control devices and activities, edit sequences and see live button presses on X11 or Wayland. | **Intel/AMD (`x86_64`)**: [`.deb`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-companion-amd64.deb) · [`.flatpak`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-x86_64.flatpak)<br>**ARM64 (`aarch64`)**: [`.deb`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-companion-arm64.deb) · [`.flatpak`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-aarch64.flatpak)<br>[SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/SHA256SUMS.txt) · [Companion page](https://www.avivarma.ca/harmony-ng/companion/) |
| **Apple TV** · tvOS 17+ | Start activities, control playback, adjust volume and edit sequences with the Siri Remote. | [TestFlight · build 6](APPLE-INSTALL.md#testflight) · [Current Xcode project](app/tvos/) · [Earlier configuration-only source](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-tvOS-Source.zip) |
| **Vision Pro** · visionOS 2+ | Switch activities and send device commands from a floating remote window. | [Xcode project](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-visionOS-Source.zip) |
| **Android & Meta Quest 3** · Standalone Companion `0.60.0` (`ARM64` & `x86_64`) | Native GPUI remote control (~13 MB, zero USB/firmware tools) for phones, tablets, and Quest 3. | [Companion ARM64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-arm64-v8a.apk) · [Companion x86_64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-x86_64.apk) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Android-Companion-SHA256SUMS.txt) · [Upstream APK releases](https://github.com/iranl/harmony-ng/releases) |

### Installing Apple previews

**TestFlight · 1.0.0 (19)** — [Join the public beta](https://testflight.apple.com/join/mATMudD7) on your iPhone or iPad. For Apple Watch, open Harmony-NG in TestFlight on the paired iPhone and install the Watch app. On the Watch, choose **Add Hub**, enter your Hub’s address and sign in if prompted. The Watch connects directly to the Hub over your local network.

**AltStore · 1.0.0 (8)** — The unsigned IPA includes the Device Library for iPhone and iPad only. Use TestFlight for Apple Watch support. To sideload build 8, sign it with your own Apple Account using AltStore Classic and AltServer.

[AltStore source](https://www.avivarma.ca/harmony-ng-ios/altstore.json) · [0.60 Mobile source kit](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Apple-Mobile-0.60.0-source.zip) · [iOS source (`build 8`)](https://github.com/avias8/harmony-ng/tree/apple-preview-3/app/gpui-ios) · [Xcode instructions](APPLE-INSTALL.md) · [0.60 checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/SHA256SUMS.txt) · [Mac & Apple Auth To-Do](to-do.md)

**Device Library** — On iPhone or iPad, sign in as a Hub administrator and open **Devices → Add or manage devices** to search the Harmony IR Archive or import READYWARE JSON.

**Apple TV · 1.0.0 (6)** — Submitted for external beta review. Check TestFlight for availability on Apple TV. See the [Apple installation guide](APPLE-INSTALL.md) for setup and source versions. Apple TV and Vision Pro source builds require Xcode on a Mac.

## Desktop Setup

**Step-by-step visual walkthrough:** See the [**Desktop Setup End-to-End Hub Installation Guide**](docs/DESKTOP_SETUP_GUIDE.md) for screenshots and instructions covering USB detection, stock firmware updates, 2.4 GHz Wi-Fi setup, automatic USB SSH enablement, verified stock backups, and the live 7-phase Harmony-NG installation.

**Need a stock backup without installing anything?** [Save or check both Logitech folders with staged BusyBox](tools/STOCK_BACKUP.md) or run the [network-only native backup script](tools/STOCK_BACKUP_NATIVE.md) ([Settings Backup 0.50.0 ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Settings-Backup-0.50.0.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Settings-Backup-0.50.0.zip.sha256)). A new copy requires existing owner access.

Use **Setup** for firmware and backups. For everyday control, use [Companion](#companion-apps). Windows Build 33 bundles Hub 4.0.5 and Remote 4.1.2 (Linux 6.18) and can download signed Hub updates through the PC.

> [!WARNING]
> Use a spare Hub and keep a verified private backup. **Mac Setup build 9 completed a verified temporary backup on an Intel Mac.** The [hardware test](APPLE-INSTALL.md#intel-mac-backup-check) covered backup only. Mac Setup **build 12** passed bundle, signature, tamper, USB enumeration, and simulated backup checks on Apple silicon and Intel (Rosetta). The 0.61.0 builds have been tested with simulated Hubs only. Physical end-to-end installation, restore, and temporary backups on Windows and Apple silicon still need hardware testing. If you depend on a stock touchscreen remote, keep the remote and Hub on Logitech software. A stock touchscreen cannot control a converted Hub.

| Installer | Direct downloads | Before you start |
| --- | --- | --- |
| **Windows Intel/AMD (`x64`) · `0.63.0 Build 33` (Unified)** | [Windows x64 Setup ZIP](https://github.com/avias8/harmony-ng/releases/download/windows-setup-0.63.0-build33/Harmony-NG-Setup-0.63.0-build33-windows-x64-unsigned.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/windows-setup-0.63.0-build33/Harmony-NG-Setup-0.63.0-build33-windows-x64-unsigned.zip.sha256) · [Notes](https://github.com/avias8/harmony-ng/releases/tag/windows-setup-0.63.0-build33) | Unsigned. Single download for factory Hub first installs, previously rooted Hubs, Pro 2400 6.18 mid-install resume, direct USB/LAN updates, Matter setup, and unified touchscreen remote install/6.18 move. Supersedes Build 32, Build 29, and Build 18. |
| **Mac · `0.63.0` Universal (`arm64` + `x86_64`, notarized)** & **`0.2.0` (`arm64`, notarized)** | [0.63.0 build 18 Universal ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip) · [Build 18 SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip.sha256) · [Build 11 (owner-only)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-build11-macOS-universal-unnotarized.zip) · [Original upgrade-only ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-macOS-universal-unnotarized.zip) · [0.2.0 `arm64` ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-Setup-0.2.0-macos-arm64.zip) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/SHA256SUMS.txt) · [0.63 Notes](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0) | **Build 18** requires macOS 12 or later. Unified end-to-end pure-Rust Setup matching Windows (Hub 4.0.5 bundled) for stock Hub first installs and compatible upgrades. Keep newer Hubs on their current firmware. |
| **Linux Intel/AMD (`x86_64`) & ARM64 · `0.63.0`** | [amd64.deb](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-desktop-amd64.deb) · [x86_64.tar.gz](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Linux-x86_64.tar.gz) · [arm64.deb](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-desktop-arm64.deb) · [aarch64.tar.gz](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Linux-aarch64.tar.gz) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/SHA256SUMS.txt) | First installation on standard Logitech Hubs and supported touchscreens, plus upgrades for compatible Harmony-NG v4 Hubs. **Linux USB has been tested with virtual devices only.** |

### Windows & Mac Setup

[Download Windows x64 Setup 0.63.0 Build 33 — Unified (ZIP)](https://github.com/avias8/harmony-ng/releases/download/windows-setup-0.63.0-build33/Harmony-NG-Setup-0.63.0-build33-windows-x64-unsigned.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/windows-setup-0.63.0-build33/Harmony-NG-Setup-0.63.0-build33-windows-x64-unsigned.zip.sha256) · [Release notes](https://github.com/avias8/harmony-ng/releases/tag/windows-setup-0.63.0-build33) · [Windows guide](https://www.avivarma.ca/harmony-ng/#windows)

Windows **Build 33** replaces Build 32, Build 29, and Build 18 downloads: it handles factory Logitech Hub first installs, previously rooted Hub verification and resume, mid-install Pro 2400 Linux 6.18 resume and post-reboot IP rediscovery, Harmony-NG updates over direct USB or LAN, guided Matter setup, and unified touchscreen remote conversion, repair, and Linux 6.18 migration in one workflow.

[Download Mac Setup 0.63.0 build 18 (Universal ZIP, notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip) · [Build 18 SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip.sha256) · [Mac Setup 0.2.0 (`arm64`, notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-Setup-0.2.0-macos-arm64.zip) · [0.63 release notes](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0) · [Mac & Apple release checklist](to-do.md)

**First installation on Windows (Build 33) or Mac (Build 18)** works end to end over USB on a standard Hub (skin 97 or 106) running Logitech firmware — see the [step-by-step walkthrough](docs/DESKTOP_SETUP_GUIDE.md). Connect one Hub by micro-USB data cable, optionally update older stock firmware in-app, connect to 2.4 GHz Wi-Fi (or keep the existing network), and choose whether to import your Logitech devices and activities.

Choose **Back up settings**. Setup creates an Ed25519 owner key if needed, enables SSH over USB HID if the Hub does not yet accept SSH, and saves a verified `/cache` and `/data` `.tar` archive plus `.sha256` sidecar before pausing at a confirmation checkpoint. Keep USB and Wi-Fi connected. Use **Show in File Explorer** or **Show in Finder** to inspect the backup, choose **Stop here** for a backup-only run, or choose **Continue installation** to run the 7-phase Harmony-NG switch and deployment. [Desktop Setup notes and USB troubleshooting](app/desktop/README.md) cover diagnostics and owner-only builds.

Check the ZIP against the release checksum, extract it to a private folder outside cloud sync and open **Harmony-NG Setup.app** on Mac or **Harmony-NG Setup.exe** on Windows. Choose **Set up Hub** for a Logitech Hub, **Upgrade Harmony-NG** for a compatible v4 installation or **Manage a Hub** to leave firmware unchanged. The separate runtime archive is for developers.

If Windows reports a missing `VCRUNTIME140.dll`, install the [Microsoft Visual C++ Redistributable for x64](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170) and reopen Setup.

To explore without hardware, run `"Harmony-NG Setup.exe" --preview` in Command Prompt from the extracted folder. Check for **Simulated Hub** before trying the walkthrough.

<p align="center">
  <img src=".github/images/tvos-activities.png" width="62%" alt="Apple TV editing the devices and command sequences for Watch TV">
  <img src=".github/images/mac-setup.png" width="34%" alt="Mac Setup showing four remote models on a simulated Hub">
</p>
<p align="center"><em>Apple TV activity editor · Mac Setup remote management</em></p>

### Linux Setup and Companion

**0.63.0** (`0.63.0~preview1-1`) runs on Intel/AMD and ARM64. Choose one download below. The combined package includes both apps.

- **Setup** is now a unified end-to-end pure-Rust Setup build matching Windows and Mac (see the [visual walkthrough](docs/DESKTOP_SETUP_GUIDE.md)): USB detection, optional in-app stock firmware updates, 2.4 GHz Wi-Fi setup, automatic Ed25519 owner key creation and USB SSH enablement, verified `/cache` & `/data` backup with confirmation checkpoint, Linux 6.18 switch, and Harmony-NG `4.0.2` deployment, plus upgrades and management for existing Harmony-NG v4 Hubs. Keep the TAR and SHA-256 together. Physical USB, recovery, touchscreen updates and Matter commissioning still need hardware checks.
- **Setup** can retry or cancel a backup and restore a verified Logitech settings export to the same Hub. Keep the original TAR and SHA-256 files together. Older exports without a unit tag cannot be selected automatically.
- **Companion** adds Matter bridge installation, Apple Home and Google Home pairing guidance, a full plugin library and READYWARE JSON import.
- **Sign-in** is separate for each app. Both support one-time access if Linux Secret Service is unavailable.

> [!WARNING]
> This hardware testing preview bundles the verified **4.0.2** runtime. Leave Hubs already running **4.0.3** or later on their current firmware. Linux tests used simulated Hubs and USB devices. Physical installation and recovery still need validation. Keep a private backup and test on spare hardware.

**Already running Harmony-NG?** Install standalone **Linux Companion** ([Companion download page](https://www.avivarma.ca/harmony-ng/companion/) · [Release notes](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/SHA256SUMS.txt)):

| CPU | Standalone Companion `.deb` | Standalone Companion `.flatpak` |
| --- | --- | --- |
| Intel or AMD (`x86_64`) | [harmony-ng-companion-amd64.deb](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-companion-amd64.deb) | [Harmony-NG-Companion-x86_64.flatpak](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-x86_64.flatpak) |
| 64-bit Arm (`aarch64`) | [harmony-ng-companion-arm64.deb](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-companion-arm64.deb) | [Harmony-NG-Companion-aarch64.flatpak](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-aarch64.flatpak) |

Open the file in your software installer, then launch **Harmony-NG Companion Preview** and choose a Hub or **Try demo**. These previews are unsigned and update manually.

**Installing Harmony-NG on a Hub or remote?** The following downloads include **Setup and Companion** together. If you installed one of these, you already have Companion. These unsigned bundles target Ubuntu 24.04 on X11 or Wayland and require glibc 2.39 or later and a working Vulkan driver. Check your CPU with `uname -m`.

| CPU | Debian package with launchers and USB rule | Portable archive |
| --- | --- | --- |
| Intel or AMD (`x86_64`) | [amd64.deb](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-desktop-amd64.deb) | [x86_64.tar.gz](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Linux-x86_64.tar.gz) |
| 64-bit Arm (`aarch64`) | [arm64.deb](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-desktop-arm64.deb) | [aarch64.tar.gz](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Linux-aarch64.tar.gz) |

[Linux guide](app/desktop/linux/LINUX.md) · [SHA-256 checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/SHA256SUMS.txt) · [Release notes](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0)

<p align="center">
  <img src=".github/images/linux-setup.png" width="42%" alt="Linux Setup with separate install buttons for a Hub and a touchscreen remote, plus a read-only USB check">
  <img src=".github/images/linux-companion.png" width="54%" alt="Linux Companion in demo mode showing Movie night, its remote and the start and stop commands">
</p>
<p align="center"><em>Linux Setup · Linux Companion in demo mode</em></p>

**Help test USB without changing firmware.** Connect one device by data cable. In Setup, choose **Check USB connection**, select **Hub** or **Touchscreen**, then **Check USB**. Use **Copy report** to share the result in a [Linux USB issue](https://github.com/avias8/harmony-ng/issues/new?template=linux-usb.yml). Reports are public once submitted. Leave out serial numbers, credentials, network addresses, keys and backups.

**First installs are experimental.** Use spare equipment. **Install on a Hub** is for the standard O-R0004 Hub. The Pro 2400 Hub uses Ethernet and is outside this wizard. **Install on a remote** is a separate process for touchscreens. The first conversion changes the remote **before a backup is possible**. Companion and Smart Control handsets pair directly.

## Devices and smart home

- **Apple TV** — The [Apple TV 1.1.0 plugin](https://github.com/avias8/harmony-ng-plugins/releases/tag/apple-tv-v1.1.0) lets your Hub control an Apple TV over the network. The tvOS app above lets you control the Hub from Apple TV. Leave an existing plugin from an unknown source in place to protect its pairing data.
- **Matter** — [Matter bridge 0.3.1](https://github.com/avias8/harmony-matter/releases/tag/v0.3.1) exposes activities to Apple Home and Google Home on compatible Hubs with IPv6. Keep pairing codes private.
- **PS3 Blu-ray remote** — On compatible Hubs, install the PS3 Blu-ray remote plugin from the Hub marketplace, then use **Remotes** to pair the handset. Find other [community plugins](docs/PLUGINS.md) in the Hub marketplace.

<details>
<summary>Already have an infrared Apple TV? See how to keep one device on your remote.</summary>

In iOS build 8, open **Devices → Device plugins → Apple TV**. Reuse a connection or pair with the four-digit PIN. Check the device name and ID before choosing **Combine devices** to preserve the original activities and button assignments. If you have two Apple TVs, you can keep them separate.

<img src=".github/images/iphone-apple-tv.png" width="280" alt="iPhone showing the existing infrared Apple TV and the option to keep a separate network device">

</details>

## 🚀 Quick Start & Installation

Check the [desktop requirements](#desktop-setup) and your recovery options before changing a Hub. Review imported activities before pairing Matter. A Hub installation leaves the handset unchanged. Unified Windows Setup (Build 33) handles supported touchscreen remotes in pure Rust over USB—from stock conversion and partial repair through the Linux 6.18 move and updates—without needing external OpenSSH Client.

<details>
<summary>Hub web console and touchscreen remote screenshots</summary>

<div align="center">
  <table>
    <tr>
      <td width="65%" align="center">
        <b>Hub web console</b><br>
        <i>Local control from a browser</i><br><br>
        <img src="docs/images/webapp_device.png" alt="Harmony Hub Web UI" width="100%">
      </td>
      <td width="35%" align="center">
        <b>Touchscreen remote</b><br>
        <i>Activities on a Harmony Elite</i><br><br>
        <img src="docs/images/elite_remote.png" alt="Harmony Remote Interface" width="220px">
      </td>
    </tr>
  </table>
</div>

</details>

The manual workflow below describes the 4.0.0 source tree on `main`. [Upstream releases](https://github.com/iranl/harmony-ng/releases) have their own version numbers and installation instructions. Use the files and guide for the same release. For upstream support, visit [Discussions](https://github.com/iranl/harmony-ng/discussions) or [Discord](https://discord.gg/jRBYkZa4sG).

**Install**: download the installer app of your system from the [**Releases Page**](https://github.com/iranl/harmony-ng/releases) (`harmony-ng-installer-v<version>-windows-x64.zip`, `-macos-arm64.zip`, `-macos-x64.zip` or `-linux-x64.tar.gz`), unpack it and open the app. It brings its own Python: nothing to install. It is not signed: [how to open it the first time](docs/FIRST_INSTALL_HUB.md#the-installer-app). The command-line tools below do the same and stay the reference.

| Target | Installation Guide | Requirements |
| :--- | :--- | :--- |
| **Harmony Hub** | [**Harmony Hub Installation Guide**](docs/FIRST_INSTALL_HUB.md) | Standard Hub (`046D:C129`) + Micro-USB data cable (or over Wi-Fi when the PC never sees it on USB), or Pro 2400 (supported & tested; PoE/RJ45 Ethernet, rooted over LAN via `tools/root_hub_lan.py`; USB port is power-only), PC (Windows, macOS, or Linux); the command-line tools need Python 3.13 or newer, the installer app brings its own |
| **Harmony Touchscreen Remotes** | [**Harmony Remote Installation Guide**](docs/FIRST_INSTALL_REMOTE.md) | Harmony Elite, 950, Ultimate or Pro 2400 Remote (Skin 116), Micro-USB cable, PC with Python 3.13 or newer *(tested on a Harmony Ultimate, 2013; Ultimate Home, Touch and Pro 2400 supported, untested on physical hardware)* |
| **Harmony Companion & Smart Control** | [**RF Remotes Guide**](docs/REMOTE.md#harmony-companion--smart-control-screenless-remotes) | Harmony Companion or Smart Control remote; pairs directly over 2.4 GHz RF (no USB connection or rooting needed) |
| **Hub web UI** | Open `http://<YOUR_HUB_IP>:8089/` | Firmware 4.0.6 serves Svelte. This fork has retired the Capacitor client. |
| **Web UI** | Pre-installed on Hub at `http://<hub-ip>:8089` | Modern web browser |
| **Ethernet Setup** | [**Ethernet & Network Guide**](docs/ETHERNET_AND_NETWORK_SETUP.md) | OTG Micro-USB Ethernet adapter (Standard Hub). Pro 2400: onboard RJ45/PoE supported on stock kernel and Linux 6.18 (`CONFIG_NET_DSA_TAG_AR9331`) |
| **Plugins & Marketplace** | [**Plugin Architecture & Guide**](docs/PLUGINS.md) | Community plugins (Android TV, Samsung TV, LG webOS, Sony Bravia, Roku ECP, PS5 Wake, Switch 2 Wake, Wake-on-LAN, PS3 Blu-ray remote) via 1-click marketplace |

### 3-Step Hub Setup Workflow

1. **Step 1: Root Hub** (Standard Hub over USB HID, or over LAN when it never shows up on USB; Pro 2400 over LAN):
   Connect a Standard Hub to your PC via Micro-USB and run:
   ```bash
   python tools/root_hub_usb.py --wifi-ssid "YourNetworkName"   # asks for Wi-Fi password
   # Or if already connected to your network:
   python tools/root_hub_usb.py --hub-ip <YOUR_HUB_IP>
   ```
   On a **Harmony Pro 2400** (power-only USB, PoE/RJ45 Ethernet; supported and tested), factory-reset first and root over LAN instead:
   ```bash
   python tools/root_hub_lan.py <YOUR_HUB_IP>
   ```
   A **Standard Hub that never enumerates on USB** can also root over LAN: factory-reset it, join Wi-Fi with the official Harmony app's "Set up a new hub" (quit when it hangs at Logitech login — do not sign in), then run the same `root_hub_lan.py <YOUR_HUB_IP>`. The LAN tool needs an unprovisioned Hub. See the [installation guide](docs/FIRST_INSTALL_HUB.md#step-23-lan-rooting-harmony-pro-2400-or-a-standard-hub-that-will-not-enumerate-on-usb).

   The USB tool (`root_hub_usb.py`) verifies official firmware, saves `/cache` and `/data` as a tar in `backups/`, installs Dropbear SSH with an Ed25519 key, and enables permanent SSH access. The LAN tool (`root_hub_lan.py`) installs Dropbear SSH with an Ed25519 key (session-only on Pro 2400 until `deploy_hub.py` or `install_kernel6.py` runs) and saves a partition backup; SSH runs key-only when a valid key is present, with Hub `unitid` password fallback when no key is set.

2. **Step 2: Transition to Linux 6.18 LTS System**:
   Run the automated kernel 6 installer from your PC:
   ```bash
   python tools/install_kernel6.py <YOUR_HUB_IP>
   ```
   The installer saves the stock flash partitions as images in `backups/<hub>-<date>/` (keep that folder: `rollback_kernel6.py` needs it), stages the compressed SquashFS rootfs, writes the Linux 6.18 LTS kernel, merges the data and cache partitions into one ~10 MB storage partition, restarts into the modern kernel, and deploys Harmony-NG 4.0.0. *(Hubs already running Harmony-NG 3.x also upgrade with this single command).*

3. **Step 3: Access Web Console**:
   Open `http://<YOUR_HUB_IP>:8089` in your browser. Complete setup, pair remotes or Bluetooth devices, and configure activities. Check the release notes for your firmware before updating. The Setup previews above do not enable fork OTA updates. An online update never switches a 3.x Hub to 4: that takes `install_kernel6.py`.

> [!IMPORTANT]
> **Authentication is off after install**: every device on your network is admin on the Hub until you turn it on (web UI, **System** page, **User Accounts & Access Control**). See [API.md, section 11](docs/API.md#11-authentication--security-architecture).

---

## Architecture Overview

```
                      +-----------------------------------+
                      |   Client Application (SPA / App)  |
                      |  - Modern Vite + Vanilla JS + CSS |
                      |  - Android Capacitor Companion    |
                      +-----------------+-----------------+
                                        | HTTP REST & WebSockets
                                        v
+---------------------------------------+---------------------------------------+
|  Harmony Hub (Atheros AR9330 SoC - MIPS32 Linux 6.18 LTS)                     |
|                                                                               |
|  [Base OS & Kernel 6.18]                                                      |
|   ├── Own Device Tree on upstream ar9331.dtsi + Ramoops                       |
|   ├── Own drivers: harmony_cc2544, harmony_i2s, harmony_pimento               |
|   ├── Device Tree EHCI USB 2.0 Host (480 Mbps) + upstream USB Ethernet       |
|   ├── Upstream mac80211 + wpa_supplicant 2.11 (WPA3-SAE & USB Wi-Fi 5)       |
|   ├── SquashFS XZ rootfs + JFFS2 writable overlay (unified 10MB partition)    |
|   └── Kernel futex support (zero CPU spinning in pthread cond_timedwait)      |
|                                                                               |
|  [hub_daemon] (Lean Native C Micro-Daemon & Master select() Loop)             |
|   ├── Non-blocking select() event loop, supervised by init.sh                 |
|   ├── REST JSON API (/api/status, /api/inventory, /api/activities)            |
|   ├── WebSocket Server (/ws - live status & bidirectional button streaming)  |
|   ├── Activity Orchestrator (interlocks, start/stop step queues, delays)      |
|   └── IR Engine (ir_i2s.c / ir_encoder.c, through custom DMA I2S driver)      |
|  [hub_rf]      CC2544 RF daemon on /dev/rfspi (Report 0x12/0x20, 6 slots, ACKs)|
|  [hub_btstack] BTstack Bluetooth HID daemon (HCI_CHANNEL_USER, isolated UART) |
|  [plugins]     Supervised community micro-daemons via non-blocking UNIX socket|
+---------------------------------------+---------------------------------------+
                                        | 2.4GHz RF (CC2544 Mode 1 / Reports 0x12 & 0x20)
                     +------------------+------------------+
                     |                                     |
                     v                                     v
+---------------------------------------+ +---------------------------------------+
|  Harmony Touchscreen Remotes          | |  Harmony Companion & Smart Control    |
|   ├── Framebuffer UI (remote/*.c)     | |   ├── CR2032 coin cell, screenless    |
|   ├── Touch & physical controls       | |   ├── eQuad HID keyboard & consumer   |
|   └── Low-power CC2544 transceiver    | |   └── Direct Hub IR/BT/MQTT dispatch  |
+---------------------------------------+ +---------------------------------------+
```

---

## Subsystem & Feature Comparison (Harmony-NG vs. Stock Logitech Software)

The table below details every major functional component for both the **Harmony Hub** and the **Harmony touchscreen remotes**, comparing Harmony-NG with the original factory software stack:

### Harmony Hub

| Dimension | Stock Logitech Firmware | Harmony-NG Custom Firmware |
| :--- | :--- | :--- |
| **Cloud Dependency** | **100% Mandatory**: Requires Logitech AWS cloud servers for account authentication, provisioning, configuration sync, and unbricking. Bricked once servers go offline. | **No Cloud**: Fully autonomous local operation. No account, no cloud service and no telemetry. The Hub contacts an NTP server and, for updates, plugins and code databases, GitHub. |
| **Kernel & Base OS** | **End-of-Life Linux 2.6.31 (2011)**: Ancient vendor kernel without Device Tree, monolithic Lua 5.1 runtime consuming 12–16 MB RAM and 15–30% CPU, guarded by aggressive watchdog (`/usr/bin/watchdog`). | **Modern Linux 6.18 LTS Kernel**: Custom AR9330 port with an own device tree on the upstream AR9331 description, kernel futexes, SquashFS XZ rootfs + writable overlay, single ~10 MB storage partition, and a daemon supervisor loop in `init.sh`. |
| **Web & App Interface** | **Cloud-Mediated Mobile App**: iOS/Android app routes all initial discovery and setups through remote AWS endpoints. Local WebUI was completely removed in v4.x. | **Integrated Local WebUI & Android App**: Fast SPA served directly from Hub flash (gzip-compressed), with companion Capacitor Android app and live WebSocket streaming. Optional login with user accounts (admin/operator roles) and API tokens. |
| **Networking & Wi-Fi** | **Wi-Fi 2.4 GHz Only (WPA2)**: Restricted to 802.11b/g/n wireless. Micro-USB port locked to device gadget mode (USB serial / HID). No Ethernet support. | **Dual Network (Wi-Fi + Ethernet) & WPA3**: WPA3-Personal (SAE) + WPA2 via upstream mac80211 and `wpa_supplicant 2.11`. Supports optional **USB Wi-Fi 5 (802.11ac / 5 GHz)** adapters (fixed list), with a return to the built-in radio when unplugged. Ethernet over a USB adapter on the Standard Hub (Device Tree EHCI USB host mode). Pro 2400 onboard Ethernet (`eth1`, PoE): supported on stock kernel and Linux 6.18 (`CONFIG_NET_DSA_TAG_AR9331`). Link-state failover and unified static IP handover. See [Ethernet & Network Setup Guide](docs/ETHERNET_AND_NETWORK_SETUP.md). |
| **Ethernet Subsystem** | **Zero / Unsupported**: No Ethernet hardware on standard Hub; Pro 2400 locked to factory network configuration. | **Native In-Tree USB Host & Ethernet**: High-Speed (480 Mbps) USB 2.0 host controller probed natively via Device Tree on Linux 6.18 (retiring legacy `/dev/mem` `register_ehci` hacks). Upstream kernel drivers (Realtek RTL8152/8153, ASIX, CDC-Ethernet), no `eth_fix` needed. |
| **IR Transmission** | **HAL Subsystem**: Closed-source `hal` binary driving proprietary I2S kernel driver, restricted to fixed cloud database code sets. | **Own I2S IR Engine**: Own kernel driver (`harmony_i2s.c`) and userspace engine (`ir_i2s.c` / `ir_encoder.c`). Supports raw Pronto hex, Harmony raw timings, NEC family, Sony, RC5, RC5x, Sharp, Samsung, Toshiba, GoVideo, Roku, Saitek, Cambridge, and Sky 28 Bit keycodes across Port 1, Port 2, or front blaster. Hardware learning receiver with one-shot and continuous capture modes. |
| **Bluetooth Engine** | **BlueZ 4 Stack**: Legacy BlueZ daemon with heavy D-Bus overhead, prone to random disconnections and pairing drops. | **BlueKitchen BTstack**: Exclusive `HCI_CHANNEL_USER` socket access, persistent pairing table, media keys, and automatic reconnect scripts. |
| **RF Remote Engine** | **Proprietary eQuad Protocol**: Managed by `hal_hub` via `/dev/rfspi`. Locked to stock remote pairings and cloud IDs. | **Own CC2544 Driver**: Direct `/dev/rfspi` SPI Report `0x12` & `0x20` framing with ACK tracking, dynamic pairing, instantaneous bidirectional synchronization across **6 RF remote slots** (touchscreen remotes, Companion, Smart Control), with MQTT event mirroring. |
| **Activity Orchestration** | **Rigid Cloud Sequences**: Static power macros compiled in the cloud. Out-of-sync devices require stepping through mobile "Fix It" wizards. | **Stateful C Orchestrator**: `orchestrator.c` builds each switch from the leaving and entering activities, manages device interlocks, step queues, power delays, hold actions, and emits live WebSocket and MQTT progress feeds. |
| **Smart Home & Automation** | **Cloud Skill & Deprecated XMPP**: Local XMPP blocked in firmware v4.15.206. Cloud skills face deprecation. | **Native Bidirectional MQTT**: Built-in MQTT client with Home Assistant MQTT Auto-Discovery (activity `select`, `sensor`, and `button` entities). Full REST & WebSocket API, mDNS discovery (`_harmony-ng._tcp`), and an optional Logitech protocol layer (port 8088 with SSDP). |
| **C Library & Updates** | **uClibc 0.9.30.1**: Shared vendor C library; firmware updates from Logitech servers only. | **Shared C library**: the binaries link the root file system's shared uClibc-ng (1.0.59, Bootlin 2026.08-1 toolchain) instead of each carrying a static copy; BusyBox 1.36.1 in the root file system; Ed25519-signed OTA updates (stable and beta; nightly, pull request and branch builds signed with a development key). |
| **Storage & Recovery** | **Flash Wear & Brick Risk**: Split 5MB `/data` and 5MB `/cache` partitions prone to exhaustion. Unmonitored writes to JFFS2 flash. | **Merged Partition, Optional USB Stick, Recovery**: Single merged ~10 MB storage partition. Runtime logs/PIDs in tmpfs. Optionally the Hub moves its data and cache to a USB stick (see below). Emergency mode (Wi-Fi and SSH only) after more than 5 failed boots, a fallback boot of the 6.18 system, factory reset with the Pair button held 5 s at boot, and the hardware watchdog. |
| **Extensibility & Plugins** | **Zero / Closed**: No plugin or custom driver support. Restricted to stock cloud code sets. | **Plugin System & 1-Click Marketplace**: Supervised community micro-daemons (TV remotes, Roku ECP, PS5 and Switch 2 wake, Wake-on-LAN) and data-only remote input plugins (PS3 Blu-ray remote) run directly on the Hub with zero flash wear (UNIX domain socket IPC) and custom catalog support. See [Plugin Guide](docs/PLUGINS.md). |

### Harmony Touchscreen Remotes

| Dimension | Stock Logitech Firmware | Harmony-NG Custom Firmware |
| :--- | :--- | :--- |
| **GUI & Display Engine** | **Monolithic Lua GUI**: `luadraws` + `luaworks` taking 30+ seconds to boot, heavy memory footprint, closed stock assets. | **Native Framebuffer GUI**: `remote_ui.c` rendering directly to `/dev/fb0` (240x320 16-bit RGB565) in under 2 seconds. Anti-aliased bitmap fonts (built in, or per theme as `.faa` files converted from TTF on the build host) and selectable themes. |
| **Touch & Physical Controls** | **Vendor Input Handlers**: Custom event pipes dependent on stock daemons. | **Direct Linux Input Multiplexing**: Linux `/dev/input/event0` (physical buttons), `/dev/input/event1` (motion sensor) and `/dev/input/event2` (touch digitizer), with hold events sent while a key stays down. |
| **Hub Synchronization** | **Desktop USB Sync Required**: Updating button maps or activities required connecting the remote via USB to a PC running MyHarmony. | **Over-the-Air RF Sync**: Over-the-air synchronization over 2.4 GHz CC2544 RF using Report `0x20` protocol. Screen updates state immediately when an activity starts on WebUI or HA. |
| **Battery Life & Power Management** | **High Drain**: Accelerometer polled continuously at 50 Hz, unconfigurable button backlight draining battery in ~24–48 hours. | **Multi-Tier Power Optimization**: LIS3DH accelerometer on its stock motion interrupt (powered down when tilt wake is off), night-mode button backlight scheduler, and configurable screen timeouts. |
| **Offline Autonomy** | **Hub-Dependent Lockout**: Shows a persistent spinning gear / connection error screen if Hub is out of range or offline. | **Autonomous Cached Operation**: Operates smoothly offline from cached device profiles and button maps, with on-screen diagnostic settings and pairing tools. |

---

## 🌟 Key Architectural Innovations in Harmony-NG 4.0.0

### 1. Custom Modern Kernel (Linux 6.18 LTS)
Harmony-NG 4.0.0 completely replaces the 15-year-old vendor Linux 2.6.31 kernel with a clean, custom port of **Linux 6.18 LTS** tailored for the Atheros AR9330 (MIPS 24Kc big-endian):
- **Own Device Tree**: Board hardware described in `build/kernel6/ar9330_logitech_harmony-hub.dts` on top of the upstream `ar9331.dtsi`, including memory ranges, GPIOs, SPI chip-selects, UARTs, and ramoops persistent panic logging.
- **Own Drivers** (`build/kernel6/drivers`, GPL-2.0, with the stock interfaces):
  - `harmony_cc2544.c`: Dedicated SPI driver for the Texas Instruments CC2544 2.4 GHz RF transceiver, implementing Report `0x12` and Report `0x20` protocol framing with hardware interrupt handling.
  - `harmony_i2s.c`: DMA-driven I2S infrared transmitter and receiver replacing the proprietary vendor `ath_i2s`.
  - `harmony_pimento.c`: Front-panel multi-color LED and pairing button handler.
- **Kernel Patches**: the kernel carries seven own patches (`build/kernel6/patches/`).
- **Flash Repartitioning & SquashFS Overlay**: Merges the legacy split 5MB `/data` and 5MB `/cache` partitions into a unified **~10 MB JFFS2 writable partition**, mounted as an overlay on top of an XZ-compressed SquashFS root filesystem.
- **Kernel Futex Support**: True kernel-level fast userspace mutexes (`futex`), enabling zero-CPU condition waits (`cond_timedwait`) and thread synchronization without busy-polling.

### 2. Modern Wireless Stack, WPA3 & USB Wi-Fi 5
- **Upstream mac80211 & wpa_supplicant 2.11**: Replaces ancient vendor wireless drivers with modern upstream mac80211 cipher acceleration and `nl80211` driver interfaces.
- **WPA3-Personal (SAE) Support**: Connects securely to modern WPA3-Personal networks as well as mixed WPA2/WPA3 networks.
- **USB Wi-Fi 5 Adapter (optional)**: with the switch on (web UI, **Network** page), a supported adapter (MT7610U, MT7612U, RTL8811AU/8812AU/8821AU/8811CU/8821CU/8812BU/8822BU) plugged in at boot becomes the Hub's Wi-Fi, with 5 GHz. The adapter is looked for only at boot. Its drivers and firmware are a package the Hub downloads from its update source by itself when the switch is turned on, and updates keep ([KERNEL_PACKAGES.md](docs/KERNEL_PACKAGES.md)). The USB port then stays in host mode: no Wi-Fi setup over USB and no USB network, and an Ethernet adapter or USB stick needs a USB hub.
- **Fallback Networks**: the Hub keeps a prioritized list of stored networks. If the adapter is unplugged, the Hub goes back to its built-in 2.4 GHz radio within seconds (the Wi-Fi link is down while the drivers swap), on the networks it has stored. With the adapter in, the built-in radio is not loaded.
- **Offline Wi-Fi Setup over USB**: If the Hub is moved to a new network and cannot connect, connect it to a computer over USB, start the Hub there, and set Wi-Fi with `python tools/set_wifi_usb.py --ssid "YourSSID"` (in a release bundle without that tool, v4.0.0 beta-3 and older: `python tools/root_hub_usb.py --skip-fw-check --wifi-only --no-reboot --wifi-ssid "YourSSID"`). Not available with the USB Wi-Fi adapter or USB storage on.

### 3. Native Ethernet & Device Tree USB EHCI
- **Device Tree USB EHCI Host Controller**: In Linux 6.18, USB 2.0 High-Speed (480 Mbps) host mode is probed natively via Device Tree. This completely retires the legacy Linux 2.6.31 runtime `/dev/mem` syscall table patch (`register_ehci`).
- **Upstream USB Ethernet Drivers**: Upstream kernel drivers (Realtek RTL8152/8153, ASIX AX88772/AX88179, CDC-Ethernet), no `eth_fix` needed (see the [Ethernet guide](docs/ETHERNET_AND_NETWORK_SETUP.md) for which adapters are tested on Linux 6.18). This retires the legacy `eth_fix` ioctl tool and eliminates all out-of-tree binary `.ko` modules.
- **Hardware Link Failover**: When Ethernet is plugged in, default routes and subnet traffic switch immediately to the wired link (`eth2` on Standard Hub; `eth1` on Pro 2400). If unplugged, the network subsystem seamlessly falls back to Wi-Fi (`ath0`).
- **Unified Static IP Handover**: With static IP configuration, Ethernet and Wi-Fi share the identical IP address. Immediate Gratuitous ARP announcement (`arping -U -A`) ensures zero dropped TCP sessions or Home Assistant disconnections during cable pull.

### 4. Shared C Library
- **Shared uClibc-ng**: the binaries link the root file system's shared uClibc-ng 1.0.59 (Bootlin 2026.08-1 toolchain, 64-bit `time_t`) instead of each carrying a static copy, saving flash and RAM. See [Building from Source](#building-from-source) for the toolchain details.
- **BusyBox 1.36.1** in the root file system (`/bin/busybox`, applet list pruned; `/cache/bin/busybox` links to it).

### 5. Multi-Remote Management (6 RF Slots)
- Up to **6 RF remote slots**:
  - Touchscreen remotes (Elite, 950, Pro 2400, Ultimate family)
  - Screenless RF remotes (Companion, Smart Control)
- Plus one Bluetooth BLE remote (e.g. Homatics B25), with its own map (`bt_remote_map.json`).
- Independent per-slot configuration maps (`/data/harmony/remote_slot<N>_map.json`), one-click mapping duplication, and dedicated per-slot MQTT button event topics.

### 6. Data on a USB Stick (optional)
- From the web UI the Hub can move its data and cache to a USB stick (OTG cable). **The stick is erased and formatted (ext4).** The flash then takes almost no writes.
- The USB storage drivers (with `mke2fs`) are a package the Hub downloads from its update source by itself at the set-up ([KERNEL_PACKAGES.md](docs/KERNEL_PACKAGES.md)); updates keep it.
- The stick must stay plugged in: without it the Hub starts in rescue mode. While it is in use the USB port is a host: no Wi-Fi setup over USB, and a USB Ethernet adapter needs a USB hub.
- Turning it off goes back to the flash as it was at the set-up: what changed on the stick since is not on it.

### 7. Memory on 32 MB and 64 MB Hubs
- The 6.18 system works on both 32 MB and 64 MB hubs. Both start a zram swap as a safety margin for peaks; its state shows in the web UI.

---

## 🔌 Local Control & Extensibility (Plugins & Smart Home)

Stock Logitech firmware relied heavily on remote AWS cloud servers to execute IP control and third-party smart home integrations. With the cloud servers shutting down, stock hubs lose this capability entirely.

Harmony-NG restores the core of the stock functions locally and adds plugins, MQTT and an API, without cloud intermediaries:

1. **Lightweight Native C/POSIX Plugins**:
   - Harmony-NG includes an integrated **Plugin Architecture & 1-Click Community Marketplace**.
   - Community-developed micro-daemons run directly on the Hub (communicating over non-blocking UNIX domain sockets) to provide direct, low-latency control of popular IP and Bluetooth devices such as:
     - **Android TV / Google TV**: IP remote protocol.
     - **Samsung TV, LG webOS, Sony Bravia**: TV control over the local network.
     - **Roku ECP**: keypresses over ECP (the address is entered).
     - **PlayStation 5 Wake**: wake over Bluetooth, also from power-off.
     - **Switch 2 Wake**: wake from sleep over Bluetooth LE.
     - **Wake-on-LAN**.
   - Sockets and runtime logs reside in RAM tmpfs with zero internal flash wear. See [Plugin Architecture & Guide](docs/PLUGINS.md) and the [harmony-ng-plugins repository](https://github.com/iranl/harmony-ng-plugins).

2. **Bidirectional Home Assistant & MQTT Bridge**:
   - Built-in MQTT bridge with **Home Assistant MQTT Auto-Discovery**.
   - Home Assistant acts on the Hub's key events and MQTT-type device pulses to control devices it knows (Philips Hue, Sonos, smart lights, AV receivers).
   - Hub publishes real-time activity state changes, remote battery status, and button press events, and accepts activity select and remote control commands from Home Assistant.

3. **Local Operation & Privacy**:
   - All REST, WebSocket, MQTT, and IR/RF/Bluetooth commands execute entirely on your local network.
   - No account, no cloud service and no telemetry. The Hub contacts an NTP server and, for updates, plugins and code databases, GitHub (the web UI also uses jsDelivr).

### Not There Yet
Compared to the stock firmware, these are still open (see [`docs/ROADMAP.md`](docs/ROADMAP.md)): long press and gestures on the touch remotes, device screens and favourite channels on the remote, Home Assistant devices on the remote and the Elite's home keys, and an iOS app.

---

## Supported Remote Hardware

Harmony-NG supports all major Logitech Harmony physical remotes:

1. **Harmony touchscreen remotes: Elite 950, Pro 2400, Ultimate family (Handheld Remotes with Screen)**:
   - Full native framebuffer UI (`remote_ui.c`) at 240x320 RGB565.
   - Dynamic touch digitizer & physical button mapping.
   - Instant bidirectional RF state sync (time, activities, settings, device browser) over CC2544 Report `0x12`/`0x20`.
   - Two-tier hardware power management (Light and Deep standby with motion wake).
   - Remote settings backup to Hub and over-the-air (OTA) firmware updating.
   - *Harmony Ultimate, Ultimate Home and Harmony Touch share this architecture and are supported by the same binaries (tested on a Harmony Ultimate, 2013).*

   <div align="center">
     <table>
       <tr>
         <td align="center"><b>Activities</b><br><br><img src="docs/images/remote_activities.png" alt="Activities Screen" width="160px"></td>
         <td align="center"><b>Devices</b><br><br><img src="docs/images/remote_devices.png" alt="Devices Screen" width="160px"></td>
         <td align="center"><b>Commands</b><br><br><img src="docs/images/remote_commands.png" alt="Commands Screen" width="160px"></td>
         <td align="center"><b>Settings</b><br><br><img src="docs/images/remote_settings.png" alt="Settings Screen" width="160px"></td>
       </tr>
       <tr>
         <td align="center"><b>Number pad</b><br><br><img src="docs/images/remote_numpad.png" alt="Number Pad Screen" width="160px"></td>
         <td align="center"><b>Favorites</b><br><br><img src="docs/images/remote_favorites.png" alt="Favorites Screen" width="160px"></td>
       </tr>
     </table>
   </div>

2. **Harmony Companion & Harmony Smart Control (Screenless Remotes)**:
   - **Native zero-rooting RF support**: Communicate directly with the Hub via CC2544 2.4 GHz eQuad protocol. No USB connection, rooting, or custom firmware installation required on the remote.
   - Simply put the remote in pairing mode to register it to one of the Hub's 6 remote slots.
   - Real-time decoding of eQuad HID Keyboard (Sub-ID `0x01`) and Consumer Control (Sub-ID `0x03`) frames directly in `hub_rf`.
   - Dispatches mapped IR commands, Bluetooth HID keys, activity switches, and MQTT button events instantly with zero lag.
   - Full per-activity physical button mapping in the Web UI with custom visual skins (including home automation buttons for Companion).
   - Independent per-slot configuration (`/data/harmony/remote_slot<N>_map.json`, N = 1 to 6), one-click mapping copy between slots, and slot-specific MQTT event topics.

3. **Physical Bluetooth BLE Remotes (e.g. Homatics B25)**:
   - Fully supported via the Hub Bluetooth stack with per-activity button mapping in the Web UI.
   - *Note: When a sleeping BLE remote is pressed, the first button press wakes the remote (showing a red light on the B25) and will drop; the second button press will register once the BLE remote finishes reconnecting to the Harmony Hub.*

---

## Repository Structure

```text
.
├── app/ui/                 # Svelte 5 web UI served at / from Hub firmware 4.0.6
├── frontend/               # Second web UI (frozen, see ROADMAP phase 5)
├── build/                  # Cross-compilation toolchains, build, and deploy scripts
│   ├── kernel6/            # Linux 6.18 LTS port: Device Tree, drivers, config, scripts
│   │   ├── ar9330_logitech_harmony-hub.dts # Hub Device Tree source
│   │   ├── drivers/        # Own drivers (harmony_cc2544, harmony_i2s, harmony_pimento)
│   │   ├── harmony_hub.config # Linux 6.18 kernel configuration
│   │   ├── init.c          # The kernel image's /init: mounts the root file system, starts rc.sh
│   │   └── rc.sh           # Linux 6.18 PID 1 init and fallback shell script
│   ├── build_kernel6.sh    # Kernel 6.18 MIPS cross-compilation builder
│   ├── build_rootfs6.sh    # SquashFS XZ root filesystem builder
│   ├── build_btstack.sh    # MIPS32 BTstack cross-compilation script
│   ├── build_webui.py      # Frontend Vite builder and gzip compressor
│   ├── compile_all.sh      # Master build script for Hub and remote binaries
│   └── deploy_hub.py       # Hub deployment script (cross-platform Python)
├── CONTRIBUTING.md         # Rules for issues and pull requests
├── docs/                   # Technical documentation
│   ├── API.md              # Complete REST & WebSocket API specification
│   ├── PLUGINS.md          # Plugin architecture, marketplace, and developer guide
│   ├── BLUETOOTH_HID_CODES.md # Bluetooth HID keycodes and mappings
│   ├── REMOTE.md           # Remote hardware, RF protocol, and display specs
│   ├── REMOTE_BATTERY_OPTIMIZATION.md # Power management & battery life guide
│   ├── DESKTOP_SETUP_GUIDE.md # Visual end-to-end Hub installation walkthrough (with screenshots)
│   ├── FIRST_INSTALL_HUB.md # First-time installation and rooting guide for Hub
│   ├── FIRST_INSTALL_REMOTE.md # First-time installation and setup guide for the remote
│   ├── HARMONY_RF_PROTOCOL.md # Reverse-engineered CC2544 2.4GHz RF protocol
│   ├── HOME_ASSISTANT.md   # Home Assistant: API, MQTT, MQTT discovery, Logitech protocol
│   ├── HUBITAT.md          # Hubitat: the community Harmony driver over the Logitech protocol
│   ├── ETHERNET_AND_NETWORK_SETUP.md # Hub Ethernet and network configuration guide
│   ├── RNDIS_AND_NETWORK_SETUP.md # USB network (RNDIS) driver and setup guide
│   ├── openapi.yaml        # OpenAPI 3.1 description of the HTTP API
│   ├── index.html          # Swagger UI page for openapi.yaml (GitHub Pages)
│   ├── OFFLINE_UNBRICK_AND_ROOT_GUIDE.md # Hub recovery: emergency boot, factory reset, serial console
│   ├── ROADMAP.md          # What is done and what is open
│   ├── DEV_BUILDS.md       # Development builds over OTA (nightly, pull requests, branches)
│   ├── UI_DESIGN.md        # Design draft of the new app (web, Android, iOS, desktop; not implemented)
│   ├── UI_INVENTORY.md     # Legacy web UI inventory: the parity checklist for roadmap phase 5
│   ├── PARITY_REPORT.md    # New app parity audit: proof per inventory row, gaps, what needs hardware
│   └── TRANSLATIONS.md     # Web UI languages: keys, checks, machine translations to check
├── drivers/windows/rndis/  # Windows RNDIS driver package for the remote's USB network
├── remote/                 # Remote userspace binaries and deployment tools
│   ├── bootstrap_serial.py # Hardware serial bootstrap
│   ├── deploy_remote.py    # Remote deployment script (cross-platform Python)
│   ├── setup_remote.py     # Multi-step remote provisioning tool
│   └── rcS.local           # Remote boot script (starts USB Ethernet and SSH)
├── scripts/                # Version bump, release notes, OTA publishing, CA bundle update
├── tests/                  # Host test suite (tests/run_mock_suite.sh)
├── payload/
│   ├── bin/                # Target MIPS executables for Hub
│   ├── scripts/            # Hub startup (init.sh), network manager
│   └── source/             # Clean-room native C source code
│       ├── hub_daemon.c    # Hub micro-daemon and master select() loop
│       ├── config_store.c  # Atomic JSON device/activity configuration store
│       ├── http_server.c   # Lightweight REST JSON API server
│       ├── ws_server.c     # RFC 6455 WebSocket server
│       ├── state_watch.c   # Pushes Bluetooth, remote and config changes to web UIs
│       ├── ir_i2s.c        # IR transmitter and receiver on DMA I2S driver (/dev/i2s)
│       ├── ir_encoder.c    # IR keycode encoders: special cases + table of all archive protocols
│       ├── rf_main.c       # hub_rf: CC2544 RF protocol engine (with rf_*.c)
│       ├── hub_btstack/    # BTstack Bluetooth HID daemon integration
│       ├── remote/         # Remote framebuffer GUI & input application (remote_ui)
│       └── hub_util.c      # Multicall utility (sntp, ota-verify, ota-channel, usbwifi, flash-image)
└── tools/
    ├── backup_hub.py       # Golden and rolling tar backups of the Hub's configuration over SSH
    ├── factory_reset.py    # Revert to stock: runs the device's factory_reset.sh
    ├── harmony_firmware.py # SUS firmware check, download, flasher & icon extractor
    ├── harmony_hid.py      # USB HID client for Hub and touchscreen remotes
    ├── hub_discovery.py    # Finds the Hubs on the network: Harmony-NG (mDNS), stock (SSDP)
    ├── install_hub.py      # One-command install: root, stock backup, Linux 6.18, deploy, check
    ├── install_kernel6.py  # Automated transition to Linux 6.18 LTS system
    ├── rollback_kernel6.py # Rollback tool from Linux 6.18 LTS back to stock firmware
    ├── migrate_hub_configs.py # Migrate stock configurations to current devices/activities
    ├── ota_sign.c          # Ed25519 key and signature tool for OTA manifests
    ├── remote_render/      # Draws remote screens on a PC with firmware code (PNG)
    ├── remote_simulator/   # Runs the remote firmware's screens on a PC, in a browser or over MCP
    ├── restore_stock.py    # All-in-one stock restore and configuration recovery tool
    ├── rf_debug/           # rf_query and rf_sniff: CC2544 radio debug tools
    ├── root_hub_usb.py     # USB HID root unlock tool with auto stock backup (.tar)
    ├── set_wifi_usb.py     # Read or set Hub Wi-Fi over USB when it is on no network
    ├── setup_remote_driver.ps1 # Windows: RNDIS driver and static IP for remote USB network
    ├── ssh_hostkeys.py     # SSH host key policy shared by host tools (--reset-host-key)
    ├── unbrick_recovery/   # Tools to get Dropbear back onto Hub without SSH
    └── usb_state.py        # USB device state, Windows driver and IP checks
```

---

## Building from Source

Building requires Linux (or WSL2) and the Bootlin toolchains below, extracted into `build/toolchains/`. The build scripts take only the folder of the version they are set to (`TOOLCHAIN_VER`, default `2026.08-1`; `2017.05` extracts to the unversioned `mips32--uclibc--stable`) and stop when it is missing: no other folder and no glibc compiler is used instead. CI and the release use exactly these files and check them:

| Toolchain | URL | SHA-256 |
|---|---|---|
| Hub, MIPS32 big-endian | `https://toolchains.bootlin.com/downloads/releases/toolchains/mips32/tarballs/mips32--uclibc--stable-2026.08-1.tar.xz` | `bc4529aec62251d2dc59215944354b571dd8a66c4cfb17a552663f50a6d9e290` |
| Remote, ARMv5 EABI | `https://toolchains.bootlin.com/downloads/releases/toolchains/armv5-eabi/tarballs/armv5-eabi--uclibc--stable-2026.08-1.tar.xz` | `2e78440c4b37a9c84d6165f12fd2525e72bf88c32445e1c3400d1e01384c92ce` |
| Rescue `hub_util` (stock 2.6.31 Hubs), MIPS32 | `https://toolchains.bootlin.com/downloads/releases/toolchains/mips32/tarballs/mips32--uclibc--stable-2017.05-toolchains-1-1.tar.bz2` | `a75aeb0f82eaeaf1989a7dfdf80219486b5ed1470c29c6f253fbcf824922c29f` |

Both are Bootlin 2026.08-1 with gcc 15.3.0, Linux 5.10.269 headers, and uClibc-ng 1.0.59 (with 64-bit `time_t`). Hub binaries link dynamically against the Linux 6.18 rootfs's shared `uClibc-ng 1.0.59`, and so do the remote's root file system (BusyBox, dropbear: `LINK=shared build/build_busybox.sh arm`, `build/build_minimal_dropbear.sh arm`, then `build/build_rootfs6_remote.sh`) and the shared-library `remote_ui` of the RF update; the static `remote_ui` stays for remotes without that library (with `hub_util` linked statically so pre-reboot OTA works on older `1.0.24` rootfs images). For static tools targeting stock Linux 2.6.31 Hubs (`TOOLCHAIN_VER=2017.05`), the legacy Bootlin 2017.05 MIPS toolchain of the table is used. `build/compile_all.sh` writes the platform of what it built (`build/output/platform`, `v4-time64` for uClibc-ng 1.0.59) from the toolchain's C library; the publish scripts put it in the signed manifest, where every Hub of the other platform refuses it. The binaries kept in the repository (SSH servers) are listed in `tools/bin/README.md`.

The Linux 6.18 kernel and root file system also need on the build host: `mips-linux-gnu-gcc` (gcc-mips-linux-gnu), flex, bison, bc, xz, `mkimage` (u-boot-tools), `mksquashfs` (squashfs-tools) and `depmod` (kmod; `HOST_DEPMOD=` names one that is not at `/sbin/depmod`), plus the kernel tarball at `~/kbuild6/linux-6.18.65.tar.xz` (or `KERNEL_TARBALL=`), which `build_kernel6.sh` does not download. Build in this order (the one of `build/ci_build_all.sh`):

```bash
# 1. Remote binaries (ARM): remote_ui, remote_sync, the themes and remote_ui.ota.gz, plus the
#    shared-library builds (remote/bin/shared) and remote_ui-shared.ota.gz, which the Hub sends to
#    remotes whose Linux 6.18 root file system has the C library
./build/compile_all.sh remote

# 2. Hub binaries (MIPS32 big-endian): hub_util, hub_daemon, hub_fetch, hub_rf and hub_btstack.
#    "hub" instead of "all" leaves out hub_btstack, and the deploy then installs no Bluetooth daemon.
#    hub_btstack fetches the pinned BTstack commit with git (network needed once).
./build/compile_all.sh all

# 3. The static hub_util that tools/install_kernel6.py needs (it runs on the stock 2.6.31 kernel
#    too: the 2017.05 toolchain, 32-bit time)
LINK=static TOOLCHAIN_VER=2017.05 ./build/compile_all.sh util

# 4. The parts of the root file system, then the kernel and the root file system images
./build/build_busybox.sh mips && ./build/build_minimal_dropbear.sh && bash build/build_wpa_supplicant.sh
bash build/build_bluez_tools.sh && bash build/build_e2fsprogs.sh
bash build/build_kernel6.sh && bash build/build_rootfs6.sh

# 5. Package the Svelte web UI at /, including remote preview when emcc is installed.
#    npm ci installs missing packages. Use Node ^22.22.2, ^24.15.0 or >=26.
python3 build/build_webui.py
```

The host tools (`build/deploy_hub.py`, `remote/setup_remote.py`, `remote/deploy_remote.py` and the Python tools in `tools/`) need Python 3.13 or newer and stop with a message on an older one.

Deploy to Hub over SSH:
```bash
python build/deploy_hub.py <HUB_IP>
```
Options: `--webui-only`, `--reboot` (default is a hot restart), `--dry-run` / `-n` (reports what would change), `--no-backup`, `--stage-remote-ota`, `--dev-btstack` (installs `build/output/hub_btstack_dev`, the Bluetooth daemon with BTstack info logs; from a git checkout only), `--key <private key>`, `--user` and `--skip-kernel-check`.

`deploy_hub.py` does not deploy to a Hub on the stock kernel: it offers to run `tools/install_kernel6.py` first. It compares the Hub's kernel and root file system with the local images (`--skip-kernel-check` skips that).

### Running the tests

```bash
python -m pip install pyyaml aioharmony==1.0.8
bash tests/run_mock_suite.sh  # firmware tests
./tests/run_host_tools.sh     # host tools tests
```

CI runs both test suites on Python 3.13 against mock hardware; neither needs a Hub or a remote.

The web UIs come in six languages; see [`docs/TRANSLATIONS.md`](docs/TRANSLATIONS.md) for how texts are translated and how to check them.

---

## Extracting Official Remote UI Icons

The official Logitech Elite remote firmware contains about 1,350 official UI icons (activity icons, command glyphs, power toggles, device branding). You can extract all stock icons directly from the official firmware bundle (`.hfw2` SquashFS filesystem) without needing a remote connected over USB or transferring files over SSH.

### Automated Extraction During Hub Deployment
When running `python build/deploy_hub.py <HUB_IP>`, the installer checks for `build/icons.tar.gz`. If missing, it automatically prompts to download official Elite firmware (`remote_111_4.15.330.hfw2`), extract the icons, package them into `build/icons.tar.gz`, and stage them to `/cache/icons.tar.gz` on the Hub.

### Standalone Extraction Using Python
You can also extract icons or build the WebUI archive manually at any time on any platform (Windows, macOS, Linux). 7-Zip must be installed (`7z` or `7zz` on the PATH: 7-Zip on Windows, p7zip on Linux, `brew install sevenzip` on macOS); the tool stops with an error without it:

```bash
# Extract all official icons and build the Hub WebUI archive:
python tools/harmony_firmware.py extract-icons --archive build/icons.tar.gz

# Or extract raw PNG icons into a directory of your choice:
python tools/harmony_firmware.py extract-icons --out-dir data/remote_icons/extracted

# Use a firmware bundle you already have instead of downloading one:
python tools/harmony_firmware.py extract-icons --firmware path/to/remote.hfw2 --archive build/icons.tar.gz
```
Without `--firmware` the tool uses the newest remote `.hfw2` bundle in `firmware/` and downloads one only when there is none.

---

## Backup & Restoration Safety (No Gzip)

All Hub configuration backups and stock configuration restores (`tools/root_hub_usb.py`, `tools/restore_stock.py`, `tools/backup_hub.py`) use **plain uncompressed tar archives** (`.tar`, not `.tar.gz`).

The switch to Linux 6.18 (`tools/install_kernel6.py`) saves the flash partitions as raw images in `backups/<hub>-<date>/` (`kernel.bin`, `kernel2.bin`, `root.bin`, `mfg.bin`, `data.bin`, `cache.bin`). Keep that folder: `rollback_kernel6.py` needs it, and it is the only way back to stock.

- **Why no gzip?** Embedded MIPS BusyBox has limited RAM and flash bandwidth. Streaming uncompressed tar avoids CPU exhaustion, reduces write cycles, and prevents out-of-memory kernel panics during recovery.
- **Stock Backup Location**: `backups/stock_hub_backup_<timestamp>.tar` (and `backups/stock_hub_backup_latest.tar`).
- **Restoration**: `python tools/restore_stock.py` restores `/cache` and `/data` cleanly and reboots into configured stock firmware. To roll back a Linux 6.18 Hub to stock, use `python tools/rollback_kernel6.py <YOUR_HUB_IP> backups/<hub>-<date>`.

---

## API Documentation & OpenAPI Specification

Harmony-NG exposes an extensive local REST and WebSocket API running on port `8089`.

- **Interactive Swagger UI (GitHub Pages)**: [https://iranl.github.io/harmony-ng/](https://iranl.github.io/harmony-ng/)
  - Features real-time **"Try it out"** testing against your local Harmony Hub (e.g. `http://<hub-ip>:8089` or `http://harmony-ng-<hub_id>.local:8089`).
- **OpenAPI 3.1 Spec**: [`docs/openapi.yaml`](docs/openapi.yaml)
- **HTTP & WebSocket API Specification**: [`docs/API.md`](docs/API.md)
- **Home Assistant Integration Guide**: [`docs/HOME_ASSISTANT.md`](docs/HOME_ASSISTANT.md)
- **Hubitat Guide**: [`docs/HUBITAT.md`](docs/HUBITAT.md)
- **Development builds over OTA (nightly, pull requests, branches)**: [`docs/DEV_BUILDS.md`](docs/DEV_BUILDS.md)
- **Plugin Architecture & Developer Guide**: [`docs/PLUGINS.md`](docs/PLUGINS.md)
- **Ethernet & Network Setup Guide**: [`docs/ETHERNET_AND_NETWORK_SETUP.md`](docs/ETHERNET_AND_NETWORK_SETUP.md)
- **Hub logs and log levels (set from the web UI or `POST /system`)**: [`docs/API.md`, section 1.7](docs/API.md#17-hub-logs)

---

## Contributing

Issues and pull requests are welcome. Read [`CONTRIBUTING.md`](CONTRIBUTING.md) before you open a pull request.

---

## License & Legal Information

This project is licensed under the **MIT License**. See [`LICENSE`](LICENSE) for complete terms.

### Attribution & Acknowledgments
This project was originally inspired by and based on the foundational research and repository created by [Ripthulhu](https://github.com/Ripthulhu) (`harmony-hub-control` and `harmony-hub-root`). We express our sincere gratitude and credit to **Ripthulhu** for the original idea, pioneering hardware investigations, and proof-of-concept groundwork before this complete architectural reimplementation and expanded feature suite was undertaken.

### Third-Party Components
- **BlueKitchen BTstack**: Dual-licensed; free for non-commercial open-source use.
- **cJSON**: MIT License (Dave Gamble and contributors).
- **stb libraries**: MIT / Public Domain (Sean Barrett).
- **Dropbear**: MIT/X11-style license (Matt Johnston).
- **BearSSL**: MIT License (Thomas Pornin).
- **uClibc-ng**: LGPL-2.1.
- **wpa_supplicant**: BSD license (Jouni Malinen and contributors), built with wolfSSL (GPL-2.0) and OpenWrt's libnl-tiny (LGPL-2.1).
- **wireless-regdb**: ISC license (the regulatory database in the root file system).
- **linux-firmware**: the USB Wi-Fi adapters' firmware files, each under its own redistribution licence (see the `WHENCE` file of linux-firmware).
- **GPL-2.0 parts in the release**: the Linux kernel and the three own drivers (`build/kernel6/drivers`), BusyBox, the BlueZ tools and `mke2fs` (e2fsprogs). Where their sources are: [`build/vendor/README.md`](build/vendor/README.md) and the build scripts in `build/`.

### Trademark Disclaimer
Logitech, Harmony, and associated trademarks are the property of Logitech Europe S.A.
This project is an independent community development effort to keep working hardware out of landfills and is not affiliated with, endorsed by, or sponsored by Logitech.
