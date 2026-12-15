# Harmony-NG for Apple devices

Use a Logitech Harmony Hub already running Harmony-NG on the same trusted network. The Companion apps control the Hub. Use [Setup](README.md#desktop-setup) on a computer for backups and installation.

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
| [Mac Setup 0.60.0 build 9](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-build9-macOS-universal-unnotarized.zip) · [Build 9 SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-build9-macOS-universal-unnotarized.zip.sha256) | Universal ZIP, signed and unnotarized | USB discovery, verified settings backup, first install with existing owner SSH access and compatible upgrades through 4.0.2 |
| [Original Mac Setup ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-macOS-universal-unnotarized.zip) | Mac Setup `0.60.0` | Upgrade-only preview for existing compatible Harmony-NG Hubs (pinned Hub `4.0.2`; pair with [`setup-runtime-v4.0.2.zip`](https://github.com/avias8/harmony-ng/releases/download/setup-runtime-v4.0.2/setup-runtime-v4.0.2.zip)) |
| [Harmony-NG-Companion-0.60.0-macOS-universal-unnotarized.zip](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-macOS-universal-unnotarized.zip) | GPUI Mac Companion `0.60.0` | Everyday Hub control on Apple silicon and Intel Macs |
| [Native Companion Universal ZIP](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Companion-Native-0.60.0-macOS-universal-unnotarized.zip) | SwiftUI Mac Companion `0.60.0` | Menu bar control on macOS 14 or later |
| [Harmony-NG-Apple-Mobile-0.60.0-source.zip](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/Harmony-NG-Apple-Mobile-0.60.0-source.zip) | Apple Mobile `0.60.0` source kit | Unsigned Xcode archive source for iOS/iPadOS, watchOS, and tvOS |
| [SHA256SUMS.txt](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/SHA256SUMS.txt) | Original suite checksums | Use the separate checksum above for Mac Setup build 9 |

**Testing Mac Setup build 9** requires a spare standard Hub for first installation (Logitech 4.15.600, skin 97 or 106). Follow the [owner key and trusted-host instructions](app/desktop/README.md). Leave macOS security settings enabled.

Choose **Back up settings**. Setup tries the Hub’s built-in tools and a local archive first. If missing tools or metadata prevent both, **Allow once** permits one temporary BusyBox run in Hub RAM. Keep USB and Wi-Fi connected through verification and removal. Choose **Retry read-only** or **Stop here** to decline. If cleanup is uncertain, installation stays blocked even if the archive passed verification.

Use **Show in Finder** to locate the verified `/cache` and `/data` archive and checksum, then choose **Stop here**. Keep both files private. Build 8 verified USB discovery and owner authentication on one Intel iMac. Build 9’s fallback, installation and restore await physical testing.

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
