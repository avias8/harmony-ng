# Harmony-NG for Apple TV

Native SwiftUI configuration app for tvOS 17 and later. Harmony-NG by iranl and contributors. The icon and handset photos come from the existing GPUI iOS app. The app uses [AppleHubKit](../apple-shared), bundle ID `com.avias8.harmonyng`, version 1.0.0 and build 2.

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

For manual testing launch Debug with the argument `-fixture`. Optionally append `Devices`, `Remotes` or `Picker` to choose the opening screen. Fixture mode bypasses discovery and does not save the test address. Stop the fixture with Control-C.

## Configure a Hub

Choose a discovered Hub or enter its address on a trusted home network. HTTP is unencrypted. Only recent addresses are saved. Use the minus button to forget an address. The session token stays in memory. Switching Hubs attempts logout.

- Move focus down the left list to inspect activities or devices. Select a row to move to its settings. The app has no playback, activity launch, power or device command controls.
- Administrators can create activities, change names and display order, select devices and arrange start and stop sequences. Add commands from included devices or insert delays. Remove dependent steps before excluding a device. Editing a sequence never runs it.
- For existing devices, edit names, power management, warmup and command delays, and visibility on remotes and in the web Devices tab. Use desktop Setup to provision devices, learn commands and push remote configurations.
- Done or Back closes a settings page and keeps the draft. Save to Hub writes it and reloads the lists. Discard or Back from the main editor asks before throwing changes away. Use Refresh to pick up changes made elsewhere.
- Activity writes require complete start and stop sequences. The app checks for conflicting edits before saving and preserves unknown step fields. Device saves send only changed fields. The Hub has no atomic compare-and-save, so avoid simultaneous edits in Setup.
- Remotes retains RF and Bluetooth status and PS3 Blu-ray remote registration. Pair starts registration immediately. Hold START and ENTER until the Hub reports the paired address. Compatible firmware and Bluetooth are required.

The simulator fixture accepts configuration saves in memory. It does not verify LAN discovery, real Hub writes, or Bluetooth registration.
