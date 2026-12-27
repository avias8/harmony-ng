# Harmony-NG Desktop Setup — End-to-End Hub Installation Guide

**Set up a stock Logitech Harmony Hub with Harmony-NG visually from start to finish — no terminal, no Python scripts, and no external `ssh`/`scp` tools required.**

Harmony-NG Desktop Setup runs all Hub and touchscreen device operations in-process in pure Rust (`hng-core`): USB HID detection, optional Logitech stock firmware updates, 2.4 GHz Wi-Fi provisioning, USB SSH enablement, verified stock `/cache` & `/data` backups, Linux 6.18 system migration, Harmony-NG deployment, and Logitech device/activity import.

> [!NOTE]
> **Which Setup download should I use?**
> - **Build 35 (Unified)** ([`desktop-setup-0.63.0-build35`](https://github.com/avias8/harmony-ng/releases/tag/desktop-setup-0.63.0-build35)) is the unified Setup release across **Windows x64**, **Linux (`x86_64` & `ARM64`)**, and **macOS (`arm64` & `x86_64`, unnotarized CI preview)**. It supersedes Build 33, Build 32, Build 29, and Build 18 on Windows and Linux (notarized macOS Build 18 Universal remains available separately), adding automatic SSH host-trust resolution across `harmony_ng_known_hosts` ↔ `known_hosts` and same-`/24` DHCP relocations, clearer LAN SSH probe errors, and all Build 33 features (factory Hub first installs, previously rooted Hub resume, Pro 2400 Linux 6.18 resume, direct USB or LAN updates, [Matter pairing](PLUGIN_LIBRARY.md#pairing-help-matter) across all four home apps, and unified touchscreen remote conversion, repair, and Linux 6.18 moves).
> - **Verification status:** Build 35 passed automated CI across Windows, Linux (`x86_64` & `aarch64`), and macOS (`arm64` & `x86_64`), plus unit, clippy, bundle, smoke, and simulated checks. Live physical validation of the new host-trust auto-resolution on spare Hubs and touchscreen remotes is still recommended before converting primary devices. (Build 33 was validated live end-to-end on a Harmony Pro 2400 over Ethernet.)

---

## Before You Start

- **Cable:** A **micro-USB data cable** plugged directly into your computer (many charging cables have no data lines; avoid unpowered hubs or monitor ports).
- **Network:** A **2.4 GHz Wi-Fi** network (Harmony Hubs do not support 5 GHz). Your computer and Hub must be on the same local network with AP/client isolation disabled.
- **Power:** Keep the USB cable connected and your computer awake throughout the firmware switch.
- **Which Hub:** Setup installs the standard Harmony Hub (model O-R0004, skins `97` and `106`) on Logitech stock firmware. The **Harmony Pro 2400** has a power-only USB port. Use Ethernet with Build 33 if the Hub already accepts your owner key. See [Harmony Pro 2400 (Ethernet)](FIRST_INSTALL_HUB.md#harmony-pro-2400-ethernet) for prerequisites.
- **Remotes:** Find your remote in [Remotes](#remotes) before you start. Harmony Companion and Smart Control remotes just pair with the Hub after setup. **Touchscreen remotes** (Elite, Ultimate, Ultimate One, Ultimate Home, Touch, 950 and the Pro 2400 remote) need their own Harmony-NG software, installed over USB with **Set up a remote**. A touchscreen remote still on Logitech software stops working with the Hub once the Hub is converted.
- **After installation** check for [Hub updates](#7-update-the-hub).

### Launching Desktop Setup

Extract the entire ZIP to a new private, writable folder outside cloud sync. Keep your earlier backups.

- **Windows x64, latest (Unified)** · [Setup 0.63.0 Build 35 ZIP](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-windows-x64-unsigned.zip) · [SHA-256](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-windows-x64-unsigned.zip.sha256) · [Release notes](https://github.com/avias8/harmony-ng/releases/tag/desktop-setup-0.63.0-build35)
- **macOS Build 35 (Unified, unnotarized preview):** [`Harmony-NG-Setup-0.63.0-build35-macOS-arm64-unnotarized.zip`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-macOS-arm64-unnotarized.zip) ([SHA-256](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-macOS-arm64-unnotarized.zip.sha256)) · [`Harmony-NG-Setup-0.63.0-build35-macOS-x86_64-unnotarized.zip`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-macOS-x86_64-unnotarized.zip) ([SHA-256](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Setup-0.63.0-build35-macOS-x86_64-unnotarized.zip.sha256))
- **macOS Universal (`arm64` + `x86_64`, Build 18 notarized):** [`Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip) ([SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.63.0/Harmony-NG-Setup-0.63.0-build18-macOS-universal.zip.sha256))
- **Linux (`x86_64` & `aarch64`, Build 35 Unified):** [`harmony-ng-desktop-build35-amd64.deb`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/harmony-ng-desktop-build35-amd64.deb) · [`Harmony-NG-Linux-build35-x86_64.tar.gz`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Linux-build35-x86_64.tar.gz) · [`harmony-ng-desktop-build35-arm64.deb`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/harmony-ng-desktop-build35-arm64.deb) · [`Harmony-NG-Linux-build35-aarch64.tar.gz`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/Harmony-NG-Linux-build35-aarch64.tar.gz) ([`SHA256SUMS.txt`](https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.63.0-build35/SHA256SUMS.txt))

Or run directly from a repository checkout (with bundled `Hub files/` next to the binary or in the checkout):

```bash
# Full end-to-end Setup (supports factory/stock Hubs over USB)
cargo run --manifest-path app/desktop/Cargo.toml --bin harmony-ng-setup

# Interactive offline preview with simulated Hub (safe to explore without hardware)
cargo run --manifest-path app/desktop/Cargo.toml --bin harmony-ng-setup -- --preview
```

---

## Step-by-Step Walkthrough

### 1. Plug In Your Hub & Start Setup

Connect your Harmony Hub via micro-USB and open **Harmony-NG Setup**. Setup polls USB automatically and updates the Hub card as soon as the device finishes booting (typically 20–40 seconds after power-on).

- Once your stock Hub appears under **USB HUB**, click **Set up Hub**.
- If you already have a Harmony-NG Hub on your network, you can use **Upgrade Harmony-NG**, **Manage a Hub**, or **Set up a remote** directly from this screen.

![Harmony-NG Setup Start Screen](images/setup/01-start.png)

---

### 2. Confirm Your Hub (and Update Older Stock Firmware if Needed)

Setup reads the Hub’s firmware version, Wi-Fi network, and LAN address over USB HID. Confirm only this Hub is connected, then click **Check Wi-Fi**.

- **Older stock firmware (e.g., `4.15.330`):** If your Hub is running an older Logitech firmware than the newest official version for its skin (such as `4.15.600` for skins `97`/`106`), Setup displays an inline **Update stock firmware** card right here. Clicking it lets you **Download & update** from Logitech’s update service or **Choose .hfw2 file…** to flash a local bundle over USB HID with checksum verification before continuing.

![Step 1 — Confirm Hub over USB](images/setup/02-connect.png)

---

### 3. Connect the Hub to 2.4 GHz Wi-Fi

If your Hub is not yet on Wi-Fi (or after a factory reset), Setup scans nearby **2.4 GHz** networks so you can pick your network and enter its password over USB — no Logitech cloud or mobile app required.

- If your Hub is already connected to the right network, you can keep the existing Wi-Fi and continue immediately.
- Once connected, Setup verifies the Hub’s local IP address before moving on.

![Step 2 — Configure 2.4 GHz Wi-Fi over USB](images/setup/03-wifi.png)

---

### 4. Choose Settings Migration & Save a Verified Backup

Before any firmware is changed, choose whether to bring your existing Logitech configuration into Harmony-NG:

- **Keep my devices and activities** — imports your existing Logitech devices, IR commands, and activities automatically during deployment.
- **Start fresh without importing devices or activities** — ideal for a second-hand Hub; leaves the old Logitech setup unused.

**Using a touchscreen remote?** This screen shows a **Does your remote have a touchscreen?** card. Choose **Check a remote** first and follow [Touchscreen remotes](#touchscreen-remotes-elite-ultimate-touch-950-pro-2400) to install its software before you convert the Hub. When the remote is done, the card turns green (**Harmony *model* installation verified**). If it says the remote **still runs Logitech software**, that remote won't work with the converted Hub until it gets its own install.

Click **Back up settings** (it reads **Back up Hub settings** when a remote you checked still needs its install). In a full Setup build, Setup handles everything automatically:

1. Creates your computer’s Ed25519 owner key (`~/.ssh/harmony_owner_ed25519`) if you don’t have one yet. If this Hub should use another key (one you made for another Hub, or one in an older `~/.ssh/harmony/` folder), choose **Use another owner key…** on the step that shows the Hub. See [More than one owner key](#more-than-one-owner-key).
2. If SSH is not yet enabled on the stock Hub, stages Dropbear over USB HID, arms `/tde/enable`, restarts the Hub, and waits for SSH to come up on port 22.
3. Saves a verified `/cache` and `/data` `.tar` archive plus `.sha256` checksum privately on your computer (automatically falling back to the bundled stock BusyBox in RAM if the Hub lacks `tar`).
4. **Pauses at a confirmation checkpoint** showing the saved archive path so you can inspect or copy your backup before clicking **Continue installation**.

![Step 3 — Choose migration and back up stock settings](images/setup/04-install-choice.png)

![Step 4 — Backup checkpoint: Copy path and Stop here before firmware changes](images/setup/04b-backup-checkpoint.png)

---

### More than one owner key

Each Hub and touchscreen remote lets in the owner key it was opened with. If you opened devices at different times, or on different computers, you can end up with several keys. Full Setup handles that:

- **It remembers the key each device takes**, in `~/.ssh/harmony_ng_owner_keys` (one line per device: a fingerprint of its factory serial, never the serial, and the path of the private key). Delete a line to make that device use the newest `harmony_owner_*` key again.
- **It tries your other owner keys** when a Hub or remote refuses the first one: every `~/.ssh/harmony_owner_*` key, every Ed25519 key in `~/.ssh/harmony/`, and `~/.ssh/id_ed25519`. The one that works is remembered.
- **You can choose a key outright** with **Use another owner key…**: on the install step that shows a stock Hub, on **Choose a Hub to upgrade** / **Which Hub needs help?**, and on the touchscreen remote's **Check** and **Convert** pages (and when a remote refuses the key). Pick the private key or its `.pub`; it must be an Ed25519 key without a passphrase. A key chosen before a conversion is the one the Hub or remote is opened for.

---

### 5. Live 7-Phase Installation

After you confirm the backup checkpoint, Setup runs the full 7-phase installation automatically with live progress:

1. **Check the installation files and Hub** — validates pinned release checksums and LAN reachability.
2. **Make this computer’s key for the Hub** — verifies the Ed25519 owner key.
3. **Open the Hub for the install** — verifies authenticated SSH access and Hub identity.
4. **Confirm the saved Logitech settings** — re-verifies the backup archive and SHA-256 digest.
5. **Switch the Hub to its new system** — backs up all 6 raw MTD partitions, stages Linux 6.18 + rootfs, flashes the kernel, and waits for the Hub to reboot. **Keep USB/power connected during this step.**
6. **Install Harmony-NG** — deploys Hub binaries, web console, icons, and imports your Logitech setup (if selected).
7. **Check that Harmony-NG answers** — confirms the new Harmony-NG version is responding on port `8089`.

![Step 3 — Live 7-phase Harmony-NG installation](images/setup/05-install-live.png)

---

### 6. Setup Complete

Once all phases succeed, Setup guides you through optional **Matter** pairing and **Plugins/Remotes**, then displays your Hub’s version, LAN IP address, web console URL (`http://<hub-ip>:8089/`), and imported setup summary.

![Step 6 — Harmony-NG setup complete](images/setup/06-done.png)

To have the Hub select the right TV or receiver input in each activity, choose **Manage**, open **Devices** and select **Input switching** beside the device. See [Input switching](../app/desktop/README.md#input-switching).


> [!TIP]
> Matter and plugins can wait. If you skip them here, add them after the update in step 7, so they go onto the newer Hub software straight away.

---

<a id="7-update-the-hub-to-408"></a>

### 7. Update the Hub

On Windows, open Build 33, choose **Update Hub**, select the Hub and choose **Check for updates**. A supported Harmony-NG Hub can use USB and your PC’s internet connection. If the stable version already matches, choose **Manage** or **Done**.

You can also update from the Hub web page over your home network.

1. On a computer or phone on the same network, open **`http://<hub-ip>:8089`** (the address Setup showed at the end, for example `http://192.168.1.50:8089`). Include `:8089`.
2. If a **Hub Software Update Available** banner shows at the top, choose **Update Hub**. Otherwise open **System** (*Logs, update & reboot*) and find the **Software Update** card.
3. Choose **Check for Updates**, then **Install Update** and confirm. Leave **Update Mirror URL** and **Update channel** (*Stable releases*) as they are.
4. Keep the Hub powered. It downloads the update, checks it and restarts. The page shows **Hub Software Update** while it works and **Hub is updated and reboot complete!** when it's back.

After the update the Hub's web page has a new look. From 4.0.8 on, plugins are under **Settings → Plugins**, and later software updates under **Settings → Hub → Software update**.

---

### 8. Update Your Plugins (Don't Reinstall Them)

If you installed plugins on 4.0.5 (Matter, Apple TV, the PS3 Blu-ray remote and so on), update them after step 7 instead of removing and installing them again:

- In the Hub's web page, open **Settings → Plugins** and choose **Update to v…** on each plugin that offers it. In Setup, the same button reads **Update** (**Manage a Hub → Devices → Network plugins**, or **Remote plugins** for remotes).
- **Don't uninstall to "refresh" a plugin.** Removing Matter deletes your saved home connections, so you would pair Apple Home or Google Home again. Removing the PS3 Blu-ray remote plugin deletes its saved data.

---

## Remotes

Pick your remote:

| Remote | What to do |
|---|---|
| **Harmony Companion**, **Harmony Smart Control** (button remotes, no screen) | Nothing to install. [Pair it with the Hub](#pair-a-companion-or-smart-control-remote). |
| **Touchscreen remotes**: Elite, Ultimate, Ultimate One, Ultimate Home, Touch, 950, Pro 2400 remote | Install Harmony-NG on the remote over USB, then pair it. See [Touchscreen remotes](#touchscreen-remotes-elite-ultimate-touch-950-pro-2400). |
| **Sony PS3 Blu-ray remote** (Bluetooth) | Install the **PS3 Blu-ray remote** plugin, then pair it. See [PS3 Blu-ray remote](#ps3-blu-ray-remote). |

### Open the Remotes screen

All pairing happens on Setup's **Remotes** screen:

1. Open Setup and choose **Manage a Hub**, then **Remotes** (*Pair remotes and test buttons*).
2. Pick your Hub or type its address, and sign in with the Hub's **admin** account (the one you created at the end of setup). The Hub only shows its remotes to an admin.
3. **Your remotes** lists every paired remote. Press a button on one and that button lights up on its picture, so you can check it works.

You can also manage remotes from the Hub's own web page under **Remotes**.

### Pair a Companion or Smart Control remote

These remotes work with Harmony-NG as they are. Each side only searches for **30 seconds**, so have the remote in your hand before you start.

1. On the **Remotes** screen, choose **Pair remote**. Setup asks **Pair a remote with *hub*?**
2. Choose **Start search**. The title counts down: **Listening for a remote · 30s**.
3. Straight away, **hold Menu and Mute together** on the remote until its light flashes rapidly. Keep it close to the Hub.
4. When the Hub hears it, Setup shows **Remote added in slot *N*. Press a button to check it.** Press a button and watch it light up.

If you see **Pairing wasn't confirmed**, wait about 30 seconds, then choose **Pair remote** and try again. It can take more than one try. Put only the remote you want into pairing mode, and if a remote already works, don't pair it again.

### PS3 Blu-ray remote

The Hub no longer comes with the PS3 remote built in. It's a free plugin from the plugin catalog, and it uses the Hub's Bluetooth.

1. **Install the plugin.** On the **Remotes** screen choose **Add or manage remotes and devices**, then **Remote plugins**. Find **PS3 Blu-ray remote** and choose **Install**. (On the Hub's web page: **Settings → Plugins**.) The Hub downloads and installs it, which can take up to two minutes.
2. **Pair it.** Choose **Pair remote** beside the plugin, or **Pair** on the **Pair a PS3 Blu-ray remote** card on the Remotes screen.
3. **Hold START and ENTER** on the PS3 remote together until its light blinks, and keep holding while **The Hub is looking for the remote…**. It looks for about ten seconds.
4. When it says **The PS3 remote is paired**, press a key to see it light up.

If it says **The Hub did not find the remote**, keep the remote close to the Hub and try again. If it says **Bluetooth is off on the Hub**, turn Bluetooth on from the Hub web page's **Bluetooth** page first.

### Touchscreen remotes (Elite, Ultimate, Touch, 950, Pro 2400)

A touchscreen remote runs its own software, so it needs Harmony-NG installed on it before it works with a Harmony-NG Hub. You can do this before converting the Hub (Setup suggests it, see step 4) or any time after. Setup works on one remote at a time.

> [!IMPORTANT]
> Setup marks converting a remote from Logitech software as **unverified**. It has been done on a real Elite, but not yet on every model (Ultimate, Ultimate Home, Touch, 950, Pro 2400). Build 33's unified touchscreen Linux 6.18 move has passed automated simulation and transcript tests but still needs live validation on spare hardware. The first step changes the remote **before a backup is possible**. If you depend on this remote and have no other way to control your Hub, wait, and keep the remote and the Hub on Logitech software for now.

**What you need:** the remote **charged**, a **micro-USB data cable** plugged straight into the computer (not the charging dock, not a USB hub), and about 15–20 minutes. Keep the computer awake.

1. **Start.** Plug the remote in over USB—Unified Setup detects it right on the start screen and shows a one-click remote card (or choose **Set up a remote** / **Check a remote** on the Hub install screen). Setup checks whether the remote is stock, frozen on the Harmony logo awaiting Step 2, partially installed, on Linux 2.6.37, on Linux 6.18, or already up to date.
2. **Convert it (Logitech remotes only — Step 1 of 2).** Setup shows a **2-step stock journey banner** and asks **Convert your Harmony *model*?** This switches the remote from Logitech USB mode to USB network access so Setup can install. Choose **Convert and continue** and don't unplug the cable. The remote restarts once and then **stays on the Harmony logo** until Step 2 finishes—that's expected; don't reset it or convert it again.
3. **If Setup asks for an address** (*Give the remote's USB connection an address* or *Step 1 finished — remote is waiting for Step 2*), the remote's USB connection needs a fixed address on this computer only. Setup shows these steps and an **Open Network settings** button. On Windows:
   1. Open **Settings → Network & internet → Ethernet** and choose the remote's connection. It's usually called **USB Ethernet/RNDIS Gadget**.
   2. Next to **IP assignment**, choose **Edit**, then **Manual**, and turn on **IPv4**.
   3. Enter IP address **192.168.2.2** and subnet mask **255.255.255.0** (or prefix length 24). Leave Gateway and DNS empty and choose **Save**.
   4. Back in Setup, choose **Check again**. Your Wi-Fi and other connections are not changed.
4. **Back up and install (Step 2 of 2).** Setup shows a summary review screen with status pills, your backup location (with **Copy path**), and safety details. Choose **Back up and install** (or **Back up and move** for Linux 6.18). Setup saves and verifies a backup of the remote on your computer first, then tracks all 6 move/install steps live with completed checkmarks, live volume progress, and restart verification. Leave Setup open and the cable connected.
5. **Done.** Setup shows **Harmony *model* is ready** with a completion summary, the wrapped backup path, **Show backup folder**, and **Copy path**. You can unplug the remote now.
6. **Pair it with the Hub.** Choose **Test buttons**, or **Choose a Hub** if you started from **Set up a remote**, to reach the [Remotes screen](#open-the-remotes-screen). If pressing a button already lights it up, you're done. Otherwise:
   1. Choose **Pair remote**. Keep the remote close to the Hub.
   2. On the remote, open **Settings → System → RF Pairing & Link** and select **Start Pairing to Hub**.
   3. Within a few seconds, choose **Start search** in Setup.
   4. Wait for **Remote added in slot *N***, then press a button to check it.

   Both the remote and the Hub only search for **30 seconds**, so they have to overlap. It often takes a few tries: if you see **Pairing wasn't confirmed**, wait about 30 seconds and start both sides again.

To update a touchscreen that already runs Harmony-NG later, use the same card or **Set up a remote**. Setup skips conversion and asks **Update your Harmony *model*?** instead, or reports **Up to date** with **Test buttons / Choose a Hub** as the primary action (and an optional **Reinstall software** button). The existing pairing usually keeps working.

If the Remotes screen shows **Check your *model*** with *Each touchscreen remote needs its own Harmony-NG firmware to work*, wake the remote so the Hub can check again. If it still runs Logitech software, it needs the install above.

#### Move a touchscreen remote to Linux 6.18

From 4.0.8 the remote software is built for the remote's **Linux 6.18** system, and a remote that still runs its original kernel can't run it: the Hub won't offer it a wireless update, and the Remotes screen shows **Move to new system by USB**. When Setup's remote software is a 6.18 build, **Set up a remote** checks the remote and asks **Move your *model* to the new system?** Choose **Back up and move**. Setup then:

1. installs the parts of the new software the original kernel can run (SSH tools, scripts, a BusyBox),
2. backs up every flash volume of the remote on this computer (`remote-<date>/` in the remote's backup folder),
3. keeps the original kernel on the remote and in its second kernel slot, so the remote can still start it,
4. installs the new system and restarts the remote, confirms it's back on 6.18, then installs the remote software and checks that its screen starts.

Keep the remote on USB and don't press its buttons until Setup says it's done (a few minutes). If the new system doesn't start, the remote goes back to its previous one at its next restart. A remote already on 6.18 gets the same steps without the backup, as an update. The CLI does the same: `hng remote kernel6` checks, `hng remote kernel6 --yes` moves it.

### Unpair a remote

On the **Remotes** screen, uncheck **Listening** on the remote's card and confirm. The Hub stops listening to it until you pair it again.

---

## Pure-Rust CLI Alternative (`hng`)

Every Hub operation in Desktop Setup is backed by the same `hng-core` library and is also available without Python via the `hng` CLI (`app/cli`):

```bash
hng hub status --usb
hng hub firmware check --skin 97          # Optional: check/download/flash .hfw2
hng hub wifi --ssid "MyHomeWiFi"          # Configure 2.4 GHz Wi-Fi over USB
hng hub root --yes                        # Enable SSH over USB HID
hng hub backup <HUB_IP>                   # Save verified stock /cache + /data backup
hng hub system <HUB_IP> --yes             # Switch to Linux 6.18
hng remote kernel6 --yes                  # Move the touchscreen remote on USB to Linux 6.18
hng hub deploy <HUB_IP>                   # Deploy Harmony-NG + import Logitech setup
```

---

## Backups, Recovery & Testing on a Spare Hub

### What Setup saves automatically

Setup saves three kinds of backups on your computer so you can recover or roll back safely:

1. **Verified stock settings backup (`.tar` + `.sha256`):** Created at Step 4's confirmation checkpoint *before* any firmware is changed. Contains `/cache` and `/data` (devices, activities, IR codes, and Wi-Fi settings).
2. **Full 6-partition raw MTD backup (`<hub>-<date>/`):** Created during Step 5's Linux 6.18 switch (`kernel.bin`, `kernel2.bin`, `root.bin`, `mfg.bin`, `data.bin`, `cache.bin`). Required to return to stock Logitech firmware or restore missing Bluetooth defaults after a factory reset.
3. **Rolling Harmony-NG setup backups (`hub_backup_<mac>_<date>.tar`):** Saved before deployments and updates. You can also export or import JSON backup bundles anytime in any browser at `http://<hub-ip>:8089` under **Settings → Backup**.

### Guided recovery in Setup (`Manage a Hub → Recovery`)

Open **Harmony-NG Setup → Manage a Hub → Recovery** and select your Hub. Setup matches backups to that Hub's factory identity and offers the options that apply:

| Option | When to use it | What it restores |
|---|---|---|
| **Put back a backup of its setup** | Undo a bad configuration change on Harmony-NG | Devices, activities, remote button maps, and Bluetooth pairings from a rolling `hub_backup_<mac>_<date>.tar` (keeps Harmony-NG and plugins at their current version; backs up current setup first so you can undo). |
| **Put back its Bluetooth settings files** | Bluetooth won't start after a hardware factory reset | Missing CSR8811 radio defaults (`csr8811-*.psr`) copied from the saved switch backup or `root.bin`. |
| **Reset Hub web UI sign-in over SSH** | Locked out of the Hub web UI | Turns web UI sign-in off or sets a new admin username/password over owner-key SSH. |
| **Go back to the Logitech firmware** | Return a Linux 6.18 Hub to stock Logitech software | Writes back the verified raw flash partitions (`kernel`, `kernel2`, `root`, `data`, `cache`) saved at the Linux 6.18 switch. |
| **Put back its Logitech setup** | Restore a stock backup onto a Hub running Logitech firmware | Extracts that Hub's saved stock `/data` and `/cache` `.tar` archive onto the Logitech firmware. |

> [!WARNING]
> **If a firmware switch or rollback stops halfway:** keep the Hub powered. If Linux 6.18 still answers over SSH, **do not unplug or hardware factory-reset the Hub** — run the tool again right away while SSH still answers. A hardware reset cannot repair overwritten kernel or root partitions. Earlier `v4.0.1` command-line rollbacks (`rollback_kernel6.py`) on 32 MB RAM Hubs could hit memory or watchdog pressure mid-write; use current Setup/tools for pre-flight checks. For a Hub that no longer boots or enumerates on USB (solid red light), see [OFFLINE_UNBRICK_AND_ROOT_GUIDE.md](OFFLINE_UNBRICK_AND_ROOT_GUIDE.md).

### Testing or cloning your main Logitech Hub's setup onto a spare Hub (no MyHarmony needed)

Because MyHarmony cloud logins are unreliable/EOL, you can clone your main working Hub's Logitech setup onto a spare stock Hub locally without modifying or converting your main Hub. *(Setup scopes its GUI Recovery list by Hub identity for multi-Hub safety, so cross-Hub stock cloning uses Step 4's backup checkpoint plus `restore_stock.py`.)*

1. **Save a verified backup of your main Hub (without converting it):** Connect your main Hub by micro-USB, open **Harmony-NG Setup**, click **Set up Hub**, confirm Wi-Fi, choose **Keep my devices and activities**, and click **Back up settings**. Wait for the **backup confirmation checkpoint** showing the saved `.tar` path, click **Copy path**, and **close Setup without clicking Continue installation**. Unplug your main Hub — its stock Logitech firmware and setup are untouched.
2. **Restore that Logitech setup onto your spare stock Hub:** Connect your spare stock Hub by micro-USB. From your extracted Setup folder, run `restore_stock.py` (Python 3.13+, or use `hng hub restore-stock` after USB root) pointed at the `.tar` from step 1:
   ```bash
   python "Hub files/tools/restore_stock.py" --backup "<path-to-main-hub-backup.tar>"
   ```
   Add `--wifi-ssid "Your2.4GHzWiFi"` if the spare Hub isn't on Wi-Fi yet. The tool enables SSH over USB, extracts `/data` and `/cache` from your main Hub's backup onto the spare Hub, and restarts it into Logitech firmware carrying your devices and activities.
3. **Convert the spare Hub in Setup:** Open **Harmony-NG Setup**, click **Set up Hub** on the spare Hub, keep **Keep my devices and activities** selected, and finish the guided install. Your spare Hub now runs Harmony-NG with an imported copy of your setup while your main Hub stays untouched on stock firmware.

### Copying a Harmony-NG setup to a different Harmony-NG Hub

- **No command line (web UI):** On the source Hub (`http://<hub-ip>:8089`), open **Settings → Backup** and download the backup bundle JSON, then restore it under **Settings → Backup** on the destination Hub.
- **Rolling `.tar` setup backup (`hng` CLI):**
  ```bash
  hng hub restore-setup <spare-hub-ip> --backup "<hub_backup.tar>" --other-hub
  ```

---

## Troubleshooting

- **Hub not detected on USB:** Wait 30–60 seconds after plugging in, try a known-good micro-USB **data** cable, plug directly into the computer (not a USB hub), and close any running Logitech Harmony software.
- **Wi-Fi won’t connect:** Confirm the network is **2.4 GHz** (not 5 GHz-only or WPA3-only) and double-check password case sensitivity.
- **Hub unreachable on LAN after Wi-Fi connects:** Ensure your computer and Hub are on the same subnet and that router **AP/client isolation** or guest-network isolation is turned off.
- **Can't open the Hub's web page:** Include the port: `http://<hub-ip>:8089`.
- **Remote pairing keeps failing:** Each search lasts 30 seconds on both sides. Start the remote and Setup within a few seconds of each other, keep the remote near the Hub, and wait about 30 seconds between tries. If Setup says *The slot is occupied or an update is running*, check the remote list first.
- **Touchscreen remote not found on Windows:** Setup may say Windows has no working network driver for it. Open **Device Manager**; the remote may show under **Other devices** or under **Ports (COM & LPT)** as a **USB Serial Device**. Update its driver to **USB Ethernet/RNDIS Gadget**, then choose **Check again**.
- **"Another network is using the remote's address":** The remote uses a private `192.168.2.x` USB network. If your modem, router or VPN also uses `192.168.2.x`, turn off Wi-Fi, unplug Ethernet or disconnect the VPN while the remote is plugged in, then check again. The remote install doesn't need the internet.
- **Returning to stock firmware:** Open Setup → **Manage a Hub → Recovery** (or `hng hub rollback` / `hng hub restore-stock`) using the partition and settings backups saved during installation. See [Backups, Recovery & Testing on a Spare Hub](#backups-recovery--testing-on-a-spare-hub) for all options and cross-Hub spare-Hub cloning.
