# Hub release checks

Use a separate result sheet for each build and setup. An Ultimate One received the
4.1.2 touchscreen trial over RF, reported the new version and returned in sync.
The paired Hub stayed on 4.0.9. Hardware checks for the 4.1.2 Hub remain pending.
The earlier [64 MB reset result](BLUETOOTH_HID_CODES.md#bluetooth-after-reset) applies to 09d8a6ae5 only.

## 4.0.8 WebUI compatibility check

The 4.0.8 production WebUI ran locally in Chromium with read-only USB access to a
64 MB Harmony Hub running 4.0.6 (09d8a6a). Standby, the live connection and the
existing Bluetooth device's Remote and Commands tabs worked. The socket stayed
open throughout the test. The client reported 1006 on deliberate disconnect.
That firmware closes the socket on a client close frame in `hub_ws.c`.

The Hub had no IR equipment configured. A local browser fixture added command
names from six devices without changing the Hub. Across widths of 390, 820 and
1440 px, the panels fit and keys measured at least 44 by 44 CSS pixels. Activating
the 242 keys by keyboard at phone width produced 242 matching device and command
requests. The test intercepted every send before transmission. The disc-player
panel exposed a hover layout shift, now covered by `equipment.spec.ts`.

The Hub stayed on 4.0.6. Installation, physical IR response and a 32 MB run are
still outstanding for 4.0.8.

## Selected coverage and outstanding checks

| Area | Automated checks | What a tester still needs to establish |
| --- | --- | --- |
| Update and storage | `tests/test_update_apply.py`, `tests/test_bump_version.py` | Compare available RAM and storage on 32 MB and 64 MB Hubs before and after upgrade. Confirm configuration survives an ordinary update. |
| Reset and Bluetooth | `tests/test_kernel6_reset.py`, `tests/test_init_bt_reattach.py` | On a designated reset unit, confirm original radio defaults survive and pairings clear. Check BTstack reaches WORKING and a new pairing sends a key and moves a pointer. |
| Web delivery | `tests/test_webui_packaging.py`, `tests/test_webui_routes.py` | Open the Hub root and an old /app/ bookmark. Confirm both reach Svelte without stale chunks after upgrade. |
| Remote | `app/ui/tests/e2e/remote.spec.ts`, `a11y-text.spec.ts` in the same directory | Check a touch phone, portrait tablet and desktop with long labels, large text and dark mode. Try switch, timer, held keys, More keys and Turn off. |
| IR control panels | `app/ui/src/features/devices/equipment-panel.test.ts`, `app/ui/tests/e2e/equipment.spec.ts` | On an AVR, check discrete inputs, sound modes, volume release and zone isolation. On a projector or disc player, try picture or menu keys. Check a newly learned device, a long list and a custom layout. Verify output on the target itself. |
| Physical remotes | `tests/test_rf_keymap_long_double.c`, `tests/test_remote_power_paths.c` | Pair an Elite or Ultimate and a screenless remote. Verify key highlighting, short, long and double presses and a complete power cycle. |
| Device control | `tests/test_ir_hold.py`, `tests/test_input_switching.py`, `tests/test_bt_hid_queue.c` | Confirm an IR hold stops on release, the TV reaches the requested input, and a Bluetooth target receives keyboard and mouse input. Test installed plugins and Matter actions where configured. |

This map covers the release paths above. A project-wide review of untested features is still open.

## Test procedure

1. Record the exact commit, installed firmware and kernel, hardware class and baseline resources.
   Back up configuration and verify the original stock backup is available. Keep backups private.
2. On an authorized unit with backed-up power, upgrade normally. Check saved activities, devices,
   pairings and integrations before any reset. Run the applicable checks in the table.
3. Reserve physical resets for an explicitly approved disposable unit. Compare the names and
   checksums of the original radio defaults locally before and after reset. Record whether any
   application redeploy or recovery was needed. A restore from backup is a separate recovery test.
4. Record regressions, skipped hardware and missing evidence. For a sustained run, keep a daily log
   of reboots, failed controls and resource use on each setup. Keep tokens, addresses, backups,
   pairing data and proprietary files out of reports.

## Results template

| Date and build SHA | Hub class, kernel and previous version | Remote and targets | Check | Expected and observed behavior | Pass, fail or skipped with reason | Evidence or issue |
| --- | --- | --- | --- | --- | --- | --- |
| | | | | | | |
