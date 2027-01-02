# Harmony-NG for Apple Vision Pro

[Spatial control design and roadmap](SPATIAL_CONTROL_DESIGN.md) covers room-aware Hub selection, pinned widgets and look-and-pinch controls.

Native SwiftUI window for visionOS 2 or later. Harmony-NG by iranl and contributors.
The app uses the local [AppleHubKit](../apple-shared) package and references the
[product artwork](../gpui-ios/assets/products) in place. The spatial icon combines
the iOS Harmony-NG mark with a translucent highlight. Bundle ID `com.avias8.harmonyng`,
version 1.0.0, build 1.

For Hub sign-in on Apple devices, see [Apple Password AutoFill](../apple-passwords/README.md)
for the Bitwarden URI and signing requirements. Only a signed build with the associated domain can suggest saved Hub logins.

## Build and test

Open `HarmonyVision.xcodeproj` in Xcode with the visionOS SDK installed. Run these
commands from `app/visionos` to build without signing and execute the macOS
session tests. The package manifest here is for the tests. The app target lives
in the Xcode project. Regenerate with `xcodegen generate` after editing `project.yml`
or changing file membership.

```sh
xcodebuild -project HarmonyVision.xcodeproj -scheme HarmonyVision \
  -destination 'generic/platform=visionOS' -configuration Release \
  -derivedDataPath /tmp/HarmonyVision-DD CODE_SIGNING_ALLOWED=NO build
xcodebuild -project HarmonyVision.xcodeproj -scheme HarmonyVision \
  -destination 'generic/platform=visionOS Simulator' \
  -derivedDataPath /tmp/HarmonyVision-DD CODE_SIGNING_ALLOWED=NO build
swift test --scratch-path /tmp/HarmonyVision-tests
```

The tests intercept all HTTP requests through URLProtocol and use local JSON responses.
They exercise protected and open Hubs, invalid addresses, activity changes, device selection,
live sends, first-time PS3 registration, logout and recent Hub management.

## Using the window

- Allow Local Network access to browse `_harmony-ng._tcp`. Choose a Hub or enter
  its hostname or IP address. Plain HTTP defaults to port 8089. Use only a trusted
  network since HTTP exposes credentials and commands. HTTPS requires a trusted
  certificate. Sign-in is temporary unless you select **Remember on this Vision Pro**.
  This stores a revocable token in the local Keychain for that exact Hub origin.
  Switch Hubs ends temporary sessions. Use Forget on a recent Hub to remove
  its saved access and request revocation.
- Use the tabs beside the window for **Activities**, **Devices** and **Remotes**. The remote
  stays on the right. Select a tile to start an activity, or a device to control it
  directly, even when no activity is running. Choose **Activity** on the remote to return to
  the running activity. **All commands** searches the selected devices.
- The direction ring has four separate targets around OK. Hold a direction, volume or
  channel key to repeat it. At most three presses wait at a time, so a held key stops soon
  after you let go.
- The bar below the window shows the Hub and the running activity. Select the Hub name for
  its address, firmware and memory, to refresh, or to switch Hubs. The next button opens a
  compact remote in its own window. The last one powers off the current activity, after asking.
- Remotes shows RF handsets and PS3 Blu-ray remote status. Pairing requires Hub
  Bluetooth, the BD input bridge and admin access if authentication is enabled.
  Hold START and ENTER until the light blinks, select Pair and keep holding until
  registration completes. Pairing runs on the Hub. This does not pair a console.

## Scope and verification

To preview the window with a fictional Hub, run `python3 -B ../watchos/Tests/fixture.py`
and add `-fixture` to the Debug simulator scheme. Add `-devices`, `-remotes` or `-picker`
to open that page first.

Window layout, gaze targeting, network permission prompts, discovery and physical
Hub responses still need validation on Vision Pro. No signing or provisioning is included.

The app polls activity state while active and sends individual live HTTP taps through
AppleHubKit. It uses the first touchscreen remote's activity map when available,
then command-name matching. Direct device control uses the device command inventory.
Refresh reloads configuration and RF status. Live button feedback uses Hub events.
Open Remotes to review PS3 assignments for the current activity on the registered photo.
Use iPhone, iPad or Mac to edit assignments. Administrators can rename devices and
activities via their context menus when the Hub reports a stable identity and complete
settings. Sequence editing and plugin administration remain on other clients.
