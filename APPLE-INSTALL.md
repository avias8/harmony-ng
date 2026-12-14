# Harmony-NG for Apple devices

Use a Logitech Harmony Hub already running Harmony-NG on the same trusted network. The Companion apps control the Hub. Use [Setup](README.md#desktop-setup) for Hub management and compatible updates.

## TestFlight

[Join the beta](https://testflight.apple.com/join/mATMudD7) with the Apple Account you use for TestFlight. Check TestFlight for builds currently offered to your device. Availability can differ by platform during beta review.

| Device | Build | Getting started |
| --- | --- | --- |
| iPhone or iPad · iOS or iPadOS 15+ | 1.0.0 (19) | Choose your Hub and sign in if prompted. Pick an activity or open Devices for direct commands. |
| Apple Watch · watchOS 10+ | Included with build 19 | Open Harmony-NG in TestFlight on the paired iPhone and install the Watch app. On the Watch, choose **Add Hub** and enter the Hub address. The Watch connects directly to the Hub. |
| Apple TV · tvOS 17+ | 1.0.0 (6) · submitted for beta review | Once available, join the beta and open TestFlight on Apple TV using the same account. Choose **Sign in once** on a shared TV. Use the Siri Remote to start an activity, select devices and control playback. |

If AutoFill does not offer a login on Apple Watch, enter it manually. The embedded Watch app identifier is still missing from the website association.

If your Hub does not appear, allow local network access and enter its address manually. Administrator access is needed for configuration changes. When reporting issues, omit passwords, pairing codes and private network details.

## Apple and Pebble 0.60 Preview 2

Choose the [0.60.0 prerelease](https://github.com/avias8/harmony-ng/releases/tag/apple-pebble-0.60.0-preview.2) for Apple silicon and Intel. Download one Companion unless you want to compare interfaces. Both can connect to the same Hub. Their saved sign-ins are separate.

| Download | Requirements | Best for |
| --- | --- | --- |
| [Mac Setup](https://github.com/avias8/harmony-ng/releases/download/apple-pebble-0.60.0-preview.2/Harmony-NG-Setup-0.60.0-macOS-universal-unnotarized.zip) | macOS 12+ | Manage an existing Hub and review a compatible update |
| [Mac Companion](https://github.com/avias8/harmony-ng/releases/download/apple-pebble-0.60.0-preview.2/Harmony-NG-Companion-0.60.0-macOS-universal-unnotarized.zip) | macOS 12+ | Shared desktop controls, Matter and visual mapping |
| [Mac Companion Native](https://github.com/avias8/harmony-ng/releases/download/apple-pebble-0.60.0-preview.2/Harmony-NG-Companion-Native-0.60.0-macOS-universal-unnotarized.zip) | macOS 14+ | SwiftUI, menu bar controls, Apple TV pairing and plugin management |
| [Mobile source kit](https://github.com/avias8/harmony-ng/releases/download/apple-pebble-0.60.0-preview.2/Harmony-NG-Apple-Mobile-0.60.0-source.zip) | Xcode, XcodeGen and Rust | Build iPhone, iPad, embedded Watch and Apple TV targets |
| [Pebble Remote 1.0.0](https://github.com/avias8/harmony-ng/releases/download/apple-pebble-0.60.0-preview.2/Harmony-NG-1.0.0.pbw) | Paired phone and Pebble app | [Install the PBW and try the demo](https://github.com/avias8/harmony-ng/releases/download/apple-pebble-0.60.0-preview.2/Pebble-Install.md) |

The Mac ZIPs are **Developer ID signed and unnotarized**. Verify the ZIP with `shasum -a 256` and compare it with [SHA256SUMS.txt](https://github.com/avias8/harmony-ng/releases/download/apple-pebble-0.60.0-preview.2/SHA256SUMS.txt) before extracting. If macOS blocks launch, leave security settings in place. Earlier notarized apps for Apple silicon are linked below.

## Mac Setup

Open **Harmony-NG Setup** and choose **Manage a Hub** for accounts, devices, remotes or Matter. These tasks do not require the separate update files.

**Review update** is for an existing Harmony-NG Hub on an older, compatible release with an existing owner key. It backs up settings first. Keep newer Hub firmware in place. This preview excludes factory installation, account recovery and remote firmware updates.

For the optional update, download [setup-runtime-v4.0.2.zip](https://github.com/avias8/harmony-ng/releases/download/setup-runtime-v4.0.2/setup-runtime-v4.0.2.zip) to Downloads. Keep it zipped. From the extracted `Mac-Setup` directory, verify and stage the 53 required files offline with Python 3.

```sh
python3 prepare.py "$HOME/Downloads/setup-runtime-v4.0.2.zip"
"./Harmony-NG Setup.app/Contents/MacOS/harmony-ng-setup" --check-bundle --require-upgrade-only
```

Keep the folder together. Stop if a check fails. Neither command contacts the Hub. The firmware update itself still needs physical validation.

## Sign-in and Keychain

Use the Hub account on your trusted local network. Remembered access is tied to the Hub identity. Mac Setup and Companion use separate Keychain storage. The Developer ID previews use manual sign-in and ship without website AutoFill profiles.

## Other downloads and source

- For the earlier notarized Apple silicon-only previews, see [Mac Companion 1.0](https://github.com/avias8/harmony-ng/releases/download/apple-preview-1/Harmony-NG-Companion-1.0-arm64.dmg) and [Mac Setup 0.2.0](https://github.com/avias8/harmony-ng/releases/download/mac-setup-preview-1/Harmony-NG-Setup-0.2.0-macos-arm64.zip).
- [AltStore and the unsigned IPA](README.md#installing-apple-previews) use iPhone and iPad build 8. They do not include the Watch app.
- For local builds, use the full checkout so the projects can find their shared libraries and artwork. See [iPhone and iPad](app/gpui-ios/README.md#testflight-builds), [Watch](app/watchos/README.md), [Apple TV](app/tvos/README.md) and [Vision Pro](app/visionos/README.md).
- The [first preview](https://github.com/avias8/harmony-ng/releases/tag/apple-preview-1) remains available for older downloads. Its Apple TV source only supports configuration.

## Release source

The [Mac build revision](https://github.com/avias8/harmony-ng/commit/19cbc33a51fc89d993afa56b44498db20e3b8cad) includes the integrated desktop changes. The [mobile build revision](https://github.com/avias8/harmony-ng/commit/da677bcaadfe711886706e495291a2321e6d1fd9) underlies the [mobile kit](https://github.com/avias8/harmony-ng/releases/download/apple-pebble-0.60.0-preview.2/Harmony-NG-Apple-Mobile-0.60.0-source.zip). The kit includes original handset diagrams, a public-domain PS3 photo and a reduced workspace. Its README gives unsigned verification commands. Use TestFlight to install the beta. No App Store distribution IPA or signing material is included.
