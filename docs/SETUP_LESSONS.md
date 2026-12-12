# What went wrong in a real setup, and what the setup app does about it

Two Harmony Hubs, a Harmony Ultimate and a PS3 were moved to Harmony-NG on 2026-12-10 and 11
with the Python tools, while Logitech's servers were down. This lists every failure, mis-step and
confusing moment of those two days, with its cause and what handles it now, so the setup app
(`app/desktop`) makes them non-events for someone who has never opened a terminal.

Status: **Handled** (where), **Earlier** (fixed before this list), **Open** (what to build).

## 1. Plugging in

| What happened | Cause | Status |
|---|---|---|
| The first Hub did not show on USB; after a replug it did, about 30 s later | A Hub starts up before it shows on USB; the first check came too early. A charge-only cable was the suspect | **Handled**: Connect lists what to try after 25 s without a Hub (wait, a cable that syncs a phone, a port on the computer itself, replug) |
| The Harmony Ultimate did not show on USB | Its cradle only charges, and a sleeping remote does not enumerate | **Open**: the remote's setup should say to use the port on the remote itself, wake it first, and show that port |
| The remote dropped off USB in the middle of its setup | It went to sleep | **Open**: on a timeout, say "pick up the remote to wake it" and retry |

## 2. Wi-Fi

| What happened | Cause | Status |
|---|---|---|
| The Wi-Fi write was refused (`Write at offset 0/74 ... code 0x00`) and the Python tool ended in a traceback | The stock firmware tries the network before it answers the write, and refuses it when it cannot join: a mistyped password. The same command, typed carefully, worked | **Handled**: the app and `hng` say the Hub could not join and that the password is the usual cause (`WifiError::NotJoined`); `root_hub_usb.py` says so too (branch `tools/offline-icons`). The Rust port had reported it as "no Wi-Fi setup over USB" |
| A line typed while the tool waited (possibly the password) was echoed into the terminal, and was visible in a screenshot | A terminal prompt | **Handled**: the app's password field is masked, never copied, and cleared after a join |
| A Hub on the stock firmware still had its Wi-Fi after a reset with its button | That firmware keeps its network through that reset | **Open**: say so wherever a reset is offered; the app reads the network over USB and offers to keep it |

## 3. Logitech's servers

| What happened | Cause | Status |
|---|---|---|
| The firmware check of the root tool timed out (skin 106 not listed, then skin 97 timed out) | Logitech's update service did not answer | **Handled** in the app: it does not check Logitech's firmware (a Hub on 4.15.330 rooted and installed fine). In the Python tools the service is probed once, 5 s, and every query after that returns at once (`tools/offline-icons`) |
| The remote's setup printed nothing for a long time | The same check, waiting on the same server | **Handled** in the Python tools by the same probe. **Open**: the app's remote setup must say what it waits for |

## 4. The stock icons

| What happened | Cause | Status |
|---|---|---|
| Both Hubs ended with no device and activity icons | The deploy builds `icons.tar.gz` from Logitech's remote firmware, downloaded from the server that was down; the Internet Archive has no copy | **Handled** (`tools/offline-icons`): a rooted remote's backup (`backups/remote/*.tar`, written by `setup_remote.py`) holds the same 1,348 icons; `extract-icons` takes them from there before any download, with no 7-Zip. Checked on the real backup: 2.0 MB, packed by `icon_pack.py` |
| Answering "n" to the icon question did not stick; the default "y" ran | The question read a closed standard input as "yes" | **Handled**: the deploy asks only when there is a terminal, says where the icons come from, and when there are none says the Hub works without them and how to add them later. **Open**: the app's install step offers the icons as a choice on screen |
| A pack of 913 custom activity images (73.5 MB) could not be used as the icon archive | Activities name Logitech's icon files; custom icons are limited to 16 KB each, 128, 512 KB in all | **Open**: an "activity icons" page that resizes and uploads a few chosen images |

Logitech's icons are not shipped with Harmony-NG: they are Logitech's. A user without a rooted
remote and without Logitech's server gets plain icons until one of the two is there.

## 5. Rooting and installing

| What happened | Cause | Status |
|---|---|---|
| `$env:Path` was typed into Command Prompt; 7-Zip was not on the path | Instructions written for PowerShell; a tool the Python deploy needs | **Handled**: the app runs no shell commands for the user; the icons need no 7-Zip any more |
| The kernel step needs steady power | A power cut while the kernel is written can soft-brick the Hub | **Handled**: the Install step asks for battery-backed power first |
| "Restoration failed" after a restore to stock that had worked | `reboot -f` stops the Hub before SSH sees the session end | **Earlier**: branch `fix/restore-stock-reboot-timeout` |
| Root, backup, system and deploy took four commands in two terminals | The Python tools | **Handled** in part: the app does the network check, the key and the root (with live progress), then gives the two remaining commands with Copy buttons. **Open**: port the backup, the 6.18 system and the deploy |

## 6. A second-hand Hub

| What happened | Cause | Status |
|---|---|---|
| The second Hub came with the previous owner's activities and devices, and they showed up in the smart-home app | The deploy carries the stock configuration over | **Handled**: before the install starts, the app asks whose activities the Hub should keep ("Keep them: it's my Hub" or "Start fresh"); "Start fresh" adds `--start-fresh` to the install command it gives. The deploy names the activities it brings in or leaves out, remembers a fresh start, and keeps the old setup on the Hub, unused (`--import-stock-setup` brings it in). Branch `tools/offline-icons`. **Open**: the app names the activities it found, once it reads the Hub over SSH |
| The projector needed two Off presses with a pause | The configuration from Logitech had no delay between the two | **Open**: a power sequence editor with a delay per step |

## 7. The Harmony Ultimate

| What happened | Cause | Status |
|---|---|---|
| A Windows admin prompt, then a dark screen on the remote for a while | The USB network driver install; the remote restarting | **Open**: say both are coming before they do, and that internet access is not affected |
| The remote kept showing an old device page | It keeps its own copy of the Hub's configuration | **Open**: push the configuration after every device or command change, or show "remote out of date" |
| `scp` failed; host keys failed until a dedicated `known_hosts` file was used | No SFTP server on the Hub and the remote | **Handled** in the design: the app moves files over SSH exec (`docs/APP_TOOLS_DESIGN.md` 6) |

## 8. PS3 and the BD Remote

| What happened | Cause | Status |
|---|---|---|
| Registering the Hub on the PS3 failed, with and without a PIN | The PS3 pairs a BD Remote with the legacy PIN 0000 and keeps no link key | **Earlier**: a `ps3` pairing profile (avias8/harmony-ng#1). **Open**: a "Pair a PS3" page that never asks for a PIN and shows the PS3's menu path |
| A "paired" PS3 never connected (L2CAP 0x66), and the PS3 did not find the Hub | Security level of the outgoing channels; the Hub did not answer the PS3's search | **Earlier**: avias8/harmony-ng#1 |
| The remote was paired again by accident (START + ENTER pressed again) | Unclear steps | **Open**: the pairing page says not to |
| Once paired, the D-pad did nothing | The PS3 device had no commands, its activity no key map | **Open**: adding a PS3 fills in its commands and maps the D-pad, OK, Back and Home |
| Commands sent with no activity running did nothing, and the API said ok | Bluetooth devices answer only during an activity | **Open**: say so, or start the activity first |
| BD Remote keys did nothing | They need a map for the current activity (avias8/harmony-ng#2) | **Open**: "BD Remote controls the PS3 in this activity" writes the map |

## 9. Smart home

| What happened | Cause | Status |
|---|---|---|
| The Matter bridge could not be found | IPv6 was switched off on the computer's network adapter | **Open** (harmony-matter): check it and say how to switch it on |
| Activities showed up as outlets | How the bridge exposes activities | **Open** (harmony-matter) |
| The pages for accounts and tokens were described by the wrong names | Instructions from memory | **Open**: link straight to the pages of the web UI |

## 10. Building Hub programs (contributors)

| What happened | Cause | Status |
|---|---|---|
| Programs built with the default toolchain do not run on a Hub that still has the stock C library | That Hub has uClibc 1.0.24 (2017) | **Open**: the deploy reads the Hub's C library and refuses a program built for another; build with `TOOLCHAIN_VER=2017.05` |
| A running program cannot be overwritten in place; `/data` has about 3.7 MB free | The overlay file system | **Open** in the app's deploy: upload, check, rename over, keep the old one, check the space first |
| Docker would not start; the build image missed tools; a worktree cannot be a Docker build source; a script with CRLF ends failed | Contributor setup | **Open**: ship prebuilt programs so users never need Docker |

## 11. How the work was run

- Upstream (iranl/harmony-ng) is gone: the app must not hard-code it for updates or releases.
- A pull request that mixed the remote, RF and Hub code was rejected: Hub, remote and app
  changes go in separate pull requests.
- Two sessions shared one checkout and switched its branch under each other: each works in its
  own worktree or clone.
- An automation typed into the wrong window: the app is checked from screenshots and its demo
  states (`HNG_DEMO`), never by simulated keys.
