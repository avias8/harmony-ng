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
| Windows x64 | [0.63.0 Build 35 (Unified) · ZIP](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-windows-x64-unsigned.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-windows-x64-unsigned.zip.sha256) | [0.63.0 · ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-windows-x64.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-windows-x64.zip.sha256) |
| Mac · Apple silicon (`arm64`) & Intel (`x86_64`) | [0.63.0 Build 35 Unified · `arm64` (unnotarized)](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-macOS-arm64-unnotarized.zip) · [`x86_64` (unnotarized)](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-macOS-x86_64-unnotarized.zip) · [build 18 · Universal (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/SHA256SUMS.txt) | [0.63.0 GPUI · Universal (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-0.63.0-macOS-universal.zip) · [0.63.0 SwiftUI Universal ZIP (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-Native-0.63.0-macOS-universal.zip) · [1.0 SwiftUI · `arm64` DMG (notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-Companion-1.0-arm64.dmg) |
| Pebble | — | [Remote 1.0.0](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-1.0.0.pbw) · [Installation guide](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Pebble-Install.md) |
| Linux · 0.63.0 Build 35 · Intel/AMD (`x86_64`) and ARM64 (`aarch64`) | [Build 35 Unified (`x86_64` `.deb`)](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/harmony-ng-desktop-build35-amd64.deb) · [ARM64 `.deb`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/harmony-ng-desktop-build35-arm64.deb) · [`x86_64` `.tar.gz`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Linux-build35-x86_64.tar.gz) · [ARM64 `.tar.gz`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Linux-build35-aarch64.tar.gz) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/SHA256SUMS.txt) | **x86-64**: [`.deb`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-companion-amd64.deb) · [`.flatpak`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-x86_64.flatpak) \| **ARM64**: [`.deb`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/harmony-ng-companion-arm64.deb) · [`.flatpak`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Companion-aarch64.flatpak) |
| Android / Meta Quest 3 | [Setup + Companion ARM64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-0.60.0-Android-test-arm64-v8a.apk) · [x86_64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-0.60.0-Android-test-x86_64.apk) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Android-Suite-SHA256SUMS.txt) | [Companion ARM64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-arm64-v8a.apk) · [x86_64 APK](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-x86_64.apk) · [Checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Android-Companion-SHA256SUMS.txt) · [Notes](app/gpui-android/SUITE.md) |
| iPhone and iPad | — | [TestFlight · build 19](https://testflight.apple.com/join/mATMudD7) · [Build 8 · unsigned IPA](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-iOS-1.0.0-8.ipa) · [0.60 Mobile source](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Apple-Mobile-0.60.0-source.zip) · [AltStore](#installing-apple-previews) |
| Apple Watch · watchOS 10+ | — | [Included in TestFlight · build 19](https://testflight.apple.com/join/mATMudD7) · [Watch guide and screenshots](app/watchos/README.md) |
| Apple TV · tvOS 17+ | — | [TestFlight · build 6](https://testflight.apple.com/join/mATMudD7) · [Beta availability and setup](APPLE-INSTALL.md#testflight) |

**Android testers** can run the GPUI panel on a Quest 3 or a compatible Android device. These locally signed test APKs include the [4.0.3 test runtime](app/gpui-android/firmware/README.md). Physical Hub boot, installation and recovery remain unverified. The [original sample-only APKs](app/gpui-android/README.md) remain available separately.

**Harmony-NG Setup 0.63.0 Build 35** ([`desktop-setup-0.63.0-build35`](https://github.com/avias8/harmony-ng/releases/tag/desktop-setup-0.63.0-build35)) is the unified cross-platform Setup release for **Windows x64**, **Linux (`x86_64` & `ARM64`)**, and **macOS (`arm64` & `x86_64`, unnotarized CI preview)**. It supersedes Build 33, Build 32, Build 29, and Build 18 on Windows and Linux (the Apple Developer ID notarized macOS Build 18 Universal download remains available alongside Build 35). Build 35 fixes Windows double-counting of stock touchscreen remotes plugged in over USB (`046D:C12B` / `046D:C132` no longer trigger "More than one found / Result: multiple"), automatically resolves SSH host trust across `harmony_ng_known_hosts` ↔ `known_hosts` and same-`/24` private IPv4 relocations without modifying user files, reports clear LAN SSH probe errors, and keeps all Build 33 features (factory Logitech Hub first install, previously rooted Hub resume, Pro 2400 Linux 6.18 resume, post-reboot DHCP IP rediscovery, direct USB and LAN updates, live signed stable-version checks, [Matter pairing](docs/PLUGIN_LIBRARY.md#pairing-help-matter) across all four home platforms, and unified touchscreen remote flows).

Read the [Setup requirements and USB warnings](#desktop-setup) and [end-to-end walkthrough](docs/DESKTOP_SETUP_GUIDE.md) before installing. Setup **0.63.0 Build 35** (unified Windows, Linux, and macOS unnotarized preview) and Mac Setup **0.63.0 build 18** (universal, Developer ID signed and **notarized by Apple**) are pure-Rust end-to-end builds supporting stock Logitech Hubs over USB or LAN/Ethernet (detection, optional stock firmware updates, 2.4 GHz Wi-Fi setup, automatic USB SSH enablement, verified `/cache` & `/data` backup with checkpoint pause, Linux 6.18 switch, and Harmony-NG deployment), plus upgrades and management for existing Harmony-NG Hubs. Both Mac Companion 0.63.0 builds are universal, Developer ID signed and notarized by Apple. These first-install builds install Hub firmware 4.0.5. Use Setup Build 35 or the Hub web page to update to **[4.1.2](https://github.com/avias8/harmony-ng/releases/tag/hub-v4.1.2)** ([step 7](docs/DESKTOP_SETUP_GUIDE.md#7-update-the-hub)). A **Harmony Pro 2400** Hub (or a Hub whose USB won't enumerate) can be installed over Ethernet/LAN from inside Setup ([guide](docs/FIRST_INSTALL_HUB.md#harmony-pro-2400-ethernet)).

[Upstream convergence tracker](#upstream-convergence-tracker-iranlharmony-ngmain) · [Fork to-do](to-do.md)

<p align="center">
  <img src=".github/images/iphone-activities.png" width="18%" alt="iPhone activity grid with Watch Apple TV active">
  <img src=".github/images/mac-companion.png" width="58%" alt="Mac Companion with the Apple TV remote, devices and startup sequence">
  <img src=".github/images/iphone-remotes.png" width="18%" alt="iPhone highlighting Play on a paired PS3 Blu-ray remote">
</p>
<p align="center"><em>iPhone activities · Mac Companion · Live button feedback on iPhone</em></p>

This independent, open-source fork builds on [Harmony-NG by iranl and contributors](https://github.com/iranl/harmony-ng). It works with Harmony Companion, Smart Control and [touchscreen remotes](#supported-remote-hardware). The screenshots use sample data.

## Upstream Convergence Tracker (`iranl/harmony-ng:main`)

> [!NOTE]
> **Snapshot · 18 December 2026**
>
> - Fork `main` ([`9ca721d9`](https://github.com/avias8/harmony-ng/commit/9ca721d9)) includes [`iranl/harmony-ng` through `174bc3bb`](https://github.com/iranl/harmony-ng/commit/174bc3bb). Upstream `main` is 27 commits further on ([`d5cfac1f`](https://github.com/iranl/harmony-ng/commit/d5cfac1f), [roadmap](https://github.com/iranl/harmony-ng/blob/main/docs/ROADMAP.md) 0.115). [Compare the branches](https://github.com/iranl/harmony-ng/compare/main...avias8:main).
> - Fork Hubs run firmware **4.1.2** (Linux 6.18, `v4-time64`). Upstream's newest release is **v4.0.0**, a pre-release on its beta feed only.
> - **34** of our upstream pull requests are merged, **8** are open and 13 were closed without merging (#565–#569, #571–#576, #600 and #698: moved to org repositories or superseded). [All our upstream PRs](https://github.com/iranl/harmony-ng/pulls?q=is%3Apr+author%3Aavias8).
>
> **The goal**: no fork-specific Hub or remote firmware. Fork Hubs and Setup take upstream's own releases, upstream maintains the touchscreen remote firmware, and this repository keeps only what upstream doesn't want (the native apps move to [`Harmony-NG/harmony-ng-apps`](https://github.com/Harmony-NG/harmony-ng-apps)).

The tracker has three parts:

1. [Switch fork Hubs to upstream's firmware](#1-switch-fork-hubs-to-upstreams-firmware): what has to land upstream before our Hubs and Setup can point at `iranl/harmony-ng` releases.
2. [Hand the remote firmware to upstream](#2-hand-the-remote-firmware-to-upstream): what stands between our touchscreen remote code and upstream's.
3. [Our own to-do](to-do.md): tests, releases and fixes owed in this repository.

### Open upstream pull requests

| PR | State | What it does | Part |
| --- | --- | --- | --- |
| [#742](https://github.com/iranl/harmony-ng/pull/742) | Ready, held for v4.1 | Touchscreen UI refresh: pages follow a swipe, page titles in the status bar, Aurora/Dusk/Tide colour themes. Carries most of our remote UI work. | 2 |
| [#749](https://github.com/iranl/harmony-ng/pull/749) | Ready for review | Web UI: Linux 6.18 switch guidance for remotes whose RF slot reports `needs_kernel6`. | 2 |
| [#794](https://github.com/iranl/harmony-ng/pull/794) | Draft | `hng hub status --usb`: read a Hub's state over USB (first slice of the Rust device tools, roadmap 5.17). Goes ready after a run on a stock and a Harmony-NG Hub. | 1 |
| [#740](https://github.com/iranl/harmony-ng/pull/740) | Draft | Hubitat's Harmony driver over the Logitech protocol (port 8088). | 1 |
| [#735](https://github.com/iranl/harmony-ng/pull/735) | Draft | Pick a device's input from its menu when an activity starts. | 1 |
| [#694](https://github.com/iranl/harmony-ng/pull/694) | Draft | Svelte IR command editor: import ReadyWare JSON. | 1 |
| [#563](https://github.com/iranl/harmony-ng/pull/563) | Draft | Versioned corrections for plugin device settings (evaluator and tests). | 1 |
| [#535](https://github.com/iranl/harmony-ng/pull/535) | Draft, on hold | Read-only plugin resource planning in `hng-core`. | 1 |

> [!IMPORTANT]
> **Upstream's rules for these PRs**: drafts aren't reviewed, so mark a PR ready when it's done. Answer review feedback in a separate comment that says how each point was handled. Say what was tested on hardware. Device specifics belong in plugins, and pairing doesn't belong on the remotes (maintainer feedback on [#437](https://github.com/iranl/harmony-ng/pull/437)).

### 1. Switch fork Hubs to upstream's firmware

Today every fork Hub follows `avias8/harmony-ng` OTA feeds signed with the fork key. To point them at upstream, upstream needs a release our Hubs will accept, the fork-only Hub features people use must be upstream (or in plugins, or dropped), and a last fork release hands the Hubs over.

**Already upstream**

- [x] Linux 6.18 kernel with IPv6 as a module ([#438](https://github.com/iranl/harmony-ng/pull/438)) and the PS3 host profile ([#437](https://github.com/iranl/harmony-ng/pull/437)). `build/kernel6/` config matches upstream.
- [x] One username rule on the Hub and in every client ([#599](https://github.com/iranl/harmony-ng/pull/599)), `GET /api/auth/me` lifecycle ([#597](https://github.com/iranl/harmony-ng/pull/597)) and Hub RAM in status and mDNS ([#598](https://github.com/iranl/harmony-ng/pull/598)).
- [x] Safe plugin updates: low-space staging ([#561](https://github.com/iranl/harmony-ng/pull/561)), one release per update ([#562](https://github.com/iranl/harmony-ng/pull/562)), wait for the new program to start ([#564](https://github.com/iranl/harmony-ng/pull/564)), storage fit hints ([#601](https://github.com/iranl/harmony-ng/pull/601)).
- [x] Update and flash fixes: packed translations ([#560](https://github.com/iranl/harmony-ng/pull/560)), shallower OTA flash checks ([#579](https://github.com/iranl/harmony-ng/pull/579)), the web UI kept when the new one can't be unpacked ([#739](https://github.com/iranl/harmony-ng/pull/739)), correct time in Edmonton and four other zones ([#738](https://github.com/iranl/harmony-ng/pull/738)).
- [x] Host tools: Wi-Fi refusal ([#593](https://github.com/iranl/harmony-ng/pull/593)), `restore_stock` reboot ([#594](https://github.com/iranl/harmony-ng/pull/594)), `--start-fresh` ([#595](https://github.com/iranl/harmony-ng/pull/595)), offline icons ([#596](https://github.com/iranl/harmony-ng/pull/596)), USB HID frames in `hng-core` ([#732](https://github.com/iranl/harmony-ng/pull/732)), MCP server ([#577](https://github.com/iranl/harmony-ng/pull/577)), remote simulator ([#730](https://github.com/iranl/harmony-ng/pull/730)).
- [x] Svelte web UI: activity tiles ([#498](https://github.com/iranl/harmony-ng/pull/498), [#692](https://github.com/iranl/harmony-ng/pull/692)), key highlight ([#693](https://github.com/iranl/harmony-ng/pull/693)), IR learning formats ([#695](https://github.com/iranl/harmony-ng/pull/695)), keyboard Home ([#696](https://github.com/iranl/harmony-ng/pull/696)), plugin search ([#697](https://github.com/iranl/harmony-ng/pull/697)), Copy over HTTP ([#733](https://github.com/iranl/harmony-ng/pull/733)), token on Hub change ([#608](https://github.com/iranl/harmony-ng/pull/608)).

**Still needed**

- [ ] **A stable upstream release numbered above 4.1.2.** Fork Hubs only take a numerically newer version (`is_version_newer` in `update.sh`) and they are on 4.1.2, while upstream is still at 4.0.0. Until upstream passes 4.1.2 (or the hand-over release accepts a lower upstream number), our Hubs would see upstream as a downgrade. *Upstream's call.*
- [ ] **Network pairing** (`/api/pair-session` in `pair_session.c`), activity-scoped plugin connections (`plugin_connect.c`), versioned plugin settings (`plugin_config.h`, `plugin_migration.h`) and Hub-side network discovery (`net_discover.c`), about 2,500 lines that only the fork has. The Svelte "Search the network" screen depends on them. The old PR (#571) was closed, so this needs new, smaller PRs. #563 covers the settings corrections.
- [ ] **Room for updates with plugins installed**: during an update `update.sh` moves plugin programs to RAM when flash is short, with the slow red/green update light (fork PR 40, in 4.1.2, not yet seen on a Hub). Needs an upstream PR.
- [ ] **Wrong-platform plugins**: let the right build replace a plugin installed for the other platform (fork PR 50, open). Upstream needs the same once all plugins come from one catalog.
- [ ] **Sony BD remote input** (`bt_bdr.c`, `POST /api/bt-bd-remote`) and the held-key and forget fixes in `bt_remote.c`, as a separate PR or plugin as the maintainer asked. Not opened yet.
- [ ] **Hubitat** over the Logitech protocol: [#740](https://github.com/iranl/harmony-ng/pull/740) (draft) to finish and mark ready.
- [ ] **Plugins in one catalog**: publish `apple-tv` 1.1.2, `insignia-fire-tv`, `ps3` and `ps3-bd-remote`, `harmony-matter` and `webman-ps3` in [`Harmony-NG/harmony-ng-plugins`](https://github.com/Harmony-NG/harmony-ng-plugins) (branches are ready, PRs not opened). Then drop the `avias8` URL pins in `fork_format()` / `fork_platform_format()` and `app/plugins/plugins.json`.
- [ ] **Web UI differences**: the fork serves the Svelte app at `/` (upstream at `/app/` beside the legacy page), plus its plugin type filter, illustrated remote tiles and the network pairing screen. Land #749 and #694, then decide each remaining difference.
- [ ] **Setup downloads from upstream**: repoint Setup's Hub runtime (`setup-runtime-v4.0.5`) and remote bundle (4.1.2) pins to upstream release assets. Upstream has to publish an installable Hub bundle and a remote bundle with `kernel6/` for this.
- [ ] **Hand-over release (last)**: one fork-signed OTA whose `ota_keys.h` trusts upstream's `OTA_RELEASE_PUBKEYS`, and whose `ota_source.h`, `update.sh` and `update_source.js` stop rewriting `iranl` feeds to `avias8`. After it, fork Hubs update from upstream like any other Hub.

<p align="center">
  <a href=".github/images/rollout/windows-upgrade.png"><img src=".github/images/rollout/windows-upgrade.png" width="49%" alt="Windows Setup preview identifying the avias8 upgrade and backup step"></a>
  <a href=".github/images/rollout/device-plugins.png"><img src=".github/images/rollout/device-plugins.png" width="21%" alt="iPhone Device plugins showing Apple TV running, a receiver likely to fit and a player needing more space"></a>
</p>
<p align="center"><em>Setup names the fork as the source of a Hub upgrade, and the plugin library still lists fork-hosted plugins. Both change at the hand-over.</em></p>

### 2. Hand the remote firmware to upstream

The touchscreen remotes (Elite, Ultimate) get their `remote_ui` from the Hub, so they follow whichever firmware the Hub runs. Fork `remote_ui` differs from upstream's by about 5,100 added lines. With [#742](https://github.com/iranl/harmony-ng/pull/742) merged that drops to about 1,700, all in the items below.

**Already upstream**

- [x] Fade up at wake and down at sleep instead of the white flash ([#721](https://github.com/iranl/harmony-ng/pull/721)).
- [x] Touch down latched only on the first press ([#751](https://github.com/iranl/harmony-ng/pull/751)) and the RF status buffer test fix ([#750](https://github.com/iranl/harmony-ng/pull/750)).
- [x] Linux 6.18 for the screen remotes exists upstream (experimental, installed by hand), with upstream's own fixes since (watchdog, USB DHCP, stale modules). `needs_kernel6` is reported per RF slot on both sides.

**Still needed**

- [ ] **Merge [#742](https://github.com/iranl/harmony-ng/pull/742)** (UI refresh, swipe pages, page titles, colour themes). Ready; iranl holds it for v4.1.
- [ ] **Linux 6.18 guidance in the web UI** for remotes that still need the move: [#749](https://github.com/iranl/harmony-ng/pull/749), ready for review.
- [ ] **On-remote pairing**: the Bluetooth and network pairing screens (`remote_ui_btpair.c`, `remote_ui_netpair.c`) and RF messages `0x37`, `0x38`, `0x3A`, `0x3B`. Upstream doesn't want pairing on the remotes. *Our call*: drop them from the fork (pairing stays in the web UI and apps), or keep them until upstream has a remote plugin system.
- [ ] **Device command layouts**: RF message `0x39` (`RF_MSG_DEVICE_CMD_META`), the `pairable` flag and the Hub's `device_layouts`, which group a device's commands on its remote page. Needs an upstream PR, or drop it.
- [ ] **12-hour clock** option (fork PR 38, open, not in fork `main` yet). Merge here, then offer upstream.
- [ ] **Moving remotes to Linux 6.18 without a terminal**: the fork does it in Setup (pure Rust, fork PR 35) with the `remote-v4.1.2-kernel6-beta.1` bundle. Upstream still installs by hand. Needs the remote steps in `hng-core` (Rust tools slice 8), a remote bundle with `kernel6/` in upstream releases, and the `remote/setup_remote.py` changes (about 150 lines) upstreamed or dropped.
- [ ] **Hardware evidence**: one user's Elite moved from stock to Linux 6.18 and remote 4.1.2 on 18 Dec. Our own test of Setup's move on a stock remote is still owed. The Ultimate's STC3115 battery gauge doesn't answer on 6.18 (the UI falls back to the TPS6507x).

<p align="center">
  <a href=".github/images/rollout/bd-choose.png"><img src=".github/images/rollout/bd-choose.png" width="25%" alt="Bluetooth Pairing with Sony BD Remote to Hub highlighted"></a>
  <a href=".github/images/rollout/bd-search.png"><img src=".github/images/rollout/bd-search.png" width="25%" alt="Nine seconds left to hold START and ENTER while the Hub searches"></a>
  <a href=".github/images/rollout/remote-update.png"><img src=".github/images/rollout/remote-update.png" width="26%" alt="Touchscreen Firmware Update showing remote version 4.0.3 and Check for Updates"></a>
</p>
<p align="center"><em>Pairing from the remote is fork-only and upstream doesn't want it. Remote updates come from the Hub, so they follow the Hub's firmware.</em></p>

### 3. Our own to-do

Tests owed on hardware, [Setup gaps against upstream's installer](to-do.md#2-setup-gaps-against-upstreams-installer) (including installing an already-rooted Pro 2400 over LAN), open fork PRs, failing checks and release steps are in [to-do.md](to-do.md).

### Fork deviations at a glance

| Area | Status | What only the fork has | Next step |
| --- | --- | --- | --- |
| **Kernel 6.18 & networking** | 🟢 Converged | Nothing in `build/kernel6/` config; `net_discover.c` only | Network discovery goes with the pairing PRs |
| **Auth & accounts** | 🟢 Converged | AutoFill domain placeholder `harmony-ng.downwithmusk.ca` | Upstream-owned domain ([#584](https://github.com/iranl/harmony-ng/discussions/584)) |
| **Plugins & pairing** | 🟠 Needs PRs | `/api/pair-session`, plugin connect, migrations, RAM move during OTA, `avias8` catalog pins | New PRs, plugins into `Harmony-NG/harmony-ng-plugins` |
| **Bluetooth** | 🟡 Partly | Sony BD remote input (`bt_bdr.c`), held-key/forget fixes | Separate PR or plugin |
| **Touchscreen remote** | 🟡 Waiting on #742 | On-remote pairing, device layouts, 12-hour clock | #742 merge; decide on pairing |
| **Device tools (Rust)** | 🟡 Slicing | ~38k lines in `app/core` (Hub and remote flows, stock backup, release checks) | Slices after #794 ([plan](docs/APP_TOOLS_DESIGN.md)) |
| **Native apps** | 🟡 Moving | Setup, Companion (Windows, Mac, Linux, iOS, tvOS, watchOS, visionOS, Android, Pebble) | `Harmony-NG/harmony-ng-apps` |
| **OTA feeds & keys** | 🔴 Last | `avias8` key in `ota_keys.h`, `iranl → avias8` feed rewrite | Hand-over release, after everything above |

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

[AltStore source](https://www.avivarma.ca/harmony-ng-ios/altstore.json) · [0.60 Mobile source kit](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Apple-Mobile-0.60.0-source.zip) · [iOS source (`build 8`)](https://github.com/avias8/harmony-ng/tree/apple-preview-3/app/gpui-ios) · [Xcode instructions](APPLE-INSTALL.md) · [0.60 checksums](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/SHA256SUMS.txt) · [Fork to-do](to-do.md)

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

[Download Mac Setup 0.63.0 build 18 (Universal ZIP, notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip) · [Build 18 SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip.sha256) · [Mac Setup 0.2.0 (`arm64`, notarized)](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-Setup-0.2.0-macos-arm64.zip) · [0.63 release notes](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0) · [Fork to-do](to-do.md)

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

### Fast Touchscreen UI Iteration Loop (Humans & AI Agents)

For iterating on the `240×320` Harmony Elite / Ultimate touchscreen firmware without flashing hardware, use the offline simulator loop ([full guide](docs/FIRMWARE_UI_ITERATION_LOOP.md) · [agent rules](.agents/rules/remote_ui_iteration.md)):

```bash
cd tools/remote_simulator
SIM_PORT=55090 node server.mjs ui-01   # live browser tab with real Elite & Ultimate photos
node iterate.mjs --out <OUT_DIR>       # theme-cached build, 10-screen sheet, 6 tap hit-tests, live hot-swap
node test.mjs                          # full MCP, determinism, transition, and 49-case matrix suite
```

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
