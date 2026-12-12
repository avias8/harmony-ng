# Harmony-NG Setup (desktop)

The installer people open on Windows or macOS: it finds the Hub on USB and walks through the
install one screen at a time, with no Python and no terminal. It is milestone M4 of
[`docs/APP_TOOLS_DESIGN.md`](../../docs/APP_TOOLS_DESIGN.md), written in Rust with
[GPUI](https://gpui.rs/) (the UI framework of the Zed editor).

## Why GPUI

- **One language with the Hub code.** The screens call `hng-core`, the code of the `hng`
  command-line tool, in the same program: a progress bar for a flash write is a callback, not a
  stream of events between two processes.
- **The same look on every system.** GPUI draws everything on the GPU (Metal on macOS, DirectX
  on Windows) instead of using each system's web view.
- **The design is `docs/UI_DESIGN.md`.** Its colour tokens are in `src/theme.rs`; the type
  sizes, radii and the wizard (top bar with "Step n of m", one segment per step, one question
  per screen) follow its sections 4, 5 and 10.2. Animations honour the system's "reduce motion"
  setting (GPUI does this for every animation).

GPUI is before 1.0 and changes between releases, so the version is pinned (`gpui` and
`gpui_platform` 0.3). GPUI Kit's components are not used: they depend on another GPUI package
(`gpui-pre`), and the installer's components are few and drawn to the design above.

## Status

The app opens on a start screen: install Harmony-NG on a Hub (the steps below), update a Hub,
recover one, add plugins to one, or see its remotes.

| Step | Screen |
|---|---|
| 0. Start | Done: "What would you like to do?" with the four choices; the install's first step has a Back button to it |
| 1. Connect | Done: looks for the Hub on USB every second; shows its system, Wi-Fi, address and SSH key when found; explains a Hub that is busy or not allowed; Continue when found |
| 2. Wi-Fi | Done: keeps the Hub's network or joins another over USB (the code of `hng hub wifi`, stock and Harmony-NG alike); shows the Hub's 40-second test, then its address or why it failed |
| 3. Install | The screen and its seven phases are done, each with a live state and a one-line result. In the app: the network check before anything changes (`hng_core::hub::status::over_network`, read-only); this computer's key (`hng_core::owner_key`, the `harmony_owner` key the Python tools use, made when there is none); the root (`hng_core::hub::root`: it checks that the Hub on USB is the one at the address, stages Dropbear with live progress, arms the boot trigger, restarts the Hub and waits for SSH; a second try skips it when port 22 answers); the stock backup (`hng_core::hub::backup` over SSH, into `backups` of the Harmony-NG folder the app is started from, with the MB copied as it goes; the folder must be found, since the BusyBox the backup stages is in it); the switch to the Linux 6.18 system (`hng_core::hub::system`: the partition backup, the staging, the kernel write, the restart and the wait for the first boot, with what it is doing shown; a kernel write that may be incomplete gets an urgent stop that says to keep the Hub powered and try again at once); and the check at the end that Harmony-NG answers. Try again runs every phase again, and each knows its work done: a Hub answering only SSH is mid-install, a backup taken before the switch stands, a Hub on 6.18 needs no switch. The deploy runs in the app too (`hng_core::hub::deploy`, from the Harmony-NG folder, after a setup backup into `backups`, with the file being copied shown); "Start fresh" leaves the Logitech setup out; "Keep" brings it in (`hng_core::hub::stock_setup`), and the Done screen shows the devices and activities brought in and how many buttons or steps were left out, listed in `backups/setup-import-<address>.txt`. The root, the backup, the switch and the deploy are not yet tried from the app on a stock Hub |
| 4. Done | Done: the version, address and web UI, and a button that opens it; "Check your remotes" opens the remotes screen and "Add plugins? (optional)" the plugin library, for this Hub |

The Hub drawn at the left of each screen (`src/hub_art.rs`) shows what the Hub is doing, by the
colour of its light and its rim, its glow and its motion: the light breathes while the app waits for
you; sonar rings while it looks for the Hub; Wi-Fi arcs while the Hub tries a network; dots fall into
the Hub while files are copied to it and rise out of it while it is backed up; an amber comet circles
it, its glow quick, while its flash is written; its light goes out and comes back while it restarts;
green, with one burst, when it answers; rose with one shake at a stop, amber and blinking at a stop to
act on at once. A running phase's look comes from what it says it is doing (its progress line).

The update and the recovery (`src/flows.rs` for the screens, `src/maintain.rs` for the work) work
over the network, with this computer's SSH key:

| Step | Screen |
|---|---|
| 1. Hub | Done: the Hubs in this computer's SSH host key file, or an address; Continue looks at the Hub over SSH (its system, Harmony-NG's version, its MAC) |
| 2. Update | Done: the Hub's version and system against this release's, the power warning, then five phases: reach the Hub, back up its setup (`hng_core::hub::config_backup`), update its system where it differs from the release (`hng_core::hub::system::install`, then the restart and the wait), bring Harmony-NG to the release (`hng_core::hub::deploy`, its system check on) and check that it answers |
| 2. Recover | Done: the ways this Hub can have, with the backups this computer holds for it, newest first: put back a setup backup (`hng_core::hub::setup_restore`, optionally with the network settings), go back to the Logitech firmware from the partitions the switch saved (`hng_core::hub::rollback`, about 20 minutes), or put back the Logitech setup on a Hub on the Logitech firmware that answers SSH (`hng_core::hub::restore_stock`, Dropbear kept) |
| 3. Done | Done: what was done, from which backup, and the web UI when Harmony-NG answers |

The plugin library (`src/plugins.rs` for the screens and the work, `hng_core::hub::plugins` for the
Hub's REST API over the calls, checks, catalog and wording of `app/plugins`, the crate shared with
the phone app: `docs/PLUGIN_LIBRARY.md`) works over the network, with the Hub's admin account; no SSH key is needed:

| Step | Screen |
|---|---|
| 1. Hub | Done: as above; Continue reads the Hub's sign-in state (`GET /api/auth/me`) |
| 2. Plugins | Done: a Hub with its sign-in off is offered to turn it on, with an admin account made here (the Hub installs plugins only with sign-in on, since a plugin runs as root); a Hub with it on asks for the account. The session token stays in memory and the password fields are emptied once used. Then the library: the plugins built into this app (`app/plugins/plugins.json`, the Matter bridge first, its release archive pinned by SHA-256), the Hub's own marketplace, and what the Hub has that neither lists, each with Install, Update or Remove. Free space for plugins is shown, and an install that would not fit (its unpacked size and the Hub's 256 KB reserve) is stopped before anything is sent. The Hub downloads the archive itself and checks it |
| 3. Done | Done: what was installed; for the Matter bridge, how to add it in Apple Home or Google Home, with its pairing code when this computer has the Hub's SSH key (read from the bridge's log) |

The remotes screen (`src/remotes.rs` for the screen, `src/remote_art.rs` for the drawings,
`hng_core::hub::remotes` and `hng_core::hub::live` for the Hub; the remotes' layouts, the key
names and the words are in the shared crate `hng-remotes`, used by the iOS and Mac app too, spec in
`docs/REMOTES_SCREEN.md`):

| Step | Screen |
|---|---|
| 1. Hub | Done: as above; Continue reads the Hub's remotes (`GET /api/rf/status` and `/api/bt-status`) |
| 2. Remotes | Done: with sign-in on, the Hub's admin account first (the plugin library's session is used when it has one for this Hub). Then each remote the Hub knows, drawn as its kind of remote (the Harmony radio remotes, the Bluetooth remote, the PS3 Blu-ray remote): over the Hub's WebSocket (`/ws`), a key pressed on it lights on its drawing and the remote glows; a key not on the drawing is named under it. Unchecking "Listening" asks, then unpairs the remote on the Hub (by its slot for a radio remote). A Hub that knows the PS3 remote and has none shows how to pair it, and Pair. The link to the Hub comes back by itself every few seconds |

None of these has run from the app on a real Hub yet. A Hub reset to its factory state needs the
root over USB before its Logitech setup can go back: `hng hub root`, then the recovery here or
`hng hub restore-stock`.

The first screen only reads the Hub (`hng_core::hub::status::over_usb`). The one write so far is
the Wi-Fi settings, when Connect is pressed; the password leaves the screen once the Hub has
joined, and the field never copies it to the clipboard.

The text fields are GPUI's `examples/input.rs` (Apache-2.0) adapted in `src/text_field.rs`,
with a password mode: GPUI has no ready-made field.

## Build and run

A workspace of its own (`../Cargo.toml` excludes it): GPUI needs a newer Rust than the 1.85
minimum of `hng` and `hng-core`, and its 600 or so dependencies stay out of their builds and
lock file.

```sh
cd app/desktop
cargo run              # debug build, with a console for logs on Windows
cargo build --release  # target/release/harmony-ng-setup(.exe), no console window
```

### macOS

```sh
scripts/build-mac.sh                       # target/release/Harmony-NG Setup.app, signed ad hoc
scripts/build-mac.sh --into <folder>       # and copies it into a Harmony-NG folder
scripts/build-mac.sh --into <folder> --open
```

The app finds the Harmony-NG folder from inside its bundle (`Contents/MacOS` is searched up
from, as the `.exe` is on Windows), so it sits in the folder like `harmony-ng-setup.exe` does.
A downloaded app opened where it was unpacked is run by macOS from a random read-only copy (App
Translocation); `src/macos.rs` then asks the Security framework where the app really is and
names the folder to `hng-core` (`HARMONY_NG_FOLDER`, which also lets anyone name it outright).
The app logs the folder it found on stderr. On macOS it also has a menu bar: Quit (Command-Q)
and an Edit menu for the text fields. USB goes through the system HID API (`hidapi`), as on
Windows; no driver or permission prompt is needed.

The bundle is not notarized: on another Mac the first open needs right-click > Open. Signing
with a Developer ID and notarizing would remove that, and would be a step on the Apple
developer account. Checked on macOS 27 (Apple silicon): the bundle builds and launches, finds
its folder from a release folder and from the checkout, and `hng hub status --usb` answers "no
Hub found" with none plugged in. Not yet tried: a real Hub on USB from a Mac, and a translocated
copy (Gatekeeper refuses an unnotarized download without a person's click).

Settings for trying it and for pictures of it:

| Variable | Effect |
|---|---|
| `HNG_SIMULATE=1` | A made-up Hub in place of USB: stock firmware without Wi-Fi, joins any network but one with "5G" in its name |
| `HNG_DEMO=<state>` | With `HNG_SIMULATE=1` only: opens on `wifi` (the list of nearby 2.4 GHz networks after a second and a half), `wifi-pick` (a network picked in it), `wifi-pick-location` (Windows keeps the list from apps without location access), `wifi-filled`, `wifi-connecting`, `connect-none` (no Hub ever shows up), `wifi-failed`, `wifi-not-joined`, `wifi-joined`, `wifi-keep`, `install` (the old-setup question not answered yet), `install-fresh` ("Start fresh" picked), `install-running`, `install-switching` (the kernel being written), `install-kernel-incomplete` (the stop after a kernel write that may be incomplete), `install-deploying` (the deploy copying a file), `done` (the setup brought in, with buttons left out) or `done-fresh`; `install-run` presses Start and runs every simulated phase. `connect` opens the install's first step (no state opens the start screen; `start` too, and `start-unplugged` shows it with no Hub on USB). The update and the recovery: `update-hub`, `update`, `update-running`, `update-restarting` (the Hub restarting into its new system), `update-stopped` (a stop that is not urgent), `update-done`, `recover-hub`, `recover` (a setup backup chosen), `recover-firmware`, `recover-running`, `recover-done`. The plugin library: `plugins-hub`, `plugins-sign-in-off` (the offer to turn sign-in on), `plugins-turn-on-short` (a password too short), `plugins-sign-in`, `plugins`, `plugins-installing`, `plugins-no-room`, `plugins-installed` (the Matter pairing help). The remotes screen: `remotes-hub`, `remotes-sign-in`, `remotes`, `remotes-lit` (keys lit, two remotes glowing), `remotes-unpair` (the question on a remote's card), `remotes-ps3` (the Hub looking for a PS3 remote), `remotes-link-lost`, `remotes-empty`, and `remotes-live`, where the simulated remotes' keys light by themselves |
| `HNG_SCREENSHOT=1` | A real Hub's Wi-Fi name is drawn as "MyHomeWiFi" |

Needs the current stable Rust; on Windows the MSVC toolchain and the Windows SDK, on macOS
Xcode. On Linux GPUI also builds (with the X11 and Wayland development libraries) and the app
needs the udev rule of `docs/FIRST_INSTALL_HUB.md` to reach the Hub, but Linux is not a target
of the installer yet.
