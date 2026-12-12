# Experiment: the Harmony-NG remote in Rust and GPUI

A native Rust app for iOS and macOS, drawn with [GPUI](https://github.com/zed-industries/gpui),
built to compare with the Tauri + Svelte shell in `app/shell`. Branch `spike/gpui-ios`; not part of
any build or CI.

It has the shell's three screens, one Rust code base for both systems:

- **Connect:** Hubs found over Bonjour (DNS-SD, the code from `app/shell/src/bonjour.rs`) or an
  address typed in.
- **Sign in:** the password is used once to make a personal access token, then the session is ended,
  as in `app/ui/src/lib/services/auth.ts`. The token is kept in the Keychain; the password never is.
- **Remote:** the screens of `docs/UI_DESIGN.md` 7.1 to 7.3: "Everything's off" with activity
  cards; the switch with a progress bar and each step as it runs; and the running remote, with
  device state chips, transport row, VOL and CH rockers, a D-pad with OK, Back, Home, Exit and Mute,
  and a More sheet (extra keys, colour keys, numbers, every device command). Power turns everything
  off; the activity name opens a Switch sheet. Keys go where the Hub's setup for its touchscreen
  remote sends them (`GET /api/rf-mapping` of the paired remote with a screen, `src/setup.rs`):
  the activity's own keys, then its "all activities" entry, so the phone and the Harmony Ultimate
  agree. A key the setup leaves out is guessed by the Android app's rules (`src/keypad.rs`); keys
  nothing has are dimmed. More keys starts with the activity's on-screen buttons (with their
  widths, and the second tap for those marked "confirm") and its Favourites; the number pad goes
  to the setup's number pad device. Fix it (the wrench) is the remote's Help: the Hub sends the
  activity's commands again, then asks about each device with only a power toggle.
- **Device pages** (the Ultimate's Device Browser): a row under the activity's title holds the
  activity (its icon) and each of its devices. Picking a device points the whole remote at it:
  every key uses the device's page in the Hub's map (`devices.<id>`, docs/API.md 7.6), else the
  device's own command of the key's name, as the Hub does for the Device Browser; a key the device
  lacks is dimmed. Above the keys, the page's `screen_buttons`, or else every command of the
  device (all of them in More too). The activity chip, or the device's chip again, goes back; an
  activity switch closes the page. The state the sources report is one line under the title.
- **Layout for the thumb**: the remote's controls sit at the bottom of the screen; the activity's
  favourites and on-screen buttons from the Hub's setup are chips above them (still in More too).
  The transport row is one pill like the Home group: Play a raised circle in the middle, Pause
  to its left, More muted at the end. Under the D-pad, Home leads, a large circle, with Back and Exit (Play when no device has Exit)
  against it as one group; Mute sits in the middle of the volume rocker.
- **Mac keyboard**: while the remote has focus (any mode but Keyboard), the arrows, Return (OK),
  Escape or Delete (Back), Space (Play), P (Pause), [ and ] (Rewind, Fast Forward), H (Home),
  X (Exit), M (Mute), I (Info), G (Guide), = and - (volume), Page Up and Down (channel) and the
  digits work the remote. Arrows and volume repeat while held, as on screen. Not on iOS: GPUI's
  iOS platform delivers no hardware keys (no `pressesBegan`), so an iPad keyboard does nothing.
- **Getting around**: the ☰ menu opens when the app starts. *This Hub* holds its setup
  (Activities and devices on the Hub's web page, Plugins, Help while an activity runs); *App*
  holds this phone's side (who is signed in, kept problems, Choose another Hub, Sign out). Tabs
  under the remote: *Activity* (the running remote, or the list), *Favorites* (every activity's
  favourites; one in another activity starts it, then sends), *Devices* (any device's own remote).
- **Layouts per device**: a chosen device (a chip in one sideways-scrolling row, or from Devices)
  gets a remote for its kind (`src/profiles.rs` sorts and ranks its commands,
  `src/app/device_panel.rs` lays them out). Each reads the same way: a card with what the device is,
  what a source reports and its power (On | Off, the reported one lit), then the kind's most used
  controls as even tiles, then the keypad, all above the tabs without clipping. A display: its
  inputs as one segmented row, then picture mode, HDR, light mode and the like. A disc player: disc
  menus, a transport with chapters, Pause and Stop beside the D-pad, Eject on the card. A streamer
  or tuner: apps and quick keys (Guide, DVR, Live TV, 123). Whatever does not fit is under More, a
  sheet of every command by group. A receiver's page scrolls through sound modes, sources (the
  reported one lit), levels, options, zones and a setup-menu pad, with volume and mute docked above
  the tabs.
- **Plugins** (☰ › Plugins): the desktop setup app's plugin library, in step with it:
  the same catalog file (`app/core/src/hub/plugins.json`, the Matter bridge, harmony-matter 0.3.1,
  pinned URL and SHA-256), then the Hub's marketplace, then what the Hub has that neither lists;
  Install, Update and Remove, the free-space check with the Hub's 256 KB reserve, and the desktop
  app's words (`src/plugins.rs`, `src/app/plugin_screen.rs`). The phone's admin token is the
  sign-in; a Hub with sign-in off is offered to turn it on with an admin account made here. After
  the Matter bridge, the three pairing steps; the phone has no SSH, so step 2 says where the code
  is instead of showing it.
- **Double presses**: the Hub drops a second press of the same key within 90 ms (its duplicate
  filter), so the sender holds such a repeat until 130 ms after the first: a double press of Home
  reaches the Apple TV as two presses.
- **Keys go over the live WebSocket** (`send_command` with `live`, docs/API.md 10.3) while it is
  up, without waiting for an answer, so a swipe's keys never queue behind each other's round
  trips; refusals come back as `ack` events naming the key. While it is down, keys go as
  requests (`POST /api/ir-send`) on the sender thread, as before.
- **Touchpad and Keyboard** (mode tabs under the header, docs/UI_DESIGN.md 7.3). Touchpad
  (`src/touchpad.rs`): every 64 points of swipe is one arrow along the axis the drag settled on (wobble across it is ignored), only a short fast flick coasts (at most 3 more; touching again stops it), a short
  touch is OK; it sends the activity's own arrow and OK keys, so it works with any device that
  has them, infrared or Bluetooth. Keyboard (when the activity has a device with a Bluetooth
  address): types into it as you go over the WebSocket (`bt_text`, `bt_key`, docs/API.md 10.7;
  `src/typing.rs` turns each change of the field into Backspaces and text), Return sends Enter.
  The iPhone keyboard's dictation works through it. Not possible through the Hub: real touch
  (tvOS ignores a Bluetooth mouse) and Siri; those need Apple TV's own Companion protocol.
- **Gestures** (a tab when the activity's setup binds `SwipeUp`..`Tap`): the Ultimate's gesture
  screen (docs/REMOTE.md). One touch is one key: a swipe's key goes down once the finger has gone
  44 points along one axis, is held while it stays (the Hub repeats it), and goes up at the lift;
  a tap is `Tap`. Only the Hub's setup binds these keys; nothing is guessed. Under the pad, what
  each gesture does. Not yet: a gesture key's `confirm`.
- **Problems**: every error the app shows (a key the Hub refused, a lost live link, a failed
  sign-in, connect or Help) is kept on the phone (`src/problems.rs`, the last 200, in Application
  Support) with what was asked of the Hub and the underlying error. Each error message has Copy;
  the Account sheet (and the Connect and Sign in screens, once there are any) has Copy report:
  app and system, Hub, sign-in, live link, running activity, every problem kept, and the end of
  the Hub's own log (`GET /api/logs`) when this login may read it. Nothing is sent anywhere; the
  report goes to the clipboard to paste into an issue. Tokens and passwords never appear in it. Holding VOL, CH or an arrow repeats it on
  the Hub (press, hold every 250 ms, release), and a key fires on lift, not if the finger slides
  off. The Hub is followed over its WebSocket (`src/live.rs`), with polling only while that is down
  and a "Reconnecting" banner after 2 s. Failed keys show a snackbar. Icons are the app's own SVGs.

## Build and run

GPUI pins the newest stable Rust (1.100.0, `rust-toolchain.toml`), so this crate has its own
workspace. GPUI comes from git at a fixed commit.

```sh
cargo run                                 # macOS window
scripts/build-mac.sh                      # macOS app bundle, target/release/HNG GPUI.app, signed ad hoc
scripts/build-ios.sh sim [SIMULATOR_UDID] # iOS simulator, debug
TEAM=… PROFILE=….mobileprovision IDENTITY=… DEVICE=… scripts/build-ios.sh device  # iPhone, release
cargo test
```

The device build is signed like `app/shell/scripts/ios-device-install.sh`: an existing wildcard
development profile, nothing created on the Apple developer account. Bundle id
`com.harmony.hubcontrol.gpui`, so it installs next to the Tauri app.

## Results (11 December 2026)

| Check | Result |
|---|---|
| macOS build and launch | Works (`cargo run`); `scripts/build-mac.sh` makes a signed (ad hoc) bundle that launches. Keyboard keys not yet checked in the window |
| iOS simulator, iOS 26.2 and 27.2 | Renders and runs; GPUI's own iOS example also runs on both |
| Typing in GPUI text fields with the iOS keyboard | Works: focus, caret, delete, password bullets, Return to submit |
| Real Theatre Hub (10.0.0.245) from the simulator | Reached over HTTP; `/api/auth/me` asks for sign-in; a made-up login shows the Hub's 401 as "Wrong user name or password." |
| Full flow against a fake Hub (127.0.0.1:18089) | Sign-in makes the token "Harmony-NG app (iPhone or iPad, 2026-12-11)" and ends the session; activities load; Start shows Starting… then Running; device keys send `/api/ir-send` with `live: true`; scrolling; hidden devices stay hidden |
| Keychain | The token survives a relaunch (the app opens straight on the Remote screen); Sign out deletes it on the Hub and in the Keychain |
| iPhone 15 Pro Max, iOS 27.2.1, release build | Installs and launches (process stays up). Not yet checked by a person on the phone |
| Size, iOS release | App 6.7 MB, 3.1 MB zipped. The Tauri app has only a debug build so far (24 MB zipped), so there is no fair comparison yet |
| Device layouts against the fake Hub (simulator) | Denon AVR (modes, sources with CBL/SAT lit, steppers, options, zones, setup pad, docked volume; Movie sent), Sony Blu-ray (disc menus, chapter transport; SkipForward sent), TiVo quick keys |
| Menu and tabs against the fake Hub (simulator) | Menu at launch, Favorites (TSN from off started Watch TV, then sent `Fav TSN`), Devices list and the Apple TV's own remote, the remote fitting above the tabs |
| Plugins against the fake Hub (simulator) | The list (Matter bridge not installed, Hello plugin 1.0.0 with 1.1.0 available), Install with the pairing steps, Remove with its notice, the no-room stop. Not yet: a real Hub, a Hub with sign-in off |
| Unit tests, fmt, clippy (macOS and iOS simulator) | Pass |

## What it showed

What GPUI did well here:

- The whole app is Rust: the Hub client, discovery and Keychain code could move to `hng-core` and
  be shared with the `hng` command-line tool.
- It feels native: no web view, so no WKWebView quirks such as the keyboard scroll issue in the
  shell.
- The app is small. The same code ran on macOS and iOS with only the window setup differing.

Gaps met while building it:

- **No ready-made controls.** GPUI has no text field, list or menu for apps outside Zed. The text
  field here is GPUI's own example code (about 600 lines) with a password mode added. Every control
  the Svelte app already has would need writing again.
- **Text input is young on iOS:**
  - GPUI could not mark a field as a password for iOS, so Password AutoFill did not offer saved
    passwords and the keyboard could learn what was typed. Fixed here with a GPUI change
    (`TextContentType`) on avias8/gpui, branch `ios-text-content-type`, which `Cargo.toml` now
    uses; to be proposed to zed-industries/gpui.
  - Marking the fields was not enough: GPUI shows iOS one hidden text view for whichever field
    has focus, so a saved login picked from the user name field filled only the user name. The
    same branch adds `autofill_companion`: the user name field names a password partner, GPUI
    keeps a hidden native password field beside it, and the app copies what AutoFill puts there
    into its password field. Checked in the simulator with a saved login: one pick fills both
    and signs in.
  - The Return key arrives as typed text, not a key event; the field turns it into submit.
  - Text that arrives in the same frame as a focus change is dropped: GPUI keeps the old field's
    input handler until the next frame, and that handler refuses text once its field has lost
    focus. Typing in the simulator straight after Return sent `emo-pass` for `demo-pass`. A person
    on the on-screen keyboard is too slow to hit it; a hardware keyboard might not be. The fix
    belongs in GPUI (hand the text to the newly focused field).
- **Touch is mouse-shaped.** GPUI turns a tap into mouse down and up only when the finger lifts, so
  a key cannot tell it is being held. `src/press.rs` claims the touch as it starts (GPUI's
  `TouchDragEvent`) and reports the lift and whether it was inside. An element-level press API in
  GPUI would make this unnecessary.
- **No VoiceOver.** GPUI's accessibility support (AccessKit) exists on macOS but is not wired to
  iOS, so the app is invisible to screen readers.
- **Simulator entitlements.** The Keychain needs an entitlement that the simulator reads from the
  binary itself, so `build.rs` links it in, as Xcode does.
- **Same unknowns as the shell.** Bonjour finds nothing inside any simulator app, the shell's
  included (see `app/shell/POC_NOTES.md`), so discovery still has to be confirmed on the iPhone.
- **Second interface.** The Hub's own web page still needs the Svelte interface, so a GPUI app
  means two interfaces to keep in step, translations included (this app is English only).

## Still to do on the phone

Allow Local Network when asked, check that both Hubs appear, sign in, and compare how the Remote
screen feels against the Tauri app. Unanswered: scrolling and touch on the device at 120 Hz, memory,
and launch time.
