Harmony Hub read-only backup check 1.0
Requires Python 3.10+ and Windows OpenSSH. Extract first and open PowerShell
in the folder containing harmony_check.py. Use your spare Hub's LAN address.

python -I -B .\harmony_check.py --hub-ip YOUR_HUB_IP --key "$HOME\.ssh\harmony_owner_ed25519" --known-hosts "$HOME\.ssh\known_hosts"

Checks one address over SSH with your existing trusted host record and key.
Fixed shell commands check directory access, metadata format, commands, mounts
and temporary helper traces. TAR samples use system files and a device node.
Archive streams are discarded or counted on the Hub. No settings are copied.
No helper upload, install, reset, deletion or trust-file change is requested.
Normal SSH activity may be logged. Only share the BEGIN through END block.
If host identity fails, stop and keep your existing trust records unchanged.
Completion means the diagnostic finished. No backup was made. Do not install.

0 means success. 1 can mean a tested condition was false. ! means suppressed
stderr. 127 often means a missing command. A dash means skipped or absent.
bb and ubb test BusyBox in /bin and /usr/bin. Stat rows give simple and full
status, field count and format. TAR rows give statuses for dev/null, etc/hosts,
etc/passwd and bin/sh, then approximate dev/null warning type and byte count
from a repeat test. Byte count alone cannot establish a usable archive.
