# Harmony-NG 0.50 settings backup

Use this standalone Python 3.10+ tool on your own Logitech Hub with **existing
authorized SSH access** and a previously verified host record. It never installs
firmware, uploads a utility, enrolls a key, changes host trust or starts a restore.
The computer creates a TAR locally when no built-in TAR is available.

Already using the desktop app? Choose **Set up Hub** and keep the existing
network. At **Install**, select **Back up settings**. After verification, use
**Show in File Explorer** or **Show in Finder** and choose **Stop here**.
The script below is an alternative for a computer without the desktop app.

## Check first

1. Leave the Hub on Logitech firmware. Keep it idle, powered and connected
   to your trusted local network. Confirm its private IPv4 address. The script
   uses the network and needs no USB cable.
2. Download the 0.50 settings backup ZIP and extract into a new private folder.
   On Windows under Parallels use the local C: disk, outside shared or synced
   folders. Keep all earlier backups separately. Check the ZIP's SHA-256
   against its release file.
3. Open a terminal in the new folder. Use the same **existing** trusted host
   record and owner key that already work. Replace the example address. On
   Windows PowerShell with the standard OpenSSH host file, run

   ```powershell
   python -I -B .\backup_stock_native.py --check-native --hub-ip 192.168.1.25 --known-hosts "$env:USERPROFILE\.ssh\known_hosts"
   ```

   On macOS or Linux, run

   ```sh
   python3 -I -B ./backup_stock_native.py --check-native --hub-ip 192.168.1.25 --known-hosts "$HOME/.ssh/known_hosts"
   ```

   Omit `--known-hosts` if the trusted file is already specified by
   `HARMONY_KNOWN_HOSTS` or is `~/.ssh/harmony_ng_known_hosts`. If prompted to
   choose between existing owner keys, add `--key` with the private key's
   local file **path**. Never paste a key, code or password. A mismatch is
   a reason to stop. Do not remove a host entry to get past it.

4. **Check mode saves nothing.** Compared with Native Preview 2, the check
   now tries another method when the Hub cannot make a TAR. Setup can list
   files using `find` with NUL separators or the existing shell. The fallback
   needs compatible `stat` metadata, readable regular files and `cat`. A
   successful check is not proof that every file will transfer.
5. Only if the check passes, repeat the same command **without** `--check-native`.
   Wait for the saved path, confirmation for both folders and SHA-256.
   This command ends here. Nothing installs automatically.

## Keep both files private

The default is `Harmony-NG/Backups/Logitech` under Local AppData on Windows,
Library/Application Support on macOS or your home on Linux. Each Hub has
a private subfolder. Use `--backup-dir` for a different private local disk
with hard links. Avoid network drives, FAT, cloud storage and shared folders.
Retries use new names. A `.part` file is incomplete and must never be used.

Keep the dated `.tar` and matching `.tar.sha256` together. Copy both to a
second private location. For an offline readback, provide the copied TAR's
actual path. This does not extract the archive or connect to a Hub.

```powershell
python -I -B .\backup_stock_native.py --verify "C:\Private\your-copy.tar"
```

The file name must still match its checksum line. Compare the displayed
digest to the one from the original capture. A checksum detects accidental
corruption. It does not authenticate the publisher or prove a restore.

## When to stop

Both roots must be present. The tool requires readable, nonempty settings
under `/data`. It accepts an empty `/cache` only when the Hub confirms a mounted
and empty folder before and after the copy. An offline digest check cannot
recreate that live proof. The fallback checks two inventories, file lengths,
types, permissions and ownership. It rejects links, unsupported names or
metadata, excessive sizes and changed inventories. The 128 MiB archive limit
and the fallback's 4,096-entry and 100-byte path limits favor safe failure.
This is a live file copy, not a snapshot of a changing filesystem. Leave the
Hub idle.

If neither method works, if the connection stops, or if verification fails,
keep Logitech firmware installed. You can retry without replacing prior
backups. Please report only the redacted error line and the method displayed.
Never send a backup, credentials, private path, address or pairing information.

This settings export covers `/cache` and `/data`. It is separate from firmware
partition recovery. It neither proves restoration nor authorizes installation.
A separate desktop installation performs its own identity and backup checks.
