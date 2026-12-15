# Harmony-NG Linux release audit (historical)

> **Archived Preview 1 baseline.** The handoff and checksums below describe earlier CI artifacts. Both Linux applications now use 0.60.0. For current downloads and verification use [Preview 2](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.60.0-preview.2) and its [SHA-256 manifest](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.60.0-preview.2/SHA256SUMS.txt). See the [combined](https://github.com/avias8/harmony-ng/actions/runs/49481345852) and [standalone](https://github.com/avias8/harmony-ng/actions/runs/49481365611) builds for the newer test results.

14 December 2026 · [Fork main at 74714e98](https://github.com/avias8/harmony-ng/tree/74714e988079b94e3b4d75bc043ff1e8ab5600ea)

## Version decisions

| Component | Candidate | Reference |
| --- | --- | --- |
| Linux Setup | 0.60.0 | Shares the Windows Setup Cargo package, version, shared sign-in form and verified backup code. [Windows public preview](https://github.com/avias8/harmony-ng/releases/tag/desktop-setup-0.50.0-rc.1) is still 0.50.0. |
| Linux Companion | 0.3.0 | Desktop version from app/desktop/assets/companion-version.txt. Both the standalone AppStream metadata and desktop bundle use this version. |
| iPhone and iPad Companion | 1.0.0 (18) | [Documented TestFlight baseline](https://github.com/avias8/harmony-ng/blob/74714e98/APPLE-INSTALL.md) at 26b12587. This audit used source and release records. Live App Store Connect availability was not checked. |
| Hub runtime for Setup | 4.0.2 | The Linux packager pins the runtime by SHA-256. The fork's VERSION file says 4.0.3. Do not use this bundle to downgrade a newer Hub. |

The combined Linux and standalone Companion public preview 1 downloads both contain older 0.2.0 applications. The builds below are CI artifacts for testing. They have not replaced those downloads.

## Functional comparison

| Area | Linux implementation and limits |
| --- | --- |
| Windows backup checkpoint | Setup checks the selected unit and the saved file before continuing. Linux requires a standard identified Hub for this path. The Logitech settings copy is under the XDG state directory in harmony-ng/backups/Harmony-NG/Backups/Logitech. Treat it as private. |
| Accounts | Linux Companion can remember a Hub sign-in with desktop secret storage. Linux Setup uses session access. Windows Setup can also remember a sign-in. |
| Hub and handset status | Companion shows Hub RAM and version where available, and connection and battery information when the remote supplies it. |
| Devices and remotes | Shared desktop equipment views include infrared search, network devices, remote input plugins and mapping. The native READYWARE JSON sheet is Apple-only. |
| Plugin planning | Setup offers plugin storage and memory details and fit guidance. Missing measurements cannot establish that an install will fit. |
| Matter | On Linux open Setup → Manage a Hub → Matter for the bridge offer, activity review, pairing code and Apple Home or Google Home instructions. Use Plugins for the full catalog. Standalone Companion does not provide this guided setup. |
| iOS changes after build 18 | [355d7b86](https://github.com/avias8/harmony-ng/commit/355d7b86) adds the Add Matter support card, optional plugin library and pairing guidance to iOS source. It is outside the documented build 18 baseline. Linux splits those tasks between the desktop apps. |

## Build evidence

- [Combined Ubuntu workflow](https://github.com/avias8/harmony-ng/actions/runs/49390796182) targets x86_64 and aarch64 on Ubuntu 24.04. The package version is 0.60.0~preview1. Choose one combined package per machine. It includes Companion.
- [Standalone Companion workflow](https://github.com/avias8/harmony-ng/actions/runs/49385001991) built commit fc3383e228674bffcea2545461583a12c0abdc53. Compared with 74714e98, only three Markdown files changed under app/. No standalone workflow or PS3 artwork inputs changed. This is a separate build, with Debian version 0.3.0~dev. Use it for a controller-only machine.
- Verified the standalone Actions artifact digest, four file checksums and four GitHub attestations against that exact source commit. Both Debian control records match their target architectures.
- No physical equipment, firmware, Apple distribution or public releases were changed. Physical USB, live upgrades, backup recovery and real Matter commissioning remain unverified.

## Combined package validation

Both architectures passed 576 Rust test executions including three explicit walkthroughs, plus 22 Python tests each. The default Rust runs reported ten ignored tests before the separate walkthrough step. The logs cover rejected backup retries, stale selections, changed backup files, scoped PS3 assignments, unavailable Matter targets and reversible touchscreen filtering. X11, Wayland and loopback checks passed on each runner. The combined Actions artifacts include screenshots.

The packaged version commands returned Harmony-NG Setup 0.60.0 and Harmony-NG Companion 0.3.0 on both runners. Local checks verified each downloaded Actions archive against its GitHub SHA-256, inspected both Debian control records, checked both launchers and ELF architectures, and compared each app and helper byte for byte across the Debian and portable variants. See [combined checksums](combined-SHA256SUMS.txt) and [standalone checksums](standalone-SHA256SUMS.txt).

## PC handoff

The checks above cover the existing baseline. Implementation of the remaining parity work starts on the PC. Preserve unpublished changes and use the Linux VM with fictional Hubs and an isolated test keyring.

### First pass — Linux Setup

1. Compare the shared Windows and Linux Setup flows. Start with the known remembered-access gap in `app/desktop/src/linux_vault.rs`, `account_form.rs` and `hub_login.rs`. Preserve the existing Companion scope. Give Setup a separate Secret Service scope and route profile listing, restore, account creation, sign-out and local removal through the appropriate adapter. Keep Shell excluded.
2. Run blocking keyring operations off the UI thread. Reject stale results after switching Hubs. Test locked, missing and slow storage, one-time access, expiry, offline recovery and local removal versus confirmed revocation. Never store passwords or use a plaintext fallback.
3. Verify backup, retry, cancellation, matching-unit restore and owner-authorized upgrades against the Windows workflow. Check USB permissions, discovery, RAM labels, resource estimates, Matter pairing guidance, mapping and keyboard accessibility. Keep the runtime pin until a replacement is independently verified.

### Second pass — Linux Companion

Compare with iOS changes in [355d7b86](https://github.com/avias8/harmony-ng/commit/355d7b86). Start with guided Matter setup, optional plugin browsing and READYWARE JSON import. Verify device and input plugin separation, IR and Apple TV pairing, all 51 PS3 hotspots, per-activity overrides, Matter assignments, touchscreen restoration, live status and reconnect without replay. Recheck Hub identity and administrator access before saving and read back the complete result.

### Validation and delivery

Test under X11 and Wayland. Capture fictional screenshots, report test counts and differences, and rebuild the combined and standalone packages for both architectures with fresh checksums. The attached checksum lists apply only to the linked baseline runs. Keep hardware, firmware deployment and release publication outside this review.
