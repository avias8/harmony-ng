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
| 2. Wi-Fi | Placeholder (`hng hub wifi` has the code) |
| 3. Install | Placeholder (root, backup and install still run from the Python tools) |
| 4. Done | Placeholder |

The first screen only reads the Hub (`hng_core::hub::status::over_usb`): nothing is written.

## Build and run

A workspace of its own (`../Cargo.toml` excludes it): GPUI needs a newer Rust than the 1.85
minimum of `hng` and `hng-core`, and its 600 or so dependencies stay out of their builds and
lock file.

```sh
cd app/desktop
cargo run              # debug build, with a console for logs on Windows
cargo build --release  # target/release/harmony-ng-setup(.exe), no console window
```

Needs the current stable Rust; on Windows the MSVC toolchain and the Windows SDK, on macOS
Xcode. On Linux GPUI also builds (with the X11 and Wayland development libraries) and the app
needs the udev rule of `docs/FIRST_INSTALL_HUB.md` to reach the Hub, but Linux is not a target
of the installer yet.
