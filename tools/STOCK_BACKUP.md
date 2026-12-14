# Save a Logitech stock backup without installing firmware

This is for an owner whose Hub **still runs Logitech firmware** and **already accepts their SSH key**. If a previous backup failed, leave the Hub on Logitech firmware. No USB cable, desktop app, sign-in to a website or Hub restart is needed. This script cannot create access.

The GitHub source has the new backup option. An older ZIP stays as it was. The upstream **4.0.0 Beta 3** USB script does not have this option.

## Already have a TAR?

Check the dated file on your own computer. This works offline with Python 3.10 or later. It never extracts files.

```sh
python tools/backup_stock.py --verify "path/to/stock_hub_backup_YYYYMMDD_HHMMSS.tar"
```

Use `python3` on systems where that is the Python 3 command.

## Need a fresh copy?

1. Use a trusted computer with OpenSSH, the owner key already accepted by the Hub and its trusted SSH host record. Connect to the same private network as the Hub. Use its current local IPv4 address.
2. With the existing **Beta 3** folder, [save this one Python file](https://raw.githubusercontent.com/avias8/harmony-ng/main/tools/backup_stock.py) as `tools/backup_stock.py` next to the existing `ssh_hostkeys.py`. Leave `tools/bin/busybox` in place. From the extracted folder run the following command, replacing the example address.

```sh
python tools/backup_stock.py --hub-ip 192.168.1.25 --allow-temp-tool
```

The flag allows the matching bundle's SHA-256 checked archive utility to run temporarily in the Hub's RAM if its own copy tool is missing. The script requests removal afterwards. Without that flag, it only tries existing tools. It never installs firmware, changes settings or reboots the Hub.

With the updated source tree, this command selects the same stock backup operation.

```sh
python tools/backup_hub.py --backup-only --hub-ip 192.168.1.25 --allow-temp-tool
```

The ordinary positional `backup_hub.py` command is for an installed Harmony-NG configuration. It does not copy both stock directories.

### If the check stops

- **SSH unavailable** — If the Hub just restarted, wait a minute. Check the address and try again. The script does not enroll a key, accept an unknown host key or reset a changed one. Stop if you cannot confirm the Hub's identity.
- **Choose a key** — Use `--key "path/to/your/private-owner-key"` when there is more than one existing owner key. The default trusted host file is `~/.ssh/harmony_ng_known_hosts`. Use `--known-hosts "path/to/file"` if you already keep the trusted record elsewhere.
- **Missing or mismatched tool** — Keep the matching tools folder together. Do not download random executables or disable verification.
- **Copy or verification failed** — Wait until the Hub is idle, check local disk space and retry. Use `--backup-dir "path/to/private/folder"` for a different local destination. Choose a filesystem that supports hard links, such as NTFS, APFS or ext4. Allow space for three copies. Do not proceed to installation on the strength of a partial file.

## Know what you have

The command prints the dated TAR path, an entry count, byte count and SHA-256. The default directory is `~/Harmony-NG/backups/stock-…/`, separate for each Hub. The script preserves any existing golden and latest copies. Keep the **dated** file and digest together on private storage off the Hub and outside cloud sync. Rerun `--verify` on a second copy and compare the digest.

Verification checks for complete, readable TAR entries, the end markers and non-empty files under **both** `/cache` and `/data`. It does not prove a future restore will succeed, make a full flash image or replace kernel and filesystem recovery backups. A new copy reflects the Hub as it is now.

For help, share only the redacted error message. Never upload the archive, keys, pairing data or an unredacted screenshot.
