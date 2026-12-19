# Remote UI & Simulator Iteration Rules

Whenever modifying `payload/source/remote/*`, `remote/themes/*`, or `tools/remote_simulator/*`:

1. **Use the fast loop:** Run `cd tools/remote_simulator && node iterate.mjs --out <OUT_DIR>` (or set `HNG_SIM_OUT`). It builds the real C firmware with cached themes, exports 10 Theatre Hub `2×` PNGs + `contact_sheet.png` + `report.json`, runs 6 real touch hit-test assertions, and hot-swaps any live `server.mjs` browser tab via `builds/server.json`.
2. **Never kill an active `server.mjs` browser lab:** Leave it running so the user watches live updates inside the real Harmony Elite / Ultimate product photo.
3. **Inspect pixels before claiming done:** Open `contact_sheet.png` and every affected `2×` PNG. Confirm `hit_tests_passed: true`, zero new compiler warnings in edited files, `node test.mjs` passes, and `git diff --check` exits `0`.
4. **Respect RGB565 & `.faa` font constraints:**
   - `fb_mix(from, to, amount)` expects `0..32` (values `>= 32` clamp to `to`).
   - Check `(g_theme.pal.bg > 0x7FFF)` for light vs dark (`RGB_WHITE` is `g_theme.pal.text`, dark charcoal on `light`).
   - Avoid tall shallow vertical RGB565 gradients (they cause horizontal Mach-banding on dark themes).
   - Never use `…` (`U+2026`); use ASCII `"..."` or `fb_fit_text_aa()`.
   - Keep `draw_activity_card()` and `activity_card_device_at()` sharing identical `ry`/`row_h` math.
   - Keep Now Playing restricted to `VIEW_DEVICES` on the active activity (never the Home Carousel).
5. **No hardcoded personal paths or private IPs** in committed simulator scripts, fixtures, or docs. Use `HNG_SIM_OUT` / `--out <DIR>` and `<HUB_IP>`.

Full guide: [`docs/FIRMWARE_UI_ITERATION_LOOP.md`](../../docs/FIRMWARE_UI_ITERATION_LOOP.md).
