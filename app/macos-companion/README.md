# Harmony-NG Companion for Mac

This is the Mac Companion: a native SwiftUI and AppKit app for macOS 14 or later. It controls activities and devices, and edits them for administrators. The [GPUI desktop app](../desktop/README.md) is the Companion for Windows and Linux, and its Mac build remains for macOS 12 and 13. This target is independent of the Setup installer. It uses the adjacent AppleHubKit package, the iOS app icon cropped to the Mac’s shape, product photographs and button measurements from this checkout. Keep the folder structure intact when building.

For Hub sign-in on Apple devices, see [Apple Password AutoFill](../apple-passwords/README.md)
for the Bitwarden URI and signing requirements. Only a signed build with the associated domain can suggest saved Hub logins.

## Install the Mac preview

- **Native SwiftUI Companion `1.0` (Apple silicon, notarized, macOS 14+):** [Download Harmony-NG Companion 1.0 for Apple silicon](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-legacy-2026-12-14/Harmony-NG-Companion-1.0-arm64.dmg) · [Release notes and checksums](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-legacy-2026-12-14)
- **Universal GPUI Companion `0.60.0` (Apple silicon + Intel `x86_64`, Developer ID signed / unnotarized, macOS 12+):** Included in [`harmony-ng-0.60.0-preview.2`](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.60.0-preview.2) alongside Mac Setup `0.60.0`.

Both native SwiftUI and universal GPUI previews support unified `1–63` `[A-Za-z0-9_.@+-]` usernames (including email addresses) and `unitID`-bound Keychain token storage across macOS Hubs. Open the disk image and drag Harmony-NG Companion to Applications. Back up your Hub configuration before trying edits.

## Build and run

From this directory, with recent Xcode command line tools and Python 3 installed, run `./build.sh` and open `build/Harmony-NG Companion.app`. The script produces a locally signed application for the build machine. Run `swift test` for the isolated loopback workflows and `swift test --package-path ../apple-shared` for the client and configuration suites.

For an unsigned local build covering Apple silicon and Intel, run `./build.sh --arch universal --unsigned`. Both Rust targets (`aarch64-apple-darwin` and `x86_64-apple-darwin`) must be installed. Use `--arch arm64` or `--arch x86_64` for one slice. Unsigned output goes to `build/unsigned/`.

To explore without hardware, run `python3 Tests/fixture.py` in a separate terminal. Then run `open -n "build/Harmony-NG Companion.app" --args -fixture`. This mode restricts connection to 127.0.0.1 on port 18189 and skips discovery, saved addresses and Keychain. The fixture cycles through the Companion home buttons. Changes live in memory until the fixture stops. Set `HNG_FIXTURE_INPUTS` to `inside` for the input format of released 4.1.9, `none` for a Hub without input switching, or `list-mismatch` or `inside-mismatch` for stored inputs that don’t match the Hub.

## Menu bar

Click the remote icon in the macOS menu bar to see the connected Hub and current activity. With the app in front, the Activities menu offers the same controls. Choose a Start action to switch immediately, or All Off to stop. Opening the menu sends nothing. Controls are disabled during editing, transitions and outages. You can reopen the main window or compact remote here. Closing the windows keeps the companion running. Quit Harmony-NG removes the icon.

The compact remote is a panel of its own. Opening it leaves the main window minimised or closed and the app you are using in front. It takes the keyboard, so the arrow keys work at once. Click another window to type there again. The pin keeps it above other windows, and it opens where you last left it.

Hubs lists the Hubs you have connected to by name. Choose another to leave this one and connect with its saved sign-in. The main window opens if that Hub needs you to sign in. The list is disabled while the companion is working or a draft is open. Forgetting a Hub also forgets its name.

Options are in this menu and in Settings (Command-comma):

- **Connect to the last Hub automatically** (on) connects when the companion starts, with or without a window. If the Hub can’t be reached, it tries again after 5, 10, 20 and 40 seconds, then every minute. It waits while you are using the Connect screen, and stops after you switch away from a Hub or when a sign-in is needed.
- **Start at login** (off) adds the companion to your login items. If macOS asks for approval, System Settings opens at Login Items.
- **Show icon in Dock** (on). Turn it off to use only the menu bar icon. The app’s own menus are then hidden too.
- **Open the main window at launch** (on). Turn it off to start with only the menu bar icon. The window still opens if there is no Hub to connect to. Open the app again while it is running to show the window.

## Device library in this checkout

Choose **Add or Manage Devices** from the + button in the toolbar. The [device library](../device-library/README.md)
can import IR profiles, find missing buttons and change activity membership. Build from this checkout to try it.

## Plugins

**Device Plugins** in the toolbar’s + menu lists what is installed and available. Choose Set Up on a running plugin to pair it and add its device. The form comes from the plugin’s own manifest, so settings and pairing differ. Expand a row to start, stop, restart, turn off or remove a plugin. Each change is confirmed first, sent once and checked against the Hub’s own list. Configure in Hub setup opens the same page on the Hub.

A device that uses a plugin has a Plugin Settings button on its page. Only the settings you change are sent, and the Hub merges them, so other settings and pairing keys stay as they are. Saved keys are never shown. These parts are read only here, because the Hub can’t change them on their own: the second plugin of a combined device, and a setting named like one of the device’s own fields. To pair an existing device again, use Hub setup.

## Everyday use

Choose a Bonjour result or enter an address. Plain host names use HTTP port 8089. Use a trusted network or a trusted HTTPS endpoint. Sign in with the Hub account when prompted. Choose Remember to save a revocable device token in Keychain for the verified Hub ID. Existing users of the old session store must sign in again. If the Hub cannot supply its ID or issue a device token, use Sign in once.

After an address change, select the Hub's factory Bonjour hostname or its uniquely resolved IPv4 address with the same scheme and port. If local name resolution fails, you may need to sign in again. Local DNS is a routing check and requires a trusted network. Companion checks the authenticated Hub ID before opening the dashboard. Switching Hubs retains saved access. Sign Out and Forget removes local access and requests revocation for the saved token. Check Hub settings if revocation cannot be confirmed.

- Text, remotes, the sidebar and sheets scale with the window. Use the View menu or Settings to choose Small, Medium or Large instead of Fit to Window. The choice is remembered and also applies to the compact remote.
- Use the sidebar to browse. Only Start, All Off, remote keys and send buttons on a device page operate equipment. What It Does on an activity shows its steps. Looking at them runs nothing. A device page lists the commands that are not on the remote beside it. Show All lists every one. Control-click a command to choose what holding its key does.
- Command-1 shows the live remote, Command-2 opens the pinnable remote, Command-3 shows handsets, Command-R refreshes (also in the Hub’s menu at the bottom of the sidebar) and Command-K switches Hubs. Click a remote key or focus the pad to enable arrows, Return, Delete, Space, P, H, M, minus and equals for navigation, selection, back, play, pause, home, mute and volume.
- The remote prefers the first paired handset with a screen and otherwise the first paired slot. Hover over keys to check destinations. Operators and Hubs without an accessible map use command matching. The compact window follows the running activity.
- Administrators can edit or use Command-N to create an activity. Drafts are in memory. Save to Hub (Command-S) reads the latest configuration before writing. A conflicting edit keeps the draft open. Choose Discard and Reload to edit the version on the Hub. This check cannot prevent changes between the read and write. After an ambiguous network failure, refresh and check the Hub before retrying a creation.
- Device settings has an Inputs section. Name the inputs, choose a command for each or set up the source menu, and tell the Hub which input is showing. Activity settings then offers an input for each device. Inputs are read-only when the Hub’s firmware doesn’t support them, when they’re stored in another firmware’s format, and for Home Assistant devices.
- While an activity is on, Help sends its start commands again. If the Hub can’t tell whether a device is on, it asks you first.
- To remove a device, use the ••• button on its page or Control-click it in the sidebar. You confirm it first. A device that an activity still uses can’t be removed.
- Each step of an activity can hold its key and wait before the next step. Use the timer button on a step to set the times, in seconds. Drag steps to change their order, or use the ••• menu.
- Handsets shows RF and Bluetooth status where supported. PS3 pairing requires compatible Hub firmware and a separate confirmation. Configuration writes do not push handset firmware or sync hardware.

Harmony-NG by iranl and contributors. MIT license in the repository and app bundle. Credits to Ripthulhu for the foundational Harmony Hub research. See the [project acknowledgements](../../README.md#license--legal-information).
