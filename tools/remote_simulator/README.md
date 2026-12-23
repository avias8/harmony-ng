# Harmony-NG remote simulator

Local firmware lab for the [simulator brief](../../docs/REMOTE_SIMULATOR.md). Works on synthetic homes. There is no discovery, enrollment, USB, serial, pairing, SSH, Hub client or device configuration in the interactive service. Use only trusted local source trees and build outputs. Treat the printed URL and attachment ID as private local capabilities. Closing the server discards the homes.

For the full AI-agent and contributor workflow guide (architecture diagram, all 4 iteration loops, real photo-shell specs, fixture authoring, and RGB565 pitfalls), see [`docs/FIRMWARE_UI_ITERATION_LOOP.md`](../../docs/FIRMWARE_UI_ITERATION_LOOP.md) and [`.agents/rules/remote_ui_iteration.md`](../../.agents/rules/remote_ui_iteration.md).

## High-speed firmware UI iteration loop (`iterate.mjs`)

After editing `payload/source/remote/*.c`, run one command from this directory:

```sh
node iterate.mjs --out <OUT_DIR>
```

Each run automatically:

1. Auto-increments a build ID (`ui-01`, `ui-02`, …) and compiles the current working tree offline via `emscripten/emsdk:6.0.13`, **reusing cached themes** (`USE_THEME_CACHE=1`) whenever a completed build in `builds/` shares the same `themes_source` hash (cutting `build_theme.py` overhead).
2. Runs 10 interactive Theatre Hub scenarios against the real C firmware using `fixture-theatre.json` (`fixture: "theatre"`), exporting `2×` (`480×640`) PNGs, raw `.rgb565` dumps, a 5×2 `contact_sheet.png`, and `report.json` (with `diff_vs_prev` pixel counts) to `<OUT_DIR>/<build_id>/` (or `$HNG_SIM_OUT`, defaulting to `<tmpdir>/hng-sim-loop`).
3. Executes **6 real touch hit-test assertions** on the Hero device rows (`BenQ Projector`, `Apple TV (network)`, `Receiver`) in both Playing and Idle modes, failing immediately if visual positions drift from `activity_card_device_at()`.
4. **Hot-swaps every live session** in a running `server.mjs` browser tab (found via gitignored `builds/server.json` IPC pipe), calling `hng_sim_reset` with the new `build_id` and replaying the active activity and `now_playing` metadata. Pass `--no-hotswap` to skip live reloading.

Keep a persistent photo-shell browser tab open on a fixed port with:

```sh
SIM_PORT=55090 node server.mjs ui-01
```

Key additions for UI iteration:

- **Real photo shells:** `server.mjs` serves `app/gpui-ios/assets/products/harmony-elite.png` (`/elite.png`, `160×515`) and `harmony-ultimate.png` (`/ultimate.png`, `152×503`) with calibrated 3:4 LCD overlays and transparent physical/capacitive button hit-boxes. `2× LCD` hides the bezel for pixel-peeping.
- **Fixtures:** `five` (`fixture.json`) and `theatre` (`fixture-theatre.json`: `Watch Apple TV` with 0 `screen_buttons`, `Cinema 4-Device` with 4 devices, and `Custom Controls` with 9 mixed-width `screen_buttons`).
- **Live Now Playing injection:** Left-sidebar presets (`Severance · Playing`, `LOTR 2-Line · Paused`, `Dune · Max`, `F1 Live · Loading`, `Clear / Idle`) or MCP `hng_sim_inject` with `{"change":{"now_playing":{"state":"playing","device_id":"8","title":"...","artist":"...","app":"...","elapsed_s":1340,"duration_s":2940}}}`.
- **Build hot-swap & dynamic catalog:** `hng_sim_reset` accepts optional `build_id`, `fixture`, and `options`, and `server.mjs` refreshes newly built bundles in the browser dropdown automatically via `watch`.

## UI Review Accelerators & Rapid Agent Submission

All additions below run purely on Node 24 standard library APIs with zero extra packages and keep `payload/source/remote/*` untouched:

| Capability | Usage / Shortcut | Module |
| --- | --- | --- |
| Focus-safe keyboard shortcuts | Press `?` (`? Keys`) for full modal sheet. Arrows/Enter/Backspace/A/D/M/E/I/G/`+`/`-`/`U`/`[`/`]`/`P`/`K`/`X` drive held hardware keys; `Space`/`.`/`;`/`C`/`O`/`Z`/`F`/`1`/`2`/`3` drive timeline & views. Ignored inside inputs/selects/dialogs. | `ui.js`, `index.html` |
| Firmware-derived hit/coord overlay | Toggle `Overlay` (`O`). Queries compiled firmware hit predicates (`probe_ui`) plus non-destructive `HEAPU8` `dryTap()` verification for overlays/group headings/pair actions; live LCD `(x,y)`, RGB565, and dispatch readout in `#hud`. | `host.c`, `firmware.mjs`, `ui.js` |
| Scenario bookmarks & session hygiene | **Bookmarks** panel saves/restores/copies/imports credential-free `BookmarkV1` JSON (`model`, `fixture`, `options`, `route`, `now_playing`, `scroll_px`). Primary shell session is pinned (`[PIN]`); `maxSessions=12` with oldest same-owner unpinned auto-eviction and **Prune test** cleanup button. | `bookmarks.mjs`, `runtime.mjs`, `server.mjs` |
| Quick route presets | Left-sidebar **Quick routes** grid (`Home`, `Hero`, `Hero + NP`, `Grid`, `Devices`, `Dev detail`, `Numpad`, `Favorites`, `Settings`, `Theme picker`) navigates via real firmware inputs and `probe()` hit discovery. | `routes.mjs` |
| Compact integer LCD view | Toolbar `Fit` (`F`), `1× LCD` (`1` = `240×320`), `2× LCD` (`2` = `480×640`), `3× LCD` (`3` = `720×960`), and **Compact** (`Z`) collapse sidebars with `image-rendering: pixelated` and zero cropping. | `style.css`, `ui.js` |
| Live compare + RGB565 heatmap | **Compare builds** defaults to `Current live view` (or `apple-v1` checkpoints) with `A \| B \| Heatmap`, `Flip A`, `Flip B`, `Heatmap`, `50% Onion`, `2× Zoom`, and `band_only` vs `structural` pixel counts. | `scenario.mjs`, `ui.js` |
| Transition frame strip | Timeline **Transition strip** or `node transitions.mjs [build_id] [action] --out <DIR>` captures deterministic `28 ms` frames, counts transient single-frame flashes/static header tears, and exports a labelled PNG strip. | `transitions.mjs`, `bitmap-font.mjs` |
| Configurable labelled matrix | `node matrix.mjs [build_id] --preset theatre-10\|all-themes\|fonts [--themes a,b] [--routes r1,r2] [--cols N] [--scale 1\|2] --out <DIR>` emits a labelled contact sheet with build/commit/source banners. | `matrix.mjs`, `bitmap-font.mjs` |
| Bounded hit & layout checks | `node checks.mjs [build_id] --out <DIR>` verifies bounds, minimum touch sizes, overlaps, RGB565 contrast, edge clipping, dead zones, and actual `dryTap()` dispatch agreement with actionable `fix_hint`s. | `checks.mjs` |
| Iterate summary & live hot-swap | `node iterate.mjs [build_id] [--out <DIR>] [--no-hotswap] [--attach <UUID>]` runs dynamic Hero hit-tests, `checks.mjs` on all 10 screens, labelled `contact_sheet.png`, `summary.md`, `report.json`, and preserves `session_id`, route, view, device, `scroll_px`, `theme`, and `now_playing` across hot-swap. | `iterate.mjs` |
| Rapid screen submission to agent | Press **`S`** (`Send to Agent`) to write `shot-NNN.png` (`2×`), `shot-NNN-native.png`, optional `shot-NNN-annotated.png`, stable `builds/agent_inbox/latest.png`, `latest.md`, and `queue.jsonl` (copies prompt snippet). **`Shift+S`** opens the note bar; **`Alt+Drag`** / **`Shift+Drag`** on `#lcd` pins a callout box; **`Y`** (`Copy PNG`) copies a crisp `2×` PNG to the clipboard. Agents inspect via `node agent-inbox.mjs --latest` / `--pending` / `--watch` / `--ack <id\|all>` / `--clear`. | `agent-inbox.mjs`, `server.mjs`, `ui.js` |

Run `node test-improvements.mjs [build_id] --out <DIR>` to verify all accelerators, inbox CLI, and ephemeral-port HTTP hot-swap end-to-end without touching production firmware.

## Build and run

From this directory, use Node 24 or newer, Git, tar and Docker with Linux containers and the local image `emscripten/emsdk:6.0.13`. The stdio adapter also needs a recent Rust toolchain with Cargo.lock dependencies cached. No npm install is required to run the simulator. On Windows the Rust MSVC toolchain needs the C++ build tools. The same commands work in a Linux shell with `./target/debug/hng-sim-mcp` as the executable.

```sh
node build.mjs ../.. m2 HEAD
cargo build --offline --locked
```

Run these once per fresh checkout. Use `node build.mjs ../.. m2` to include uncommitted firmware changes. Each ID under ignored `builds/` is immutable after success. For another trusted checkout including uncommitted changes use `node build.mjs "/path/to/checkout" candidate`. Append a Git revision to build from its archive instead. Only the simulator output tree receives files. The Docker build disables networking, mounts the selected inputs read-only, compiles the native CLI reference and packages the installed themes from vendored sources. Archive snapshots stay in the ignored build directory. Restart the service after building, then select the new ID. A firmware API change may require an adapter change. A failed build has no manifest and is never silently substituted.

| Task | Command from this directory |
| --- | --- |
| Open the lab | `node server.mjs m2` then follow the printed loopback URL including its fragment |
| Start a private stdio server | `cargo run --offline --locked --quiet` |
| Share the visible runtime | Run `target/debug/hng-sim-mcp --attach INSTANCE_UUID` with the ID printed by the lab |
| Headless acceptance | `node test.mjs` |
| Fast UI build → hit-test → contact sheet | `node iterate.mjs [build_id] [--out DIR] [--no-hotswap]` |
| Write evidence and compare to another built ID | `node test.mjs /path/to/evidence m2 candidate` |
| Browser and MCP integration | `node browser-test.mjs /path/to/evidence m2` |
| Sealed dry-run Hub exchange | `node cosim.mjs` |

See the [high-speed UI iteration loop guide](../../docs/FIRMWARE_UI_ITERATION_LOOP.md) for strict theme caching, `fixture-theatre.json`, non-secret `builds/server.json` hot-swap, and optional local handset photos (`SIM_PHOTO_DIR`).

Writing validation evidence needs `pngjs` to decode the independent CLI PNG. The browser test also needs `playwright` and a local Chrome installation (or set `SIM_BROWSER=msedge`). Use existing local modules via NODE_PATH. For a private MCP client use [the example](mcp.example.json) with the absolute path to your compiled executable. For shared access replace its empty args with `["--attach","INSTANCE_UUID"]`. No global config is needed.

## Operate a handset

Theme choices come from the selected build. Firmware with the new picker offers Dark, Light, Colourful, Aurora, Dusk, Tide and Classic. In Settings → Display → Theme, open Colour to preview swatches. Changing the theme only affects the current session. The simulated remote never writes its preferences to a physical device or a Hub.

The first Elite opens with a real-time clock. Choose **New session** for Ultimate, a second build or another theme. Select a session by its short ID. Double-tap Apple TV, wait for the switch, then swipe left. Use Pause and + Frame to inspect each transition, or Settle to finish motion. Back and Escape call the screen navigation shortcut. The handset's curved arrow sends the physical Back RF code. A and D are aliases for the two capacitive regions, shown below the Elite LCD and above the Ultimate LCD. Drag up through Devices → Denon AVR-X1800H to reach inputs. **Compare builds** runs the fixed scenario in two fresh instances and shows both LCDs and differing pixels. Save LCD captures the raw displayed frame even while the panel is dark.

The shell and all attached MCP clients use one ordered queue. Start a private manual session with the following arguments to `hng_sim_start`.

```json
{"build_id":"m2","model":"Elite","fixture":"five","seed":20261217,"clock_mode":"manual","options":{"font":"large","confirm":true}}
```

For a visible session, call `hng_sim_sessions` and choose its full session_id. To freeze the clock call `hng_sim_inject` with `{"session_id":"…","change":{"clock_mode":"manual"}}`. The following sequence assumes a fresh manual session. Include its session_id in each call. An optional expected_revision guards writes.

| Tool suffix after hng_sim_ | Additional arguments |
| --- | --- |
| capture | `{"surface":"lcd"}` |
| input | `{"events":[{"type":"tap","x":120,"y":64},{"type":"tap","x":120,"y":64}]}` |
| advance | `{"ms":900}` |
| input | `{"events":{"type":"swipe","x":208,"y":150,"to_x":31,"to_y":150,"duration_ms":128}}` |
| advance | `{"frames":3}` |
| capture | `{"surface":"visible"}` |
| input | `{"events":{"type":"key","key":"Back"}}` |
| events | `{"cursor":0,"limit":128}` |
| replay | `{"scenario_id":"apple-v1"}` |
| compare | `{"scenario_id":"apple-v1","other_build_id":"m2","other_options":{"theme":"light"}}` |
| close | `{}` |

### Protocol v1

- Discover builds, key names, models, bounds and supported checkpoint names using catalog and tools/list. [schema.mjs](schema.mjs) defines the JSON schemas. [test.mjs](test.mjs) pins their digest and verifies the SDK wire shapes. The Rust rmcp process owns one Node worker or an attachment relay. Stdout carries protocol only. Firmware printf output is suppressed. Schema errors return invalid params, execution failures return a structured tool error.
- Coordinates are native portrait LCD pixels. Events can be down, move, up, cancel, tap, swipe, key, key_down or key_up. delay_ms precedes an event. A tap lasts 56 ms, a key tap is instantaneous, and swipes expand into timestamped samples. A call accepts at most 64 events, 256 expanded actions and 10 seconds of input time. One contact and overlapping keys are supported. Repeat follows the firmware's single held key. A focus loss or disconnection releases that client's inputs. An MCP disconnect disposes of homes created by that client. Browser-owned homes survive reloads.
- Advance accepts exactly one of ms, frames or until. One frame slot is 28 ms. A slot can have zero presentations and inputs can trigger immediate presentations. Idle excludes future timeouts and periodic housekeeping. Asleep waits for blanking. A call is bounded by 60 seconds, a session by 24 simulated hours, and a process by four persistent homes. The event ring retains 1,024 entries. Reset restarts the cursor and preserves revision ordering. Captures do not tick. The raw hash covers 153,600 little-endian bytes. The PNG hash covers the returned file. Visible applies the modeled light level.
- Set options.pages to false for copying and options.physical_nav to true for the default navigation keys in every activity (config.ini `physical_nav=1`, the former Physical Button Nav switch). Builds with paced copies keep tracking the finger in either presentation mode. Inject one change per call. Supported changes include connected, lose_ack, latency_ms, fail_pan, battery, docked, screen, miss_next, clock_mode and a receiver plus input. lose_ack suppresses switch completion. miss_next drops a modeled command. A receiver is 101 or 102. Set input to unknown to clear a known input. Fault fixtures use options.icons (missing or corrupt), or options.content (mixed, empty_commands or partial).
- The deterministic scenario apple-v1 always starts fresh from the selected configuration. It uses fixed events, independent of the current session position. No random faults currently consume the recorded seed. Compare returns raw hashes, a changed-pixel bounding rectangle, differing state fields, first differing event per checkpoint, and a 720×320 PNG with A, B and an orange change mask. Browser Compare displays the selected checkpoint.

## Boundaries and provenance

C firmware supplies the renderer, theme and font code, hit tests, recognizers, lists, transition compositor, key translation and outbound report encoding. The host supplies the event loop, touch delivery, clock, MEMFS, mock presentation and scripted replies. The only clock-paced path to the LCD copies the actual framebuffer handed to fb_present. Build identity includes source contents, adapter, generated data, WASM loader, compiler and flags. The loader checks asset and module digests before creating a home.

The five-activity JSON and CSS shells are synthetic project fixtures under the repository MIT license. Shell proportions are approximate. No product photographs, personal backup or stock asset pack are included. The generated data/themes/*/LICENSES.md files accompany their assets. Theme source pins live in build/vendor/theme-sources. Logos retain their owners' trademarks.

The separate [cosim test](cosim/run.py) runs the m2 remote worker, repository CC2544 mock router, Hub RF receive and dispatch threads, and host daemon in dry-run mode. The read-only container has loopback only, disposable tmpfs and no host devices. A Unix socket is passed directly to the RF worker. The supervisor polls the daemon for settled activity and asks its RF encoder to return that ID. The remote checks the reply before releasing modeled switch completion. This test is deliberately separate from the deterministic service.

### Coverage limits

Firmware with a blocking transition loop renders into a bounded queue using a private refresh clock. Host ticks present those frames and allow interruption. This models timing and interruption on that firmware. Revisions with a transition tick use it directly. Command grouping is available only on builds with device layout tables.

- `host.c` repeats the key rules of the main loop in `remote_main.c`, which opens devices and is not compiled here. A change to those rules needs the same change in both. Charging page, key hint, Help and Sleep Timer follow them but have no test. The pairing key combination is left out. The panel fades out over the 500 ms of current firmware on every build, and lights at once.
- Key positions and Ultimate Star/Home behavior are provisional. Back is a simulator shortcut outside the physical key map. Shell fit is approximate. Capture supports LCD and visible surfaces only.
- Equipment and switch timing are simplified. Input noise, panel behavior, ARM pacing, haptics and RF reliability require separate hardware validation. No physical results are inferred.
- On builds with the picker, display preferences and the day/night schedule are session-local. Hardware setup, reset, reboot and installation actions are unavailable. Some settings panels are browse-only. Help, pairing, charging, sync, sleep timer and OTA do not implement full workflows. No RF retry or out-of-order reply model, arbitrary trace import, persistent scenario store or full remote receive loop is present.
- Additional hardware profiles, broader fault and language assertions, and multi-command daemon integration remain open. The sealed test covers one activity and one slot. Its router assumes complete reports on its stream sockets.
