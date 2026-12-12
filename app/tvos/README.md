# Harmony-NG for Apple TV

Native SwiftUI companion for tvOS 17 and later. Harmony-NG by iranl and contributors. The icon and handset photos come from the existing GPUI iOS app. The app uses [AppleHubKit](../apple-shared), bundle ID `com.avias8.harmonyng`, version 1.0.0 and build 1.

Open [HarmonyTV.xcodeproj](HarmonyTV.xcodeproj) with Xcode and choose the HarmonyTV scheme. Regenerate with `xcodegen generate` here after changing project.yml or adding source files.

## Local verification

From this directory run the following commands for the package and unsigned Apple TV device build.

```sh
swift test --package-path ../apple-shared --scratch-path /tmp/harmony-tv-kit
xcodebuild -project HarmonyTV.xcodeproj -scheme HarmonyTV -configuration Release \
  -destination 'generic/platform=tvOS' -derivedDataPath /tmp/harmony-tv-device \
  CODE_SIGNING_ALLOWED=NO build
```

Start `python3 Tests/fixture.py` in a separate terminal. This serves a fake Hub only on 127.0.0.1 port 18089. For the UI test set TV_ID to a tvOS simulator UDID from `xcrun simctl list devices available`.

```sh
xcodebuild -project HarmonyTV.xcodeproj -scheme HarmonyTV \
  -destination "platform=tvOS Simulator,id=$TV_ID" -parallel-testing-enabled NO \
  -derivedDataPath /tmp/harmony-tv-sim CODE_SIGNING_ALLOWED=NO test
```

For manual testing launch Debug with the argument `-fixture`. Optionally append `Devices`, `Controls`, `Remotes` or `Picker` to choose the opening screen. Fixture mode bypasses discovery and does not save the test address. Stop the fixture with Control-C.

## Controls and limits

- Choose a Bonjour service or enter a Hub address. Only recent addresses are saved. Use the minus button to forget one. The password obtains a session token held in memory. Switching Hubs attempts logout. Use HTTP only on a trusted home network.
- Select an activity to start it. Select the running activity or Controls to open its keypad. Select a device for direct control. Move focus with the Siri Remote, press Select to send one tap, and press Back from the keypad to return. Play/Pause sends a combined key when available. For separate keys the app alternates locally, starting with Play. External playback changes can put that shortcut out of sync.
- The app polls activity state every three seconds and every second during transitions. Reconnect to reload the catalog and mapping. Remote keys use device-command bindings, then common name aliases. All commands exposes the raw device command list. Held repeats, macros, favorites, live physical key highlighting and configuration editing are outside this version.
- Administrators can refresh RF and Bluetooth handset status and register a PS3 Blu-ray remote. Bluetooth and Hub firmware with the BD input bridge are required. Hold START and ENTER through registration. Pairing is confirmed only after the Hub reports a registered address.
- Simulator and local fixture coverage does not verify physical Apple TV behavior, LAN discovery, real infrared output or actual Bluetooth pairing. Signing and distribution are separate.
