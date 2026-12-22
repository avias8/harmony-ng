# Fork to-do

**Snapshot · 18 December 2026.** Fork `main` is `9ca721d9`. Released: Hub firmware [4.1.2](https://github.com/avias8/harmony-ng/releases/tag/hub-v4.1.2) (latest), apps [0.63.0](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.63.0) (pre-release) and remote bundle [4.1.2 kernel6 beta 1](https://github.com/avias8/harmony-ng/releases/tag/remote-v4.1.2-kernel6-beta.1) (pre-release).

This list covers what this repository owes. What upstream has to take before the fork can retire is in the [upstream convergence tracker](README.md#upstream-convergence-tracker-iranlharmony-ngmain).

## 1. Tests owed on real hardware

- [ ] Hub 4.1.2 update with plugins filling flash: plugin programs moved to RAM and back, slow red/green update light (PR 40).
- [ ] A full OTA and peak memory on a 32 MB Hub.
- [ ] Setup's own (Rust) move of a stock touchscreen remote to Linux 6.18 (PR 35), on a remote of ours that is still on stock. Watch for Windows creating a new RNDIS adapter without a `192.168.2.x` address after the restart.
- [ ] Linux 6.18 on the Ultimate: the STC3115 battery gauge doesn't answer (`i2c 1-0070`, `-121`) and the display logs "Sync lost" at the first blank.
- [ ] Hubitat over the Logitech protocol (port 8088) with the ogiewon driver, beyond what PR 31 covered.
- [ ] `ps3` output plugin on a real PS3, and the webMAN MOD plugin (plugins PR 9).
- [ ] End to end on Apple: email username in Setup saved to Apple Passwords, AutoFill sign-in on Mac Companion and iOS, revoke a token from Setup's **Other remembered apps**, then recover a locked account with `hng hub reset-auth` and Setup's **Reset Hub web UI sign-in over SSH**.

## 2. Setup: gaps against upstream's installer

Setup 0.63 already does in-app LAN install (Pro 2400 and Hubs whose USB won't enumerate), remote moves to Linux 6.18, owner keys and plugins, none of which upstream's installer (`app/installer`, Svelte + Tauri) has. These are the things upstream's installer or tools do that ours doesn't, plus fixes our users have hit.

| Need | Why | Where upstream has it |
| --- | --- | --- |
| Accept a Hub that is already rooted over LAN | Setup's LAN install refuses a Hub that already answers SSH on port 22 (`probe_stock_over_lan` in `app/core/src/hub/lan_control.rs`), so a Pro 2400 rooted with `root_hub_lan.py` can't be installed from Setup. It should skip rooting, connect over SSH and reuse the earlier backup, as `tools/install_hub.py --hub-ip` does. Workaround for now: `python tools/install_hub.py --hub-ip <ip>`. | `tools/install_hub.py` |
| Windows RNDIS driver install | Windows users with a Hub that shows up without a network adapter have to install the driver by hand. | Installer installs it |
| Find stock Hubs on the network (SSDP) | Our LAN path asks for the IP address and the factory serial (from sysinfo `serial_number`, not the label). | Installer discovery |
| Languages | Setup is English only. | 8 locales (en, de, es, fr, it, nb, nl, nn) |
| Export the install log | Support cases need the log; users copy text by hand today. | Installer log export |
| Move a remote back from Linux 6.18 | Setup can move a remote to 6.18 but not back. | `tools/rollback_remote_kernel6.py` |
| Factory reset | No Setup or `hng` action. | `tools/factory_reset.py` |
| Developer deploy options and firmware extras | Our Setup offers only release builds. | `deploy_hub.py` options |
| LAN install on real hardware | Never run on a standard Hub or a Pro 2400. Whizkid1962's rooted Pro 2400 (skin 115) is the first candidate once the first row is fixed. | n/a |
| Say a newer Hub is newer | Setup reads platform `v4-time64` as unknown and offers a downgrade path. Fix is in [#54](https://github.com/avias8/harmony-ng/pull/54). | n/a |

## 3. Open fork pull requests

- [ ] [#54](https://github.com/avias8/harmony-ng/pull/54) Setup says a newer Hub is newer; the Hub clears a remote's stale update error.
- [ ] [#50](https://github.com/avias8/harmony-ng/pull/50) The fork build can replace a plugin installed for the other platform.
- [ ] [#45](https://github.com/avias8/harmony-ng/pull/45) Plugin card **Update** for a plugin that needs another platform's build.
- [ ] [#38](https://github.com/avias8/harmony-ng/pull/38) 12-hour clock on the touchscreen remotes.
- [ ] [#32](https://github.com/avias8/harmony-ng/pull/32) (draft) iOS removes stale saved Hubs; needs a Mac build.
- [ ] [harmony-ng-plugins #10](https://github.com/avias8/harmony-ng-plugins/pull/10) preview catalog lists the other device plugins; [#9](https://github.com/avias8/harmony-ng-plugins/pull/9) webMAN MOD PS3 plugin.

## 4. Failing checks on `main`

- [ ] Firmware tests group 2: `tests/test_bt_remote_live.c:289`, a key from a BLE remote also reaches `hub_daemon`. A real bug.
- [ ] App UI end-to-end `remote.spec.ts:368`: activity tile outline in forced colours.
- [ ] macOS jobs (App Rust, MCP, Installer, Shell) are often cancelled by the runner queue before any step runs.

## 5. Releases and build inputs

- [ ] Publish a `setup-runtime` build input with remote 4.1.2 (`kernel6/` and `busybox_stock`). The Windows, Linux and download workflows still fetch `setup-runtime-v4.0.5`, which carries remote 4.0.2.
- [ ] Take the remote 4.1.2 Linux 6.18 bundle out of beta once Setup's move has passed the hardware test above.
- [ ] Mac Setup build with remote 4.1.2 (needs the MacBook).
- [ ] Android and Quest 3 Companion: the downloads are still the 0.60.0 preview APKs.
- [ ] Next version bump: also raise the upper bounds in `app/desktop/linux/check-packages.sh` and `check-companion.sh`, `package_companion.py`, `test_companion_release.py` and the metainfo.
- [ ] Apps releases stay pre-releases, so `releases/latest` (read by Hubs) stays a `hub-v*` release.

## 6. Apple apps

- [ ] TestFlight: visionOS 2 is waiting for Beta App Review. Next build numbers: iOS 25, tvOS 10, visionOS 3. New builds go to the Public Beta group.
- [ ] AutoFill association: `harmony-ng.downwithmusk.ca/.well-known/apple-app-site-association` and Apple's CDN still lack `ZAKNS6KQRV.com.avias8.harmonyng.watchkitapp`. Run `python3 app/apple-passwords/check_domains.py --live` after updating it. The domain itself is a placeholder until upstream owns one ([Discussion #584](https://github.com/iranl/harmony-ng/discussions/584)).
- [ ] Make SwiftUI the only Mac Companion. The SwiftUI app now has input switching, activity Help and Send again, device removal, in-app plugin settings and per-step hold and delay. Still to do: ship it as the Mac Companion download, and stop building the GPUI Companion for the Mac. GPUI supports macOS 12 and 13, SwiftUI needs 14. The two apps use different Keychain items, so switching means one more sign-in.

## 7. Keeping up with upstream

- [ ] Sync with `iranl/harmony-ng:main`: 27 commits behind as of `d5cfac1f`. Conflict rules are in the sync PRs (#24, #34, #42).
- [ ] Take the `app/core` USB client adapted to upstream's frame API (from [#794](https://github.com/iranl/harmony-ng/pull/794)) at the next sync.
- [ ] Open the upstream plugin PRs (`apple-tv` 1.1, `insignia-fire-tv`, `ps3` and `ps3-bd-remote`); the branches are ready on the plugins fork.
- [ ] Native apps into [`Harmony-NG/harmony-ng-apps`](https://github.com/Harmony-NG/harmony-ng-apps): Pebble first, then the native apps as a draft PR. Blocking a merge: shared core packages upstream, official download sources and artwork rights.
- [ ] Next Rust device-tool slices after #794: Wi-Fi and SSH key, root over USB, `hub_ssh` reconciled with upstream `ssh::session`, then stock backup ([plan](docs/APP_TOOLS_DESIGN.md)).

## Done since the last version of this list

- [x] Mac Setup and both Mac Companions 0.63.0 are universal, Developer ID signed and notarized.
- [x] iOS, tvOS and visionOS builds uploaded to TestFlight; iOS 24 and tvOS 9 are in the Public Beta.
- [x] AppleHubKit, Mac Companion, tvOS, visionOS and watchOS use one username rule and `unitID`-keyed Keychain access.
- [x] Upstream syncs through `174bc3bb` merged into fork `main`.
