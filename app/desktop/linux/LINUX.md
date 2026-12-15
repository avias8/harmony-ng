# Harmony-NG for Linux 0.60.0 · Preview 2 · revision 1

This download includes **Setup** and **Companion**. With existing owner access, Setup installs the bundled avias8 Harmony-NG 4.0.2 release, upgrades compatible v4 installations and manages backups. Companion controls an existing Harmony-NG Hub over your local network.

The bundled runtime is 4.0.2 even though the repository firmware is 4.0.3. Leave newer Hubs on their current version. Setup and Companion remember sign-ins separately using Linux Secret Service. If secure storage is unavailable, use one-time sign-in.

**Hardware testing preview.** Linux USB detection has been exercised with virtual devices. First installs, upgrades, migration and recovery still need physical testing. Start with a spare Hub or remote, keep a private backup and leave equipment you rely on unchanged. Converting stock firmware can leave a device unable to start. A successful USB check only confirms communication.

## Choose a download

Use a graphical Linux desktop with X11 or Wayland, glibc 2.39 or later and a working Vulkan driver. The build target is Ubuntu 24.04. Run `uname -m` to identify the CPU. Each download includes both apps.

| CPU | Ubuntu or Debian package | Portable archive |
| --- | --- | --- |
| x86_64 (Intel or AMD) | `harmony-ng-desktop-amd64.deb` | `Harmony-NG-Linux-x86_64.tar.gz` |
| aarch64 (64-bit Arm) | `harmony-ng-desktop-arm64.deb` | `Harmony-NG-Linux-aarch64.tar.gz` |

Download your file and `SHA256SUMS.txt` from the [same GitHub release](https://github.com/avias8/harmony-ng/releases/tag/harmony-ng-0.60.0-preview.2). From that folder run `sha256sum --ignore-missing -c SHA256SUMS.txt` and check that your file shows **OK**. These preview packages are unsigned.

### Install the desktop launchers

On Ubuntu 24.04 or a compatible system, run **one** matching command in your download folder.

```sh
sudo apt install ./harmony-ng-desktop-amd64.deb
```

```sh
sudo apt install ./harmony-ng-desktop-arm64.deb
```

Open **Harmony-NG Setup** or **Harmony-NG Companion** in your application menu. The package includes the USB access rule. Reconnect the USB cable after installation. If necessary, reload the rules as described below. Run both applications as your regular desktop user.

### Use the portable archive

Extract the complete archive and open the `Harmony-NG` directory in a terminal. Keep both applications, `Remote files` and `Hub files` together. Use `./harmony-ng-setup` and `./harmony-ng-companion`. Prefix the commands below with `./` when running from this folder.

The archive needs Fontconfig, FreeType, XCB, xkbcommon and its X11 library, Wayland client libraries, a Vulkan loader and a Vulkan driver. Mesa's software driver also works. NetworkManager is optional for listing Wi-Fi networks. No external OpenSSH, iproute2, Python or Rust installation is needed to run the apps.

For USB access on a desktop with systemd-logind, install the included rule once. Skip this for Companion alone. The rule grants the active local user access to the listed Logitech USB devices. It does not grant world write access.

```sh
sudo install -m 0644 70-harmony-ng.rules /etc/udev/rules.d/70-harmony-ng.rules
sudo udevadm control --reload-rules
```

Unplug and reconnect the data cable. A remote shell may lack the active desktop session's USB permissions. Never launch either app with sudo.

## Try without hardware

```sh
harmony-ng-setup --preview
harmony-ng-companion --preview
```

These previews use simulated Hubs and remotes. In normal Companion, **Try demo** also opens a local simulation. Changes made there disappear when you leave it.

## Check USB without installing anything

1. Close other Harmony programs. Use a known micro-USB **data** cable directly to the computer, with one device at a time. Wake a touchscreen, or allow the Hub to finish starting.
2. In Setup, open **Check USB connection**, select **Hub** or **Touchscreen**, then choose **Check USB**. A touchscreen already in USB Ethernet mode needs the separate **Check remote** readiness check.
3. To share a result, choose **Copy report** and then **Open GitHub Issues**. Paste the report into the [Linux USB test form](https://github.com/avias8/harmony-ng/issues/new?template=linux-usb.yml). Include the device model, Linux distribution, kernel version, CPU type and package choice. Successful results help too.
4. Review your report before submitting. **Issues are public.** Leave out serial numbers, Wi-Fi credentials, addresses, access tokens, owner keys and backup files. Setup sends nothing automatically.

The same read-only tests are available in a terminal. Run `harmony-ng-setup --check-usb` for a Hub or `harmony-ng-setup --check-remote-usb` for a stock touchscreen.

Exit codes are 0 for a successful read, 6 when no matching device is found, 7 for an access issue, 8 for a touchscreen in USB network mode, 2 in simulation and 1 for another problem. A Hub result of `StockUnverified` means USB answered but the hardware or factory ID could not be confirmed for installation.

## Back up an owner-authorized stock Hub

Use a standard Harmony Hub O-R0004 (USB `046d:c129`, firmware 4.15.600, skin 97 or 106). The Pro 2400 Hub has a power-only port. An untouched factory Hub cannot use this installer. Setup requires previously authorized SSH access and an existing trusted host record. It does not create keys or add unknown Hubs to your file.

1. Open Setup with one Hub connected by USB. Check the detected model and firmware. Select the existing OpenSSH private key and matching trusted-hosts file. A separate `.pub` file is optional. Keep the originals private.
2. Use the same LAN as the Hub. Sending new Wi-Fi settings changes the Hub. Check the owner access result before choosing **Back up settings**.
3. Setup tries native TAR, the Hub’s existing BusyBox TAR and a local archive built from a verified inventory and exact reads. If required capabilities are missing, **Allow once** permits a verified temporary BusyBox in Hub RAM for this backup only. **Retry read-only** starts over without it. **Stop here** leaves installation unapproved.
4. Check the method, archive size, entries, SHA-256 and saved location. Keep the verified TAR and its checksum together. If removal of the temporary tool cannot be confirmed, keep the verified copy and stop. Setup blocks installation. For assistance, use **Copy diagnostic details** and review the report before sharing.
5. For a backup alone, choose **Stop here**. Installation requires a separate choice. Review the import or start-fresh decision and the remote warning. A stock Logitech touchscreen cannot control a converted Hub. Keep power, USB and Wi-Fi connected and disable sleep throughout installation.

After installation, choose **Secure your Hub** or **Skip for now**. To return later, open **Hub access**. Setup and Companion use separate revocable grants in your unlocked Secret Service collection. Forgetting a Hub in Setup works offline and leaves Companion connected. Sign out while online to revoke the Setup grant on the Hub. If the keyring is unavailable, choose **Sign in once**.

For an existing compatible Harmony-NG v4 Hub, use **Upgrade a Hub** on the same network with the original owner key and a matching trusted-hosts file. If the Hub address or files have changed, check the identity again before proceeding. Use **Manage a Hub** for configuration, pairing and recovery from matching backups. Setup cannot verify a backup made for another unit.

## Update a Harmony-NG touchscreen

Only existing, owner-authorized Harmony-NG touchscreen installations are candidates for update. Stock remote conversion is disabled. Physical updates still need validation.

1. Fully charge one spare remote, leave the cradle disconnected and attach it directly by USB data cable. Use the computer with the existing owner key and trusted USB host record.
2. Use the remote’s USB Ethernet connection. If manual configuration is necessary, set only that interface to `192.168.2.2/24` with no gateway or DNS. Resolve any route conflict before proceeding.
3. Choose **Check remote** and confirm the model and firmware. Stop if anything looks wrong. Leave the cable attached until verification finishes. Companion and Smart Control handsets pair directly.

## Use Companion

Open **Add Matter support** from the sidebar on an administrator connection. Check storage, RAM and IPv6 support, review the bridge source, then confirm. For first pairing, use the code from Setup or your bridge log. Choose Apple Home or Google Home for instructions. **Reopen pairing** restarts the bridge. Add another home through the already paired home app. Open **Plugin library** for other plugins.

Under Devices, **Import READYWARE JSON** opens a local HarmonyNG JSON export up to 4 MB. Check the command list and name before choosing **Add to Hub**. Only learned infrared signals and command names are imported. **Find infrared device** searches the separate Harmony IR Archive.

Select a nearby Hub or enter its address. Plain HTTP defaults to port 8089. Use it only on a trusted local network. HTTPS needs a valid certificate and defaults to port 443. Sign in with the Hub account if requested. **Sign in once** keeps access in memory. For a local Hub with a verified identity and support for revocable tokens, **Sign in and remember** stores only the Companion grant and its account metadata. Passwords are never saved. Custom addresses with a different port or HTTPS use one-time sign-in.

Native Companion uses the unlocked default Secret Service collection. Flatpak uses the Secret portal for its encrypted keyring. If storage is unavailable, unlock your keyring and reconnect or sign in once. An automatic return requires a single saved account and a matching Hub identity and address. **Saved accounts → Forget this Hub** removes local access only. **Sign out** requests revocation on the connected Hub. If the Hub was offline, check its token list.

The packaged builds include eight offline remote images. Harmony images come from Logitech Harmony support, the Smart Control image from Newegg and the PS3 remote photo from Evan-Amos. [Image credits](https://github.com/avias8/harmony-ng/blob/69616092/app/gpui-ios/README.md#product-images) are separate from the code license.

- Browse an activity to review its devices and start and stop sequences. **Start** operates equipment. **All off** ends the current activity.
- Select a device for direct commands. Click a command to send it immediately. Unavailable buttons are dimmed. The pad respects the preferred paired touchscreen's map when available and uses device command matching for missing keys.
- Hover over a pad key to see which device and command it controls. Click a pad key for keyboard control. Use arrows, Enter, Backspace, Space, H, P, M, minus and equals for navigation, selection, back, play, home, pause, mute and volume. The **Remotes** view shows live key feedback when the event connection is available.
- Administrators can create and edit activities and adjust device settings. Save re-reads the Hub and checks for conflicting edits. Someone can still edit between that read and the write. If a save cannot be confirmed, close the draft and check the refreshed list before trying again. Configuration changes do not update remote firmware.

## Keep your recovery files

To put verified Logitech settings back, return the same Hub to Logitech firmware first, then choose its settings under **Recover your Hub**. Keep the original TAR and SHA-256 filenames together in their per-Hub folder under `Harmony-NG/Backups/Logitech`. Recovery checks the unit, contents and checksum again. Earlier checkpoint exports without a unit tag cannot be verified automatically. Keep those files and any existing firmware backups.

Backups are under `$XDG_STATE_HOME/harmony-ng/backups`, normally `~/.local/state/harmony-ng/backups`. Touchscreen archives are in `remotes` inside that directory. Use a private location accessible only to your account. Setup also uses the Harmony owner key in `~/.ssh` and a separate Harmony known-hosts file. Keep encrypted copies of backups and keys. Never share them in support requests.

Removing the package with `sudo apt remove harmony-ng-desktop` or deleting the portable folder leaves this private state intact. If you installed the portable rule manually, remove only that copy from `/etc/udev/rules.d` when it is no longer needed.
