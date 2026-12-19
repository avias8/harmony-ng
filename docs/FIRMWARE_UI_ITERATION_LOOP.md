# High-Speed Firmware UI Iteration Loop

Harmony-NG ships an offline, pixel-accurate **build → render → hit-test → live hot-swap** loop for the touchscreen remote firmware (`payload/source/remote/*.c`, `240×320` RGB565 portrait LCD). Developers and AI agents can change real C firmware drawing code, compile it into an isolated WebAssembly bundle with cached themes, verify all 10 screens and real touch hit-tests, and hot-swap a live browser tab showing **real Harmony Elite and Harmony Ultimate product photos** — without flashing hardware, touching a Hub, or rebuilding theme packs.

---

## Which tool should I use?

| Tool | Location | Best for | Speed / Scope |
| --- | --- | --- | --- |
| **`iterate.mjs`** | `tools/remote_simulator/iterate.mjs` | **Default loop for UI work.** One command compiles C firmware (with cached themes), runs 10 interactive Theatre Hub scenarios, asserts real Hero device-row touch hit-testing, exports `2×` PNGs + `contact_sheet.png` + `report.json` pixel diffs, and **hot-swaps any live browser session**. | ~20 s cold Docker build (0 s when reusing a build ID), 10 interactive screens + diffs |
| **`server.mjs`** | `tools/remote_simulator/server.mjs` | **Interactive browser lab.** Click real physical/capacitive buttons and touch the `240×320` LCD overlaid on real Harmony Elite (`/elite.png`) and Harmony Ultimate (`/ultimate.png`) product photos, switch fixtures (`theatre` / `five`), toggle Now Playing presets, pause/step frames, and compare builds side-by-side. | Real-time (`28 ms` frame slots, `32 ms` browser poll) |
| **`hng-sim-mcp`** | `tools/remote_simulator/src/main.rs` | **Interactive MCP agent control.** Deterministic manual clock, frame-by-frame transition inspection, fault injection (`lose_ack`, `fail_pan`, `miss_next`, `battery`, `latency_ms`, `now_playing`), RF report inspection, and A/B orange pixel diff panels (`hng_sim_compare`). | Private stdio worker or `--attach <INSTANCE_UUID>` |
| **`remote_render`** | `tools/remote_render/build.sh` | **Single-frame static CLI, SVG rasterizer & `.faa` font builder.** Quick static renders, keyword contact sheets, and theme asset compilation (`build_theme.py`). | ~1–2 s native build, no event loop or touch state |

For physical-hardware safety rules see [`.agents/rules/embedded_devices.md`](../.agents/rules/embedded_devices.md). For visual craft standards and motion budgets see [`REMOTE_TOUCH_UI.md`](REMOTE_TOUCH_UI.md). For the underlying simulator contract and MCP schema see [`REMOTE_SIMULATOR.md`](REMOTE_SIMULATOR.md) and [`tools/remote_simulator/README.md`](../tools/remote_simulator/README.md).

---

## How it works

```mermaid
flowchart TD
    SRC["payload/source/remote/*.c<br/>(uncommitted worktree changes)"] --> BUILD["build.mjs<br/>(--pull=never --network=none)"]
    CACHE["builds/&lt;prev&gt;/data/themes<br/>(USE_THEME_CACHE=1)"] --> BUILD
    BUILD --> BUNDLE["builds/ui-XX/<br/>firmware.js + data/ + manifest.json"]
    BUNDLE --> ITER["iterate.mjs"]
    ITER --> MATRIX["Headless Runtime<br/>10 Theatre Hub scenarios<br/>+ 6 real tap hit-tests"]
    MATRIX --> ART["&lt;OUT_DIR&gt;/ui-XX/<br/>01..10.png (2x 480x640)<br/>contact_sheet.png + report.json"]
    ITER -->|"builds/server.json IPC pipe<br/>(hng_sim_reset build_id)"| SRV["server.mjs<br/>(SIM_PORT=55090)"]
    SRV -->|"32 ms watch poll"| UI["Browser tab<br/>Real Elite / Ultimate photo<br/>+ live 240x320 canvas"]
```

- **Real C firmware, zero duplicate UI logic.** `build.sh` compiles `payload/source/remote/*.c` directly with Emscripten (`emscripten/emsdk:6.0.13`) into an isolated `SINGLE_FILE=1` WASM module. Each session gets its own MEMFS and memory space.
- **Automatic theme caching.** `build.mjs` hashes `remote/themes` and `build/vendor/theme-sources`. Whenever a completed build in `builds/` shares the same `themes_source` hash (or falls back to `m2`), it mounts that directory read-only and skips `build_theme.py` (`USE_THEME_CACHE=1`), cutting build overhead dramatically.
- **Immutable build snapshots.** Once written, `builds/<id>/manifest.json` pins digests of `source`, `adapter`, `themes_source`, `assets`, and `firmware`. Both `server.mjs` and `hng-sim-mcp` verify those hashes before launching a session so you never accidentally preview stale code.
- **Zero-restart live hot-swap.** `server.mjs` writes its active loopback metadata (`port`, `url`, `token`, `instance`, `pid`) to gitignored `builds/server.json`. Whenever `iterate.mjs` finishes a build, it connects to the local IPC pipe, lists every active session, calls `hng_sim_reset` with the new `build_id`, replays the running activity, and re-injects its `now_playing` metadata. The browser refreshes `builds` automatically via `watch` and swaps the LCD in-place.

---

## Prerequisites

- **Node.js 24+** (uses built-in `node:http`, `node:net`, `node:zlib` — no `npm install` needed to run the simulator or `iterate.mjs`).
- **Docker** with Linux containers and the local image `emscripten/emsdk:6.0.13`.
- **Git** and **tar** (for `build.mjs`).
- Optional: **Rust toolchain** (offline cached `Cargo.lock`) only if rebuilding `target/debug/hng-sim-mcp`.
- No physical Hub, remote, USB device, SSH key, or internet access is required after the Docker image and `build/vendor/theme-sources` are present.

> **Disk-space tip:** On machines with a small workspace drive, set `HNG_SIM_OUT` or pass `--out <DIR>` pointing to a larger scratch disk (for example `export HNG_SIM_OUT=/path/to/scratch/sim-loop`). If unset, `iterate.mjs` writes to `<os.tmpdir()>/hng-sim-loop`.

---

## The 4 Core Workflows

### 1. Human + AI Live Co-Design Loop

Start the persistent photo-shell simulator once:

```sh
cd tools/remote_simulator
SIM_PORT=55090 node server.mjs ui-01
```

Open the exact printed loopback URL (`http://127.0.0.1:55090/#<TOKEN>`) — keep `127.0.0.1` and the `#<TOKEN>` fragment intact, because `server.mjs` rejects `localhost` and missing tokens with HTTP 403.

In the left sidebar:
1. Open **New session**.
2. Choose **Model** (`Ultimate` or `Elite`), **Fixture** (`Theatre Hub (Watch Apple TV)` or `Sample Five Activities`), **Theme** (`Light`, `Dark`, `Dusk`, `Aurora`, `Tide`, `Colourful`, `Classic`), **Layout** (`Grid`, `List`, `Carousel`), and **Text** (`large`, `normal`, `xlarge`).
3. Click **Start session**, tap **Watch Apple TV** twice to start it, and click any preset under **Now Playing** (`Severance · Playing`, `LOTR 2-Line · Paused`, `Dune · Max`, `F1 Live · Loading`, `Clear / Idle`).

Now edit `payload/source/remote/*.c` and run:

```sh
node iterate.mjs --out <OUT_DIR>
```

Every run builds `ui-02`, `ui-03`, ..., writes a fresh contact sheet and diff report, and **hot-swaps the open browser tab automatically** with your active activity and Now Playing track preserved inside the real handset photo.

> **Important:** Do **not** kill a running `server.mjs` between edits — `iterate.mjs` hot-swaps live sessions in-place.

### 2. Autonomous AI Adversarial UI Polish Loop

When an AI agent iterates on remote UI quality without waiting for manual clicks:

1. **Baseline:** Inspect the latest `<OUT_DIR>/<prev_id>/contact_sheet.png` (and any individual `2×` `480×640` PNGs) plus `report.json`. Write down specific visual flaws (alignment, contrast, wrapping, icon sizing, boxiness, RGB565 banding, arm's-length legibility).
2. **Edit:** Make focused changes in `payload/source/remote/*.c`.
3. **Build & Verify:** Run `node iterate.mjs --out <OUT_DIR>`.
4. **Gate:** Check:
   - exit code is `0` and `hit_tests_passed: true` in `report.json`;
   - zero new compiler warnings in edited files;
   - `diff_vs_prev` confirms only intended screens changed;
   - visually inspect **`contact_sheet.png` and every affected `2×` PNG** (plus the real-bezel browser screenshot when calibrating arm's-length hierarchy).
5. **Final regression check:** Run `node test.mjs` from `tools/remote_simulator/` and `git diff --check` from the repo root before committing.

### 3. MCP Agent Frame-by-Frame & Fault-Injection Loop

Use `hng-sim-mcp` when an agent needs deterministic frame stepping, motion interruption checks, or fault injection:

- **Private isolated runtime:** `tools/remote_simulator/target/debug/hng-sim-mcp`
- **Attach to the user's visible browser session:** `tools/remote_simulator/target/debug/hng-sim-mcp --attach <INSTANCE_UUID>` (UUID printed by `server.mjs` and stored in `builds/server.json`)

Key tools for UI iteration:

| Tool | Example arguments | Purpose |
| --- | --- | --- |
| `hng_sim_catalog` | `{}` | Lists available build IDs, themes, fixtures (`five`, `theatre`), models, and fidelity limits |
| `hng_sim_start` | `{"build_id":"ui-01","model":"Ultimate","fixture":"theatre","clock_mode":"manual","options":{"theme":"light","font":"large","layout":"grid"}}` | Start an isolated deterministic session |
| `hng_sim_inject` | `{"session_id":"...","change":{"now_playing":{"state":"playing","device_id":"8","title":"Severance","artist":"S2E4 · Woe's Hollow","app":"Apple TV","elapsed_s":1340,"duration_s":2940}}}` | Inject live Now Playing state (or `state: "stopped"` to clear) |
| `hng_sim_input` | `{"session_id":"...","events":[{"type":"tap","x":120,"y":247}]}` | Send native LCD taps/swipes or physical/capacitive keys |
| `hng_sim_advance` | `{"session_id":"...","frames":1}` or `{"until":"idle","budget_ms":2500}` | Step `28 ms` frame slots or settle animations |
| `hng_sim_capture` | `{"session_id":"...","surface":"lcd"}` | Return native `240×320` PNG + SHA-256 without advancing time |
| `hng_sim_reset` | `{"session_id":"...","build_id":"ui-02","fixture":"theatre","options":{"theme":"dark"}}` | Hot-swap a session onto a new build ID / fixture / theme |
| `hng_sim_compare` | `{"session_id":"...","scenario_id":"apple-v1","other_build_id":"ui-01"}` | Side-by-side `720×320` A/B/orange-diff PNG + changed pixel rectangles |

### 4. Authoring Fixtures & Now Playing Presets

Two built-in fixtures live in `tools/remote_simulator/`:

- **`five`** (`fixture.json`): The classic five-activity acceptance fixture (`Apple TV`, `Shield TV`, `DVR`, `Sonos Lounge`, `DAB Radio`) with `Denon AVR-X1800H`, `Studio receiver`, `Cinema display`, and `Apple TV`. Used by `test.mjs` and `apple-v1`.
- **`theatre`** (`fixture-theatre.json`): Real-world theatre layout exercising Hero mode (0 `screen_buttons`), 4-device overflow, custom `screen_buttons` (`FULL` / `HALF` / `THIRD` widths), and per-device commands:
  - Activity `"2"` — `Watch Apple TV` (3 devices: `BenQ Projector`, `Apple TV (network)`, `Reciever`, 0 `screen_buttons`)
  - Activity `"9"` — `Cinema 4-Device` (4 devices, 0 `screen_buttons`)
  - Activity `"4"` — `Custom Controls` (3 devices, 9 explicit `screen_buttons` mixing `width` `0`/`1`/`2`)
  - Devices: `"5"` `BenQ Projector`, `"8"` `Apple TV (network)`, `"4"` `Reciever`, `"7"` `Matter buttons`

To add a new button or device in `fixture-theatre.json`, use the exact keys parsed by `load_rf_config()` in `payload/source/remote/remote_config.c`:

- Activities: `id`, `name`, `icon`, `devs` (array of 0-based indices into `devices`), `ui_flags`
- Devices: `id`, `name`, `icon`, `commands` (array of command strings)
- Buttons: `ctx` (`"-1"` for global hard keys, else activity `id`), `ctype` (`0` hard key, `1` screen button, `2` favorite), `atype` (`1` device cmd, `2` start, `3` stop), `bidx` (0-based button index — **not** `idx`), `label`, optional `width` (`0` full, `1` half, `2` third), `icon_only`, `confirm`

Sidebar Now Playing presets live in `NP_PRESETS` inside `tools/remote_simulator/ui.js`.

---

## `iterate.mjs` Reference

```sh
cd tools/remote_simulator
node iterate.mjs [build_id] [--out <DIR>] [--no-hotswap]
```

| Option / Env | Default | Behavior |
| --- | --- | --- |
| `[build_id]` | Auto-increment `ui-01`, `ui-02`, ... | Build snapshot name under `tools/remote_simulator/builds/<id>/`. If `manifest.json` already exists, reuses the immutable snapshot without rebuilding. |
| `--out <DIR>` | `$HNG_SIM_OUT` or `<tmpdir>/hng-sim-loop` | Output directory receiving `<build_id>/01..10.png`, `.rgb565`, `contact_sheet.png`, and `report.json`. |
| `--no-hotswap` | Off (hot-swap enabled) | Skip connecting to `builds/server.json` (useful in CI or batch runs). |
| `HNG_SIM_OUT` | `<tmpdir>/hng-sim-loop` | Environment-variable default for `--out`. |

### The 10-screen interactive matrix

| # | Output file | Model | Theme | Font | Activity | State |
| --- | --- | --- | --- | --- | --- | --- |
| 01 | `01_theatre_light_large_playing.png` | Ultimate | `light` | `large` | `Watch Apple TV` (`"2"`) | Playing (`Severance`, `22:20 / 49:00`) + 3 tap hit-tests |
| 02 | `02_theatre_light_large_long2line.png` | Ultimate | `light` | `large` | `Watch Apple TV` (`"2"`) | Paused (2-line title, `1:20:12 / 3:48:00`) |
| 03 | `03_theatre_light_large_idle.png` | Ultimate | `light` | `large` | `Watch Apple TV` (`"2"`) | Idle (standard Hero) + 3 tap hit-tests |
| 04 | `04_theatre_dark_playing.png` | Elite | `dark` | `normal` | `Watch Apple TV` (`"2"`) | Playing (`Severance`) |
| 05 | `05_theatre_dark_4devs_xlarge.png` | Elite | `dark` | `xlarge` | `Cinema 4-Device` (`"9"`) | Paused (`Dune: Part Two`, dedup `artist == app`, 4 devs) |
| 06 | `06_theatre_original_playing.png` | Elite | `classic` | `normal` | `Watch Apple TV` (`"2"`) | Playing (`STOCK_FOOTER_Y = 292`, `flat_rows = true`) |
| 07 | `07_theatre_dusk_loading.png` | Ultimate | `dusk` | `normal` | `Watch Apple TV` (`"2"`) | Loading (`duration_s: 0`, `Buffering...`) |
| 08 | `08_controls_grid_light.png` | Ultimate | `light` | `large` | `Custom Controls` (`"4"`) | 9 `screen_buttons` + paused compact strip |
| 09 | `09_controls_grid_dark.png` | Elite | `dark` | `normal` | `Custom Controls` (`"4"`) | 9 `screen_buttons` + playing compact strip |
| 10 | `10_device_browser_light.png` | Ultimate | `light` | `large` | `Apple TV (network)` (`"8"`) | Reached via **real tap** on device row 1 |

`report.json` records `build_id`, `prev_build`, `build_ms`, `out_dir`, `contact_sheet`, `hit_tests_passed`, `hit_tests` (per-row `y`, `view`, `device`, `pass`), `hot_swap`, and `screens` (`raw_sha256`, `diff_vs_prev` pixel count).

---

## Real Photo Shells

`server.mjs` serves the repository's existing product photos directly (no external network requests):

| Model | Served route | Source asset | Photo size | Base width | LCD overlay (`left`, `top`, `width`, `height`) |
| --- | --- | --- | --- | --- | --- |
| **Harmony Elite** | `/elite.png` | `app/gpui-ios/assets/products/harmony-elite.png` | `160×515` | `388 px` | `18.125%`, `9.32%`, `61.875%`, `25.63%` |
| **Harmony Ultimate** | `/ultimate.png` | `app/gpui-ios/assets/products/harmony-ultimate.png` | `152×503` | `365 px` | `17.105%`, `25.05%`, `65.79%`, `26.44%` |

Every physical and capacitive button has a calibrated transparent `<button class="hit" data-key="...">` overlay (in `ELITE_BUTTONS` / `ULTIMATE_BUTTONS` inside `tools/remote_simulator/ui.js`) that illuminates softly on hover/press. Use the toolbar modes:
- **Fit:** Full real-photo remote scaled to viewport height.
- **1× LCD:** Native `240×320` LCD inside full-scale chassis.
- **2× LCD:** Bezel hidden, crisp `480×640` pixel-peeping canvas.
- **Save LCD ↓:** Downloads the raw presented `240×320` RGB565 frame as PNG.

---

## Automated Accelerators & Verification Gates

Run from `tools/remote_simulator/`:

```bash
node test.mjs                                           # Full v1 MCP, determinism, transitions, matrix & fault suite
node test-improvements.mjs m2 --out <OUT_DIR>           # End-to-end test of all 10 accelerators + agent inbox
node checks.mjs m2 --out <OUT_DIR>                      # Hit bounds, overlaps, contrast & real dryTap dispatch audit
node transitions.mjs m2 swipe_left --out <OUT_DIR>      # Deterministic 28 ms frame strip & ghosting check
node matrix.mjs m2 --preset all-themes --out <OUT_DIR>  # Labelled matrix contact sheet with build banners
node agent-inbox.mjs --latest                           # Read the most recent browser-submitted screen & BookmarkV1
```

## Rapid Screen-to-Agent Submission Loop

When reviewing interactively in the browser shell, submit any frame directly to your coding agent:

1. Optional: **`Alt+Drag`** (or `Shift+Drag`) on the LCD to draw a callout box around an area of interest.
2. Optional: press **`Shift+S`** to open the inline note bar and type feedback.
3. Press **`S`** (**Send to Agent**) to write native `240×320`, `2×` `480×640`, optional annotated PNG, `builds/agent_inbox/latest.png`, and `latest.md` (with build/state, RGB565 center pixel, overlapping firmware hit targets, and a reproducible `BookmarkV1` JSON block), copying a 1-line prompt snippet to the clipboard.
4. Or press **`Y`** (**Copy PNG**) to copy a crisp `2×` PNG directly to the clipboard for pasting into chat.
5. Agents can poll or watch `builds/agent_inbox/queue.jsonl` using `node agent-inbox.mjs --pending`, `--latest`, `--watch`, `--ack <id|all>`, or `--clear`.

## Harmony `240×320` RGB565 Engineering Field Guide & Pitfalls

1. **`fb_mix(from, to, amount)` takes `0..32`, NOT `0..100` or `0..255`.** Any `amount >= 32` clamps completely to `to` (see `payload/source/remote/remote_fb.h`).
2. **Legacy palette macro names are inverted on `light` theme.** `RGB_WHITE` resolves to `g_theme.pal.text` (dark charcoal on `light`!), and `RGB_BLACK` resolves to `g_theme.pal.on_accent`. Always branch light vs dark using `(g_theme.pal.bg > 0x7FFF)` instead of assuming `RGB_WHITE` is bright.
3. **Avoid tall shallow vertical gradients in RGB565.** Calling `fb_round(x, y, w, h, r, top, bottom)` with slightly different `top`/`bottom` over `100+ px` creates harsh horizontal Mach-band stripes on dark themes (5/6 bits per channel). Prefer clean flat fills, crisp open typography, or subtle `fb_light()` radial glow.
4. **`.faa` bitmap fonts do NOT contain Unicode ellipsis `…` (`U+2026`).** It renders as a missing-glyph diamond. Always use ASCII `"..."` or `fb_fit_text_aa()` / `fb_split_text()`. UTF-8 middle dot `·` (`\xC2\xB7`) is supported.
5. **Keep layout & hit-testing math single-sourced.** In `payload/source/remote/remote_ui_activity.c`, `draw_activity_card()` and `activity_card_device_at()` must share the exact same `device_row_height()` and `device_rows_y()`. `iterate.mjs` enforces this with 6 real tap assertions on every run.
6. **Keep Now Playing scoped to the running activity view.** `draw_activity_card()` is also used by the Home Carousel (`VIEW_ACTIVITIES`). Only render Now Playing when `g_current_view == VIEW_DEVICES` and `strcmp(act->id, g_active_activity_id) == 0`.
7. **Reuse existing theme control icons.** Themes ship `23` control PNGs under `/data/themes/<theme>/controls/`: `back`, `down`, `fastforward`, `home`, `info`, `left`, `menu`, `mute`, `next`, `ok`, `pause`, `play`, `playpause`, `power`, `previous`, `rewind`, `right`, `search`, `stop`, `subtitles`, `up`, `volumedown`, `volumeup`. See `control_icon()` in `payload/source/remote/remote_config.c`.
8. **Layout constants vary by theme.** Modern themes (`light`, `dark`, `dusk`, `aurora`, `tide`, `colourful`) have `UI_CONTENT_Y = 38` and `activity_screen_bottom() = 306` (with `GESTURE_PULL_H = 14`). The `classic`/`original` theme sets `footer_navigation = true`, `STOCK_FOOTER_Y = 292`, and `flat_rows = true`.
