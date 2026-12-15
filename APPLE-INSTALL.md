# Harmony-NG for Apple devices

The Companion apps control a Hub already running Harmony-NG on the same trusted network. Use [Setup](README.md#desktop-setup) on a computer for backups and installation.

## TestFlight

[Join the beta](https://testflight.apple.com/join/mATMudD7) with the Apple Account you use for TestFlight. Check TestFlight for builds currently offered to your device. Availability can differ by platform during beta review.

| Device | Build | Getting started |
| --- | --- | --- |
| iPhone or iPad · iOS or iPadOS 15+ | 1.0.0 (19) | Choose your Hub and sign in if prompted. Pick an activity or open Devices for direct commands. |
| Apple Watch · watchOS 10+ | Included with build 19 | Open Harmony-NG in TestFlight on the paired iPhone and install the Watch app. On the Watch, choose **Add Hub** and enter the Hub address. The Watch connects directly to the Hub. |
| Apple TV · tvOS 17+ | 1.0.0 (6), pending external review | After joining, open TestFlight on Apple TV using the same account. Choose **Sign in once** on a shared TV. Use the Siri Remote to start an activity, select devices and control playback. |

If your Hub does not appear, allow local network access and enter its address manually. Administrator access is needed for configuration changes. When reporting issues, omit passwords, pairing codes and private network details.

## Unified 0.60 Apple Preview (`harmony-ng-0.60.0-preview.2`)

The [`harmony-ng-0.60.0-preview.2`](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.60.0-preview.2) pre-release packages universal (`arm64` + Intel `x86_64`) macOS binaries (macOS 12+ for Setup and GPUI, macOS 14+ for SwiftUI, **Developer ID signed and unnotarized**, without website AutoFill provisioning profiles) plus the unified mobile Xcode source kit:

| Asset | Purpose | Notes |
| --- | --- | --- |
| [Mac Setup 0.60.0 build 12](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-build12-macOS-universal-unnotarized.zip) · [Build 12 SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-build12-macOS-universal-unnotarized.zip.sha256) | Universal ZIP, signed and unnotarized | Unified end-to-end pure-Rust Setup: USB discovery, optional stock firmware updates, 2.4 GHz Wi-Fi setup, automatic USB SSH enablement, verified settings backup, first install, and compatible upgrades through `4.0.2` ([walkthrough](docs/DESKTOP_SETUP_GUIDE.md)) |
| [Mac Setup 0.60.0 build 11](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-build11-macOS-universal-unnotarized.zip) · [Build 11 SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-build11-macOS-universal-unnotarized.zip.sha256) | Universal ZIP, signed and unnotarized | Earlier owner-key-only preview (requires existing owner SSH access) |
| [Original Mac Setup ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-macOS-universal-unnotarized.zip) | Mac Setup `0.60.0` | Upgrade-only preview for existing compatible Harmony-NG Hubs (pinned Hub `4.0.2`; pair with [`setup-runtime-v4.0.2.zip`](https://github.com/avias8/harmony-ng/releases/download/setup-runtime-v4.0.2/setup-runtime-v4.0.2.zip)) |
| [Harmony-NG-Companion-0.60.0-macOS-universal-unnotarized.zip](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-macOS-universal-unnotarized.zip) | GPUI Mac Companion `0.60.0` | Everyday Hub control on Apple silicon and Intel Macs |
| [Native Companion Universal ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-Native-0.60.0-macOS-universal-unnotarized.zip) | SwiftUI Mac Companion `0.60.0` | Menu bar control on macOS 14 or later |
| [Harmony-NG-Apple-Mobile-0.60.0-source.zip](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Apple-Mobile-0.60.0-source.zip) | Apple Mobile `0.60.0` source kit | Unsigned Xcode archive source for iOS/iPadOS, watchOS, and tvOS |
| [SHA256SUMS.txt](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/SHA256SUMS.txt) | Suite checksums | Includes Mac Setup build 12 and all `harmony-ng-0.60.0-preview.2` assets |

### Back up or set up a Logitech Hub with Mac Setup

**Mac Setup 0.60.0 build 12** is the full unified end-to-end Setup build (see the [Desktop Setup Walkthrough](docs/DESKTOP_SETUP_GUIDE.md)). It supports factory/stock Logitech Hubs (skin 97 or 106) over USB without requiring pre-existing SSH access: it creates an Ed25519 owner key if needed, enables SSH over USB HID, saves a verified `/cache` & `/data` settings archive, and pauses at a confirmation checkpoint before any firmware is written. Use a spare Hub and stop at the backup checkpoint first before considering installation.

#### Intel Mac backup check

On a physical Intel Mac, Setup 0.60.0 build 9 detected the Hub over USB and authenticated with the existing owner files. After **Allow once**, Setup checked `/data`, confirmed that `/cache` was empty and reported successful removal of the temporary utility. The settings TAR was 321 KiB with 12 entries. An independent SHA-256 check matched the saved sidecar.

Build 12 passed signature, bundle integrity, tamper rejection, USB HID enumeration, and simulated backup checks on both Apple silicon (`arm64`) and Intel (`x86_64` under Rosetta). Physical end-to-end installation, restoration, and temporary helper runs on Apple silicon and Windows still need hardware validation.

#### Verify a Mac backup

1. Check the ZIP against **Build 12 SHA-256** (or `SHA256SUMS.txt`) above. Extract the whole ZIP into a private, writable folder outside cloud sync. Keep `Harmony-NG Setup.app`, `Hub files` and `Remote files` together. The backup utility comes from `Hub files`. Leave macOS security settings enabled (right-click → Open on first launch).
2. Connect one Hub by USB data cable and open **Set up Hub**. Confirm the Hub over USB (and optionally update older stock firmware in-app), configure 2.4 GHz Wi-Fi or keep the existing network, and choose whether to import your devices and activities.
3. On **Install**, choose **Back up settings**. Setup creates an owner key and enables SSH over USB HID if needed, then tries the Hub’s built-in archive tool, its existing BusyBox tool, or a local verified archive before falling back to the bundled BusyBox in Hub RAM if required.

**If Setup asks for additional backup support**, the Hub lacks tools or file information needed for a complete backup. Choose **Allow once** to copy a verified utility into Hub memory for this backup only. This does not install firmware or change your settings. Setup checks the copy, runs it, removes it and checks that it’s gone. Keep USB and Wi-Fi connected and your Mac awake. An interruption could leave the utility in memory. Choose **Retry read-only** to repeat the automatic checks without copying anything to the Hub, or **Stop here** to decline.

If owner verification fails, check the selected Hub, address and files. A connection loss or failed integrity check also stops the backup. Never replace a trusted record to clear a mismatch.

**At the checkpoint**, choose **Show in Finder** and keep the verified `/cache` and `/data` settings archive and its SHA-256 file private. Preserve earlier backups too. A settings archive is separate from a full firmware recovery image. For this test, choose **Stop here**. The files stay saved. Only **Continue installation** authorizes firmware replacement.

If Setup cannot confirm removal, installation stays blocked. Save any verified copy offered in Finder and stop. When requesting help, use **Copy diagnostic details** if available, or share only the failed step and a sanitized error. Omit keys, trusted-host records, Hub identifiers and backup files.

## Sign-in & Keychain

Across Apple Companion and Setup clients in `0.60`:
- Usernames accept `1–63` ASCII characters from `[A-Za-z0-9_.@+-]` (so email addresses work cleanly).
- Remembered access tokens are bound to the Hub's factory `unitID` in Apple Keychain (`HubKeychain`), surviving DHCP IP changes without risking token replay to another unit.

## Other downloads and source

- For the earlier notarized Apple silicon-only previews, see [Mac Companion 1.0 (`apple-preview-1`)](app/macos-companion/README.md) and [Mac Setup 0.2.0 (`mac-setup-preview-1`)](README.md#windows--mac-setup).
- [AltStore and the unsigned IPA](README.md#installing-apple-previews) use iPhone and iPad build 8. They do not include the Watch app.
- For local builds, use the full checkout so the projects can find their shared libraries and artwork. See [iPhone and iPad](app/gpui-ios/README.md#testflight-builds), [Watch](app/watchos/README.md), [Apple TV](app/tvos/README.md) and [Vision Pro](app/visionos/README.md).
- The [legacy archive](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-legacy-2026-12-14) remains available for older downloads. Its Apple TV source only supports configuration.

## Release source

[iPhone, iPad and embedded Watch build 18](https://github.com/avias8/harmony-ng/commit/26b125878fdae7f3297073d05678dead6377e2fe) and [Apple TV build 5](https://github.com/avias8/harmony-ng/commit/0e3b360d23235cda6795e7d80d1960049e4d9ed7) use separate build numbers. For a local unsigned packaging check of build 18, run the following from the matching checkout on a Mac with the iOS and watchOS SDKs.

```sh
cd app/gpui-ios
scripts/ios_testflight_release.sh --no-codesign --build-number 18
```
