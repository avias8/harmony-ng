# Windows Setup previews

[Windows Setup preview](../../.github/workflows/windows-setup.yml) is the **unsigned Windows x64 upgrade channel** for the avias8 fork. Its ZIP is for owners already running Harmony-NG on compatible v4 devices. It has no factory conversion, local signing certificate, private photos, MCP bundle or OTA publishing step.

## What triggers a build

| Event in avias8/harmony-ng | Result |
| --- | --- |
| Relevant push to `integration/fork-setup-v4` | Windows checks and a candidate ZIP with SHA-256 in Actions for 14 days |
| Manual run, once the workflow is on the default branch | Same candidate, never publishes |
| New `setup-vX.Y.Z-rc.N` tag on integration history | Rebuild, test, then publish a GitHub **prerelease** with that tag |
| Tag update, branch push, pull request, or failed check | No publication |

X.Y.Z is the **desktop** version from Cargo.toml and N is a positive integer. Reserve the `setup-v*` namespace for approved releases and restrict tag creation to release maintainers in repository rules. A tag push is the publication decision. Never use a firmware `v*` tag for Setup. The Windows job only reads repository contents. A separate Linux job with write access uses the checked pair without running downloaded code, verifies the tag and digest, and creates the prerelease. It never replaces a published release or marks the preview as latest.

## One-time input for each firmware version

The build downloads one public runtime archive from a dedicated GitHub prerelease on the same fork. Prepare it once per firmware version on a trusted machine from the reviewed Hub and remote archives. Keep the output outside the repository. The preparation step checks both source hashes and emits a filtered Hub inventory and the pinned remote payload. Each build independently checks every name and hash. No firmware signing key is required on GitHub.

From the repository root, with `$source` containing both reviewed firmware ZIPs and `$dest` a clean output directory, run

```powershell
python -B app/desktop/scripts/upgrade_runtime.py prepare --source $source --output $dest
```

For 4.0.2 the expected asset is `setup-runtime-v4.0.2.zip` under `setup-runtime-v4.0.2`. After explicit owner approval for this input, attach it to a non-latest prerelease with that name. Clearly label it as a build input. Never upload the source installation archives, a working Hub folder, backups or signing material in its place. Publish this input before the first workflow run. Missing or altered inputs stop the build.

## Local rehearsal

Use Windows x64, the Windows SDK, stable Rust with Clippy, Python 3.14 and PyInstaller 6.22.0. Run from the repository root. Stop on any nonzero exit. This builds without connecting to devices.

```powershell
python -B app/desktop/scripts/test_windows_release.py
python -B app/desktop/scripts/test_package_setup.py
python -B app/desktop/scripts/test_remote_update.py
python -B app/desktop/scripts/upgrade_runtime.py helper --source $dest
$env:HNG_REMOTE_SHA256 = (Get-Content app/desktop/target/upgrade-helper/sha256 -Raw).Trim()
$flags = @('--locked', '--release', '--features', 'upgrade-only', '--manifest-path', 'app/desktop/Cargo.toml')
cargo test @flags
cargo clippy @flags --all-targets -- -D warnings
cargo build @flags
python -B app/desktop/scripts/upgrade_runtime.py package --source $dest --output $download
python -B app/desktop/scripts/windows_release.py check --folder $download
```

## Release checklist

1. Confirm the input, version, support scope, license notices and test results. Check a spare compatible Hub and remote before describing a build as hardware-tested. Never include personal pairing data in a release.
2. Push the approved integration commit and review the Windows Actions run. Check the workflow came from the intended commit.
3. After the owner approves **publication**, create a new tag such as `setup-v0.2.0-rc.1` at that commit and push only that tag. Do not reuse a tag after a failed upload. Inspect any partial draft before retrying.
4. Verify both GitHub assets while signed out. Compare the public ZIP SHA-256 with its sidecar and release notes. The Pages guide shows the highest complete Setup preview available in the latest 100 public releases. The build input is never shown as a user download. The guide changes must be deployed from the default branch once.
5. An unsigned ZIP can trigger a Windows warning. The checksum detects a changed download and cannot establish a trusted publisher. Do not ask users to install a test certificate or weaken Windows protection.
