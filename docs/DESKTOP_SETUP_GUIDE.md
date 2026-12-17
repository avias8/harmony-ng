# Harmony-NG Desktop Setup — End-to-End Hub Installation Guide

**Set up a stock Logitech Harmony Hub with Harmony-NG visually from start to finish — no terminal, no Python scripts, and no external `ssh`/`scp` tools required.**

Harmony-NG Desktop Setup runs all Hub and touchscreen device operations in-process in pure Rust (`hng-core`): USB HID detection, optional Logitech stock firmware updates, 2.4 GHz Wi-Fi provisioning, USB SSH enablement, verified stock `/cache` & `/data` backups, Linux 6.18 system migration, Harmony-NG deployment, and Logitech device/activity import.

> [!NOTE]
> **Full Setup vs. Owner-Setup Preview Builds:**
> - **Full Setup** — published on [`harmony-ng-0.61.0-preview.1`](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.61.0-preview.1) for **Windows x64** (`Harmony-NG-Setup-0.61.0-build15-windows-x64-unsigned.zip`), **macOS Universal build 15 (notarized)** (`Harmony-NG-Setup-0.61.0-build15-macOS-universal.zip`), and **Linux `x86_64` / `aarch64`** (`harmony-ng-desktop-*.deb` / `Harmony-NG-Linux-*.tar.gz`), or built from source with `cargo run --manifest-path app/desktop/Cargo.toml --bin harmony-ng-setup` — supports factory/stock Hubs end to end, including USB SSH enablement, automatic owner key creation, and in-app stock firmware updates.
> - **Owner-Setup Preview builds** (`--features owner-setup`, used for owner-only CI builds) require a Hub that already accepts your existing owner SSH key and trusted-hosts record.

---

## Before You Start

- **Supported Hub:** Standard Harmony Hub (skins `97` and `106`) on Logitech stock firmware.
- **Cable:** A **micro-USB data cable** plugged directly into your computer (many charging cables have no data lines; avoid unpowered hubs or monitor ports).
- **Network:** A **2.4 GHz Wi-Fi** network (Harmony Hubs do not support 5 GHz). Your computer and Hub must be on the same local network with AP/client isolation disabled.
- **Power:** Keep the USB cable connected and your computer awake throughout the firmware switch.
- **Touchscreen remotes:** Harmony Companion and Smart Control pair directly after Hub setup. If you use a touchscreen remote (Elite, Ultimate, Touch, 950), check it first — touchscreens require their own Harmony-NG firmware install via **Set up a remote**.

### Launching Desktop Setup

Download a prebuilt unified end-to-end package from [`harmony-ng-0.61.0-preview.1`](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.61.0-preview.1) and extract the complete ZIP into a private folder:
- **Windows x64:** [`Harmony-NG-Setup-0.61.0-build15-windows-x64-unsigned.zip`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/Harmony-NG-Setup-0.61.0-build15-windows-x64-unsigned.zip) ([SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/Harmony-NG-Setup-0.61.0-build15-windows-x64-unsigned.zip.sha256))
- **macOS Universal (`arm64` + `x86_64`, notarized):** [`Harmony-NG-Setup-0.61.0-build15-macOS-universal.zip`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/Harmony-NG-Setup-0.61.0-build15-macOS-universal.zip) ([SHA-256](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/Harmony-NG-Setup-0.61.0-build15-macOS-universal.zip.sha256))
- **Linux (`x86_64` & `aarch64`, `0.61.0~preview1-1`):** [`harmony-ng-desktop-amd64.deb`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/harmony-ng-desktop-amd64.deb) · [`Harmony-NG-Linux-x86_64.tar.gz`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/Harmony-NG-Linux-x86_64.tar.gz) · [`harmony-ng-desktop-arm64.deb`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/harmony-ng-desktop-arm64.deb) · [`Harmony-NG-Linux-aarch64.tar.gz`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/Harmony-NG-Linux-aarch64.tar.gz) ([`SHA256SUMS.txt`](https://github.com/avias8/harmony-ng/releases/download/harmony-ng-0.61.0-preview.1/SHA256SUMS.txt))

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

Click **Back up settings**. In a full Setup build, Setup handles everything automatically:

1. Creates your computer’s Ed25519 owner key (`~/.ssh/harmony_owner_ed25519`) if you don’t have one yet.
2. If SSH is not yet enabled on the stock Hub, stages Dropbear over USB HID, arms `/tde/enable`, restarts the Hub, and waits for SSH to come up on port 22.
3. Saves a verified `/cache` and `/data` `.tar` archive plus `.sha256` checksum privately on your computer (automatically falling back to the bundled stock BusyBox in RAM if the Hub lacks `tar`).
4. **Pauses at a confirmation checkpoint** showing the saved archive path so you can inspect or copy your backup before clicking **Continue installation**.

![Step 3 — Choose migration and back up stock settings](images/setup/04-install-choice.png)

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
hng hub deploy <HUB_IP>                   # Deploy Harmony-NG + import Logitech setup
```

---

## Troubleshooting

- **Hub not detected on USB:** Wait 30–60 seconds after plugging in, try a known-good micro-USB **data** cable, plug directly into the computer (not a USB hub), and close any running Logitech Harmony software.
- **Wi-Fi won’t connect:** Confirm the network is **2.4 GHz** (not 5 GHz-only or WPA3-only) and double-check password case sensitivity.
- **Hub unreachable on LAN after Wi-Fi connects:** Ensure your computer and Hub are on the same subnet and that router **AP/client isolation** or guest-network isolation is turned off.
- **Returning to stock firmware:** Open Setup → **Manage a Hub → Recovery** (or `hng hub rollback` / `hng hub restore-stock`) using the partition and settings backups saved during installation.
