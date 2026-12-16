# Windows Setup previews

[Windows Setup preview](../../.github/workflows/windows-setup.yml) builds the unsigned Windows x64 download for the avias8 fork.

**Logitech firmware requires existing owner access.** Setup can detect an untouched Hub by USB but cannot give the PC access. The Hub must already accept its Harmony owner key over SSH. This preview does not create keys or enable SSH. Avoid changing a Hub if you depend on a touchscreen still running Logitech software.

| Your equipment | What to choose |
| --- | --- |
| Supported Logitech Hub that accepts this PC’s owner key | **Set up Hub** over a USB data cable. Confirm the target and Wi-Fi, choose whether to import devices and activities, then review the installation. Choose **Back up settings**, open the verified file location, then **Stop here** to keep the copy. Only **Continue installation** can proceed to firmware installation. |
| Compatible v4 Hub already on Harmony-NG 4.x through 4.0.5 | **Upgrade Harmony-NG** over the same local network with the owner key. Choose **Manage a Hub** to skip firmware changes. |
| Touchscreen already on Harmony-NG | **Update a remote** with the remote’s owner key, USB networking and OpenSSH Client. Hub installation never updates a remote. |
| Companion or Smart Control | Pair and test buttons directly in **Remotes**. No touchscreen update is required. |

See the [Setup backup checkpoint](README.md#save-a-logitech-settings-copy-in-setup-050) or use the [standalone script](../../tools/STOCK_BACKUP_NATIVE.md). These steps apply to the updated Windows Setup 0.60.0 download in Preview 2. Older downloads may stop at the metadata check.

### Back up a stock Hub

Use one standard Hub on Logitech 4.15.600 (skin 97 or 106). Select the existing OpenSSH private key without the .pub suffix and the matching trusted-hosts file. Keep both files in place. Choose **Verify owner access**, then **Back up settings**. A changed identity or failed connection stops the attempt. Leave the trust records intact.

Setup tries built-in TAR, existing BusyBox TAR and local archive creation with verified file metadata. Only missing tools or metadata can prompt **Use temporary BusyBox?** Choose **Retry read-only** to check again or **Stop here** to decline. **Allow once** authorizes one transfer and execution of the verified bundled tool in Hub RAM. Keep USB and Wi-Fi connected through the removal check.

* If Setup cannot confirm RAM storage, transfer or readback, stop. Keep the Hub on Logitech firmware. For a package mismatch, check the ZIP checksum and extract the whole package again.
* If removal is uncertain, installation stays blocked. Keep any verified TAR and checksum together via **Show in File Explorer**. Use **Copy diagnostic details** for support. Share only that line.
* On success, check the backup method, entry count, size and verification result. Use **Show in File Explorer** to locate both files under the per-Hub folder in %LOCALAPPDATA%\Harmony-NG\Backups\Logitech. Keep a second private copy and choose **Stop here**. A settings backup does not establish firmware recovery or restore readiness.

The release check uses the adjacent Hub files/tools/bin/busybox and the pinned stock helper digest. Test packaging rejects a missing helper and a same-size modified copy in a disposable extraction. Hardware validation still requires a spare authorized stock Hub.

To test the packaged bytes without hardware, set `HNG_TEST_STOCK_HELPER` to the extracted `Hub files/tools/bin/busybox` path. From the repository root run `cargo test --locked --manifest-path app/Cargo.toml -p hng-core --features hng-core/remote-update-only --lib packaged_helper_round_trip -- --ignored`. This test compares the exact bytes on a simulated Hub, verifies a sample settings archive and checks the cleanup request. It never executes the helper.

Keep the ZIP contents together in a private writable folder outside cloud sync. Keep the old `Hub files/backups` directory when replacing a download. Start with a spare Hub on a trusted network. Never share keys, backups or pairing codes. Run `"Harmony-NG Setup.exe" --preview` in Command Prompt to explore with simulated hardware.

Setup includes the touchscreen updater. Keep the verified Remote files and Hub files folders beside the executable. The archive also includes instructions and the license. The Windows release job excludes host Python tools, test signatures, MCP and OTA. Eight handset images are read from the fork’s pinned iOS snapshot. See `Start Here.txt` for third-party credits. The software license does not establish image redistribution rights.

## What triggers a build

| Event in avias8/harmony-ng | Result |
| --- | --- |
| Relevant push to `main` | Windows checks and a candidate ZIP with SHA-256 in Actions for 14 days |
| Manual run, once the workflow is on the default branch | Same candidate, never publishes |
| New `setup-vX.Y.Z-rc.N` tag on integration history | Rebuild, test, then publish a GitHub **prerelease** with that tag |
| Tag update, branch push, pull request, or failed check | No publication |

X.Y.Z is the **desktop** version from Cargo.toml and N is a positive integer. Reserve the `setup-v*` namespace for approved releases and restrict tag creation to release maintainers in repository rules. A tag push is the publication decision. Never use a firmware `v*` tag for Setup. The Windows job only reads repository contents. A separate Linux job with write access uses the checked pair without running downloaded code, verifies the tag and digest, and creates the prerelease. It never replaces a published release or marks the preview as latest.

## One-time input for each firmware version

The build downloads one public runtime archive from a dedicated GitHub release on the same fork. Prepare it once per firmware version on a trusted machine from the reviewed Hub and remote archives. Keep the output outside the repository. The preparation step checks both source hashes and emits a filtered Hub inventory and the pinned remote payload. Each build independently checks every name and hash. No firmware signing key is required on GitHub.

A Hub release published only as a signed update needs its archive composed first. Put `hub_ota.tar.gz`, `manifest.json`, `manifest.json.sig` and the reviewed `harmony-hub-v4.0.2.zip` in `$source` and run `upgrade_runtime.py compose --source $source --output $source` (requires `cryptography`). It verifies the release signature, keeps the kernel, root file system and recovery tools of the reviewed archive, and prints the digest for `HUB_SHA`. Copy `hub-files.json` to `assets` after review.

From the repository root, with `$source` containing both reviewed firmware ZIPs and `$dest` a clean output directory, run

```powershell
python -B app/desktop/scripts/upgrade_runtime.py prepare --source $source --output $dest
```

The Hub and touchscreen packages have separate versions and digests. The runtime is named after its Hub version, and a Hub release never changes the touchscreen pin. For Hub 4.0.5 with touchscreen 4.0.2 the expected asset is `setup-runtime-v4.0.5.zip` under `setup-runtime-v4.0.5`. After explicit owner approval for this input, attach it to a full release with that name, published with `--latest=false`. Hubs look for updates in the latest release, so that must stay the Hub firmware. Clearly label it as a build input. Never upload the source installation archives, a working Hub folder, backups or signing material in its place. Publish this input before the first workflow run. Missing or altered inputs stop the build.

## Local rehearsal

Use Windows x64, the Windows SDK, stable Rust with Clippy, and Python 3.14. Use a full clone of `main` with full git history available (including commit `69616092`). Run from the repository root with the approved runtime in `$dest` and a private, empty output directory in `$download`. Stop on any nonzero exit. These checks use no physical equipment.

```powershell
python -B app/desktop/scripts/test_windows_release.py
python -B app/desktop/scripts/test_package_setup.py
python -B app/desktop/scripts/windows_release.py photos --folder app/desktop/target/remote-photos
$env:HNG_REMOTE_PHOTOS = (Resolve-Path app/desktop/target/remote-photos).Path
$flags = @('--locked', '--release', '--features', 'owner-setup', '--manifest-path', 'app/desktop/Cargo.toml')
cargo test --locked --manifest-path app/Cargo.toml -p hng-core -p hng-plugins -p hng-remotes -p hng-hub-account --features hng-core/remote-update-only --lib
cargo test @flags -- --skip live_scan
cargo clippy @flags --all-targets -- -D warnings
cargo build @flags
python -B app/desktop/scripts/upgrade_runtime.py package --owner-setup --source $dest --output $download
python -B app/desktop/scripts/windows_release.py check --folder $download
```

### Full Setup

The download above needs existing owner access. To build the one that also converts factory Hubs and touchscreens, like the full Mac download with the same build number, leave out the `owner-setup` feature and use `--full`. No workflow builds or publishes it.

```powershell
cargo build --locked --release --manifest-path app/desktop/Cargo.toml
python -B app/desktop/scripts/upgrade_runtime.py package --full --source $dest --output $download
python -B app/desktop/scripts/windows_release.py check --full --folder $download
```

## Release checklist

1. Confirm the input, version, support scope, license notices and test results. Check a spare compatible Hub and remote before describing a build as hardware-tested. Never include personal pairing data in a release.
2. Push the approved integration commit and review the Windows Actions run. Check the workflow came from the intended commit.
3. After the owner approves **publication**, create a new tag such as `setup-v0.60.0-rc.1` at that commit and push only that tag. Do not reuse a tag after a failed upload. Inspect any partial draft before retrying.
4. Verify both GitHub assets while signed out. Compare the public ZIP SHA-256 with its sidecar and release notes. The Pages guide shows the highest complete Setup preview available in the latest 100 public releases. The build input is never shown as a user download. The guide changes must be deployed from the default branch once.
5. An unsigned ZIP can trigger a Windows warning. The checksum detects a changed download and cannot establish a trusted publisher. Do not ask users to install a test certificate or weaken Windows protection.
