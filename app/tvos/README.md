# Harmony-NG for Apple TV

Native SwiftUI control and configuration app for tvOS 17 and later. Harmony-NG by iranl and contributors. Release builds use original handset diagrams and the public-domain PS3 remote photo. The app uses [AppleHubKit](../apple-shared), bundle ID `com.avias8.harmonyng`, version 1.0.0 and build 6.

Open [HarmonyTV.xcodeproj](HarmonyTV.xcodeproj) with Xcode and choose the HarmonyTV scheme. Regenerate with `xcodegen generate` here after changing project.yml or adding source files.

## Local verification

From this directory run the following commands for the package and unsigned Apple TV device build.

```sh
swift test --package-path ../apple-shared --scratch-path /tmp/harmony-tv-kit
xcodebuild -project HarmonyTV.xcodeproj -scheme HarmonyTV -configuration Release \
  -destination 'generic/platform=tvOS' -derivedDataPath /tmp/harmony-tv-device \
  CODE_SIGNING_ALLOWED=NO build
```

Start `python3 Tests/fixture.py` in a separate terminal. It serves two loopback-only Hubs on 127.0.0.1. Port 18089 hosts the configuration demo, and port 18090 hosts the simulated sign-in test. For the UI test set TV_ID to a tvOS simulator UDID from `xcrun simctl list devices available`.

```sh
xcodebuild -project HarmonyTV.xcodeproj -scheme HarmonyTV \
  -destination "platform=tvOS Simulator,id=$TV_ID" -parallel-testing-enabled NO \
  -derivedDataPath /tmp/harmony-tv-sim CODE_SIGNING_ALLOWED=NO test
```

For manual testing launch Debug with the argument `-fixture`. Optionally append `-direct` (the first device), `Devices`, `Remotes`, `Settings`, `EditActivities`, `EditActivity` (one of them), `EditDevices` or `Picker` to choose the opening screen, and `-day` or `-night` for the look. Fixture mode bypasses discovery and does not save the test address. On the simulator, launch Debug with `-loginFixture -resetFixture` to test the sign-in screen. Select the loopback Hub. The mock expects the synthetic username `admin` and password `test123`. Open the focused password field with Select, enter the fixture password and dismiss the keyboard. Choose **Sign in and remember**, terminate the app and relaunch with only `-loginFixture`. Verify that the dashboard opens. Sign out and relaunch again to verify that the picker returns. These tests use a separate Keychain service and preferences suite. Stop the fixture with Control-C.

## Control a Hub

Home opens first. The activity under the thumb fills the television with its place, and the others wait in a row along the bottom. Select a card to start that activity. When it is on, its remote opens. Selecting the running activity, or **Open remote**, opens it again. The keys follow the primary RF layout and the current activity when accessible, and a key without a route is dimmed. Presses are queued, up to four, and sent in order. Power off asks for confirmation.

The app follows the Apple TV’s appearance setting: bright rooms by day in light mode, the same rooms at night in dark mode. The pictures are drawn for the app: see [Scenes](Scenes/README.md). An activity gets the picture that fits its name or icon, by the same words as the iPhone app.

Devices shows every device with its own remote, and **All commands** has the rest of its commands. Settings opens the pages that change activities and devices.

For a combined device, use its explicit command here if an automatic route is ambiguous.

Moving along the tabs opens each page, and Back returns to the tabs. Remotes shows handset status and the button mapper. Settings shows access, firmware and memory, and holds the activity and device editors, Refresh, Plugin status (administrators, one sample per visit), Switch Hub and Sign Out.

## Configure a Hub

Choose a discovered Hub or enter its address on a trusted home network. HTTP is unencrypted. Use a stable address for each Hub and HTTPS where available.

### Fill a saved password

Select **AutoFill with iPhone** to open the nearby sign-in sheet, or select the focused **Password** field to use the iPhone keyboard. The username starts as `admin` and remains editable. Check the selected Hub before you confirm. If several logins are suggested, choose the one named for this Hub.

See [Apple Password AutoFill](../apple-passwords/README.md) for the dedicated Bitwarden URI and signing requirements.

### Remember a Hub

- **Sign in and remember** opens the last remembered Hub on launch. Anyone using this Apple TV can then use your account’s permissions. The app saves a revocable device token in the local Keychain for the exact scheme, host and port. It never saves your password.
- **Sign in once** keeps the login in memory. Use this option on a shared TV. Switching Hubs ends this temporary session.
- **Switch Hub** returns to the picker and stops automatic reopening until you select a remembered Hub again. Other remembered logins stay available.
- **Sign Out** (below Switch Hub under Settings) clears this Hub’s saved login. The trash button in the picker also forgets the address. Both request revocation on the Hub. If the Hub is offline, check its access tokens and remove the corresponding **Harmony-NG · Apple TV** entry when it is reachable.
- If the Hub rejects access, the app asks for a new login. An ordinary network outage preserves the saved token. Older Hubs without device tokens can remember only the current login session, typically 24 hours.

### Edit your setup

- **Edit activities** under Settings shows every activity as a card. Select one and its picture grows to the whole screen, where five pages change it: Overview (name, delete), Picture, Devices, Turning on and Turning off. **Edit** on the home screen opens the same pages for the activity in front of you.
- Picture changes how an activity looks on this Apple TV only, and the icon that Harmony remotes show for it. Without a choice the picture follows the name.
- Turning on and Turning off show the steps from left to right. The tools below the step in focus move it, change its hold and wait, try it, remove it or add another after it. **Try it** sends the command to the device at once. Nothing else on these pages sends one.
- **New activity** needs a name and at least one device. **Change order** picks a card up and moves it with the remote. An activity that is on can’t be deleted.
- For existing devices, edit names, power management, warmup and command delays, and visibility on remotes and in the web Devices tab. Use desktop Setup to provision devices, learn commands and push remote configurations.
- Back goes up one page and keeps the draft. Save to Hub writes it and reloads the lists. Leaving with changes asks what to do with them. Use Refresh under Settings to pick up changes made elsewhere.
- Activity writes require complete start and stop sequences. The app checks for conflicting edits before saving and preserves unknown step fields. Device saves send only changed fields. The Hub has no atomic compare-and-save, so avoid simultaneous edits in Setup.
- Remotes retains RF and Bluetooth status and PS3 Blu-ray remote registration. Pair starts registration immediately. Hold START and ENTER until the Hub reports the paired address. Compatible firmware and Bluetooth are required.

The simulator fixture accepts configuration saves in memory. It does not verify LAN discovery, real Hub writes, or Bluetooth registration.
