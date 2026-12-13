# Harmony-NG for Apple devices · Early access 1

[Choose a download](https://github.com/avias8/harmony-ng/releases/tag/apple-preview-1) · [Setup and support](https://www.avivarma.ca/harmony-ng-ios/) · [Privacy for iOS](https://www.avivarma.ca/harmony-ng-ios/privacy/)

Use a Harmony Hub already running Harmony-NG firmware. Stock Logitech firmware is incompatible. These downloads contain client apps only. They do not install firmware. Back up your configuration before testing edits.

| Device | Download | What you can try |
| --- | --- | --- |
| iPhone or iPad · iOS/iPadOS 15+ | [Unsigned IPA](https://github.com/avias8/harmony-ng/releases/download/apple-preview-1/Harmony-NG-iOS-1.0.0-4.ipa) | Start activities, send commands and check live handset highlights. |
| Apple TV · tvOS 17+ | [Xcode project](https://github.com/avias8/harmony-ng/releases/download/apple-preview-1/Harmony-NG-tvOS-Source.zip) | Configure activities, command sequences, device delays and handset pairing. Playback controls are intentionally absent. |
| Apple Vision Pro · visionOS 2+ | [Xcode project](https://github.com/avias8/harmony-ng/releases/download/apple-preview-1/Harmony-NG-visionOS-Source.zip) | Run activities and use the remote or individual device commands in a window. |
| Mac · macOS 14+ | [Mac Companion source](https://github.com/avias8/harmony-ng/releases/download/apple-preview-1/Harmony-NG-macOS-Source.zip) | Use a menu bar remote, inspect handsets and edit activities. Desktop Setup remains separate. |

## iPhone and iPad

Use **AltStore Classic** with AltServer on Mac or Windows. Your device must also meet [AltStore’s requirements](https://faq.altstore.io/). The IPA is an unsigned device build, version 1.0.0 (4). Opening it in Safari alone won’t install it.

1. [Set up AltStore Classic](https://faq.altstore.io/altstore-classic/your-altstore) on your device. Use your own Apple Account. Never send anyone a password, verification code or provisioning file.
2. In AltStore Classic, open **Sources** and add the following source URL. Add the source and choose Harmony-NG.

   `https://www.avivarma.ca/harmony-ng-ios/altstore.json`

3. For a manual install instead, save the IPA to Files, open **My Apps → +** in AltStore Classic and select it. Review the permissions for local network discovery and Face ID. Follow Apple’s [Developer Mode guidance](https://developer.apple.com/documentation/xcode/enabling-developer-mode-on-a-device/) if prompted.
4. With a free Apple account, refresh within seven days using AltServer. The source lists new versions as they are published. This install has its own signing identity. You may need to sign in to your Hub again when switching to TestFlight.

### Build iOS from source instead

Use a Mac with Xcode, Rust via rustup and XcodeGen. From the full tagged repository, run the following commands.

```sh
git clone --branch apple-preview-1 --depth 1 https://github.com/avias8/harmony-ng.git
cd harmony-ng/app/gpui-ios
xcodegen generate --spec ios/project.yml
open ios/Harmony-NG.xcodeproj
```

Use the Harmony-NG scheme and follow the signing steps below. The first build downloads the pinned Rust toolchain and dependencies. Avoid regenerating the project after changing signing settings.

## Apple TV and Apple Vision Pro

Unzip the matching download on a Mac. Keep the entire folder together so Xcode can find AppleHubKit and the artwork. Install a recent Xcode with the corresponding platform SDK and Swift 6 support. The release builds were checked with Xcode 27.2.

- **Apple TV** — Open `app/tvos/HarmonyTV.xcodeproj`. Choose HarmonyTV. On Apple TV, open Settings → Remotes and Devices → Remote App and Devices. Pair it with Xcode on the same network. tvOS has no separate Developer Mode switch.
- **Vision Pro** — Open `app/visionos/HarmonyVision.xcodeproj`. Choose HarmonyVision. Pair the headset with Xcode and enable Developer Mode when prompted. The window and gaze interactions still need physical device testing.

### Sign and run in Xcode

1. Add your Apple Account in Xcode → Settings → Apple Accounts. Select the app target in the project, then **Signing & Capabilities**.
2. Enable automatic signing. Choose your own team and replace `com.avias8.harmonyng` with a unique identifier such as `com.yourname.harmonyng.tv`. Give any test target that needs signing a distinct identifier too.
3. Select the paired device and press **Command-R**. Use your own eligible development team. Apple limits [free Personal Team provisioning](https://developer.apple.com/help/account/basics/about-your-developer-account) to seven days. Rebuild and run again when it expires.

## Mac Companion

Unzip the Mac source package. In Terminal, start at the extracted folder containing `app` and `LICENSE`. Use Xcode with Swift 6 and Python 3.

```sh
cd app/macos-companion
./build.sh
open "build/Harmony-NG Companion.app"
```

The build script signs the app locally for your Mac. Press Command-2 for the compact remote, Command-K to switch Hubs and Command-S to save an activity draft. The menu bar icon stays available after you close the window. Use Quit to exit.

## Connect and verify

Join the same trusted network as your Hub. Grant Local Network access if asked. Choose the Hub or enter its local address, usually on port 8089. Use the Hub’s own credentials. Local HTTP can expose credentials and commands on the network. Avoid public Wi-Fi and never expose the Hub to the internet. Start and power buttons operate real equipment. Save to Hub changes the live configuration, so avoid simultaneous edits on another device.

To verify downloads, put the files and [SHA256SUMS.txt](https://github.com/avias8/harmony-ng/releases/download/apple-preview-1/SHA256SUMS.txt) in the same directory. Run `shasum -a 256 Harmony-NG-*` on macOS and compare each digest with the matching filename. Windows users can use `Get-FileHash` in PowerShell.

For reports, include the platform, OS version, build number and steps to reproduce. Omit passwords, tokens and private network details.

Harmony-NG by iranl and contributors. This community project is independent of Logitech. See the included LICENSE and the [product photo credits](https://github.com/avias8/harmony-ng/blob/apple-preview-1/app/gpui-ios/README.md).
