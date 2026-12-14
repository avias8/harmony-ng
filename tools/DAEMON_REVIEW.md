# Hub daemon review tool

Local Windows engineering workflow for the v4 4.0.2 ↔ 4.0.3 RC1 pair only.
This is separate from Setup's full Upgrade and from OTA. It requires an
existing owner OpenSSH identity, a previously verified host key, the unit's
original local recovery directory, and a remembered Setup administrator.
Use a trusted LAN. Setup's authenticated HTTP traffic may be unencrypted.

Build the guard from this checkout with
`cargo build --locked --manifest-path app/Cargo.toml -p hng-core --example verify_hub_update`.
Run `python tools/review_daemon_update.py --help` for local file arguments.
Supply the compiled guard, the private owner key path, pinned known-hosts file,
recovery directory containing mfg.bin and the exact local RC archive. Keep all
private material outside the checkout and cloud storage. A verified rolling
backup in the parent of the recovery directory must be under 30 minutes old.
The latest archive for this unit must match the live program and five state
files. Keep the original archive for rollback even after taking later backups.

The default is read-only. Only after owner approval, `--apply` stages one
verified executable. The worker targets the matching BusyBox shell and
existing init supervisor. It refuses a busy Hub or concurrent update.
The owner client checks Setup sign-in and identity before the switch and
twice after restart. Before accepting RC1 it also requires build 18f4728
and the expected lifecycle policy. No activity, plugin or account is edited.

During the pending decision, EOF, a rejected check or timeout tells the
worker to restore the old executable. This does not cover power loss,
forced worker termination or a lost final acknowledgement. On an ambiguous
result verify the running and installed hashes and the saved account before
any further action. Do not retry blindly or erase staging. If already
committed and healthy, a separate owner-approved reversion uses a fresh
backup of the current installation and `--revert` with the original
`data/harmony/bin/hub_daemon` extracted privately from the old archive.
It verifies the previous program hash and does not restore old credentials.
If either service or owner access is unavailable, stop for recovery review.

## Isolated rehearsal

Use a disposable Linux container with no network, Python 3, Bash, gcc,
static libc, procps and pidof. Mount this checkout's tools at /tools,
tools/daemon_transaction.sh at /worker.sh and tests/test_daemon_transaction.py
at /fixture.py, all read-only. Set TEST_MOCK_HUB=1 and run
`python3 -Bu /fixture.py`. For the MIPS shell variant provide qemu-mips,
the matching extracted BusyBox at /review-shell/busybox, loader and libc
in /libraries, and the library symlink map at /links.json. The synthetic
daemons exercise the transaction independently of firmware emulation.
