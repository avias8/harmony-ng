# Harmony-NG stock backup · Native-only preview 2

Use this only for your own Hub still running Logitech firmware with working
owner-key SSH access and a previously trusted SSH host record. This preview
uses archive tools already on the Hub. It uploads no files, changes no settings
and installs no firmware. It cannot clean up a previous run. No USB cable or
desktop installer is required.

## Windows

1. Extract this ZIP to a new folder. Keep your original Beta 3 folder intact.
   Open PowerShell in the new folder. You need Python 3.10 or later and OpenSSH.
   Use the same trusted computer and private LAN. Replace the example address
   and paths with your own existing values. Leave the quotes around paths.

2. Test access and archive support first.

   ```powershell
   python -I -B .\backup_stock_native.py --hub-ip 192.168.1.25 --known-hosts "C:\private\trusted-hosts" --key "C:\private\owner-key" --check-native
   ```

   If your previous command chose the right key automatically, omit the
   `--key` option and its value. Keep the same verified trusted-hosts file.
   A passed check only means a small archive probe worked. You still need to
   make and check a backup.

3. If the check passed, repeat that command without `--check-native`. Let the
   copy finish. Keep the Hub idle. On Windows the default local destination
   is `%LOCALAPPDATA%\Harmony-NG\backups\stock-…\`. For a Windows virtual
   machine, choose the Windows NTFS disk. Avoid shared Mac folders, network
   shares and cloud storage. To select another private local NTFS directory,
   append `--backup-dir "C:\private\HubBackups"`.

4. Look for a dated TAR path, **Checked /cache and /data** and a SHA-256 digest.
   Copy the dated TAR to a second private location, then verify that second
   file offline and compare the digest.

   ```powershell
   python -I -B .\backup_stock_native.py --verify "C:\private\copy\stock_hub_backup_YYYYMMDD_HHMMSS.tar"
   ```

## If anything fails

- **No working built-in archive tool.** Stop. This preview cannot make a backup
  on that Hub if its own archive tools are unavailable.
- **SSH or identity error.** Stop and check the selected Hub, current address,
  existing owner key and trusted host record. Keep host verification enabled.
- **Copy, local disk or verification failure.** No complete backup was confirmed.
  Never rely on a folder or a partial file. Keep any older backups. Do not
  install firmware on the strength of a failed check.

Share only the redacted error line. Keep keys, addresses, archive contents and
personal paths private. This tool verifies readable TAR entries, end markers
and non-empty files under both directories. It cannot prove every expected
file exists, make a full flash image or establish that restoration will work.
Testing used simulated SSH and synthetic archives. Physical stock hardware
and Parallels validation are outstanding.
