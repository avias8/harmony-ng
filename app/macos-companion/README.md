# Harmony-NG Companion for Mac

Native SwiftUI and AppKit client for macOS 14 or later. This target is independent of the Setup installer. It uses the adjacent AppleHubKit package, iOS app icon, product photographs and button measurements from this checkout. Keep the folder structure intact when building.

For Hub sign-in on Apple devices, see [Apple Password AutoFill](../apple-passwords/README.md)
for the Bitwarden URI and signing requirements. Only a signed build with the associated domain can suggest saved Hub logins.

## Install the Mac preview

[Download Harmony-NG Companion 1.0 for Apple silicon](https://github.com/avias8/harmony-ng/releases/download/apple-preview-1/Harmony-NG-Companion-1.0-arm64.dmg) · [Release notes and checksums](https://github.com/avias8/harmony-ng/releases/tag/apple-preview-1)

Requires macOS 14 or later and a Hub already running Harmony-NG firmware. Open the disk image and drag Harmony-NG Companion to Applications. The app is Developer ID signed and notarized by Apple. Back up your Hub configuration before trying edits.

## Build and run

From this directory, with recent Xcode command line tools and Python 3 installed, run `./build.sh` and open `build/Harmony-NG Companion.app`. The script produces a locally signed application for the build machine. Run `swift test` for the isolated loopback workflows and `swift test --package-path ../apple-shared` for the client and configuration suites.

To explore without hardware, run `python3 Tests/fixture.py` in a separate terminal. Then run `open -n "build/Harmony-NG Companion.app" --args -fixture`. This mode restricts connection to 127.0.0.1 on port 18189 and skips discovery, saved addresses and Keychain. The fixture cycles through the Companion home buttons. Changes live in memory until the fixture stops.

## Menu bar

Click the remote icon in the macOS menu bar to see the connected Hub and current activity. With the app in front, the Activities menu offers the same controls. Choose a Start action to switch immediately, or All Off to stop. Opening the menu sends nothing. Controls are disabled during editing, transitions and outages. You can reopen the main window or compact remote here. Closing the windows keeps the companion running. Quit Harmony-NG removes the icon.

## Device library in this checkout

Open **Devices → Add or manage devices** in the sidebar. The [device library](../device-library/README.md)
can import IR profiles, find missing buttons and change activity membership. Build from this checkout to try it.

## Everyday use

Choose a Bonjour result or enter an address. Plain host names use HTTP port 8089. Use a trusted network or a trusted HTTPS endpoint. Sign in with the Hub account when prompted. Only a session token is optionally saved in Keychain for the exact origin. The Hub sets the session lifetime. Switching leaves remembered sessions available. Sign Out and Forget tries to remove the local login and end the Hub session. Companion reports Keychain failures and warns if the Hub does not confirm sign-out.

- Use the sidebar to browse. Only Start, All Off, remote keys and send buttons on a device page operate equipment. The sequence switch displays steps. Neither preview nor selection executes a sequence.
- Command-1 shows the live remote, Command-2 opens the pinnable remote, Command-3 shows handsets, Command-R refreshes and Command-K switches Hubs. Click a remote key or focus the pad to enable arrows, Return, Delete, Space, P, H, M, minus and equals for navigation, selection, back, play, pause, home, mute and volume.
- The remote prefers the first paired handset with a screen and otherwise the first paired slot. Hover over keys to check destinations. Operators and Hubs without an accessible map use command matching. The compact window follows the running activity.
- Administrators can edit or use Command-N to create an activity. Drafts are in memory. Save to Hub (Command-S) reads the latest configuration before writing. A conflicting edit keeps the draft open. Discard and refresh before rebuilding it. This check cannot prevent changes between the read and write. After an ambiguous network failure, refresh and check the Hub before retrying a creation.
- Handsets shows RF and Bluetooth status where supported. PS3 pairing requires compatible Hub firmware and a separate confirmation. Configuration writes do not push handset firmware or sync hardware.

Harmony-NG by iranl and contributors. MIT license in the repository and app bundle. Credits to Ripthulhu for the foundational Harmony Hub research. See the [project acknowledgements](../../README.md#license--legal-information).
