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

| Step | Screen |
|---|---|
| 1. Connect | Done: looks for the Hub on USB every second; shows its system, Wi-Fi, address and SSH key when found; explains a Hub that is busy or not allowed; Continue when found |
| 2. Wi-Fi | Done: keeps the Hub's network or joins another over USB (the code of `hng hub wifi`, stock and Harmony-NG alike); shows the Hub's 40-second test, then its address or why it failed |
| 3. Install | The screen and its seven phases are done, each with a live state and a one-line result. In the app: the network check before anything changes (`hng_core::hub::status::over_network`, read-only); this computer's key (`hng_core::owner_key`, the `harmony_owner` key the Python tools use, made when there is none); the root (`hng_core::hub::root`: it checks that the Hub on USB is the one at the address, stages Dropbear with live progress, arms the boot trigger, restarts the Hub and waits for SSH; a second try skips it when port 22 answers); the stock backup (`hng_core::hub::backup` over SSH, into `backups` of the Harmony-NG folder the app is started from, with the MB copied as it goes; the folder must be found, since the BusyBox the backup stages is in it); the switch to the Linux 6.18 system (`hng_core::hub::system`: the partition backup, the staging, the kernel write, the restart and the wait for the first boot, with what it is doing shown; a kernel write that may be incomplete gets an urgent stop that says to keep the Hub powered and try again at once); and the check at the end that Harmony-NG answers. Try again runs every phase again, and each knows its work done: a Hub answering only SSH is mid-install, a backup taken before the switch stands, a Hub on 6.18 needs no switch. The deploy runs in the app too (`hng_core::hub::deploy`, from the Harmony-NG folder, after a setup backup into `backups`, with the file being copied shown); "Start fresh" leaves the Logitech setup out. With "Keep", a Hub that holds a Logitech setup is deployed, then the app stops at "Almost done" with the command that brings that setup in (`deploy_hub.py <addr> --skip-kernel-check`, `build/deploy_hub.py` in a checkout, with a Copy button), since its conversion is not ported; Try again after it runs to the end. The root, the backup, the switch and the deploy are not yet tried from the app on a stock Hub |
| 4. Done | Done: the version, address and web UI, and a button that opens it |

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

Settings for trying it and for pictures of it:

| Variable | Effect |
|---|---|
| `HNG_SIMULATE=1` | A made-up Hub in place of USB: stock firmware without Wi-Fi, joins any network but one with "5G" in its name |
| `HNG_DEMO=<state>` | With `HNG_SIMULATE=1` only: opens on `wifi`, `wifi-filled`, `wifi-connecting`, `connect-none` (no Hub ever shows up), `wifi-failed`, `wifi-not-joined`, `wifi-joined`, `wifi-keep`, `install` (the old-setup question not answered yet), `install-fresh` ("Start fresh" picked), `install-running`, `install-switching` (the kernel being written), `install-kernel-incomplete` (the stop after a kernel write that may be incomplete), `install-deploying` (the deploy copying a file), `install-stopped` (the "Almost done" stop that brings in the Logitech setup), `done` or `done-fresh`; `install-run` presses Start and runs every simulated phase |
| `HNG_SCREENSHOT=1` | A real Hub's Wi-Fi name is drawn as "MyHomeWiFi" |

Needs the current stable Rust; on Windows the MSVC toolchain and the Windows SDK, on macOS
Xcode. On Linux GPUI also builds (with the X11 and Wayland development libraries) and the app
needs the udev rule of `docs/FIRST_INSTALL_HUB.md` to reach the Hub, but Linux is not a target
of the installer yet.
