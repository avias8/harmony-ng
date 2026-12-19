# Setup goal

After the owner chooses a Hub and a task, Setup should handle routine access,
permission checks and pairing preparation. Creating the Hub admin account and
choosing its password should be the only routine credential step. A returning
owner with a valid saved grant should go straight to the requested task.

## Desktop owner Setup 31

Windows, macOS and Linux use the same Hub list, owner checks, signed updates,
backup review and Matter guides in the `owner-setup` profile. A USB and LAN
match is shown once when the same unit can be identified. USB updates use
the computer’s internet connection. A LAN-only Hub remains selectable.

- Choose **Other connections** on Linux for **Check USB connection**. The
  diagnostics check device access without installing software on a Hub.
- The USB network check requires one matching Harmony interface with the
  expected address and route. A competing LAN, missing USB identity or
  changed device stops the direct connection. Use the Hub’s verified LAN
  address if the USB network is unavailable.
- A remembered cable approval stays local to the user and is rechecked
  against the selected key and Hub. It grants no LAN trust. **Owner access
  options** lets you forget it. Keep keys, backups and home codes private.
- **Manage → Matter** covers Apple Home, Google Home, Home Assistant and
  experimental Alexa. Keep existing pairings and use a sharing code to add
  another home app.
- For a previous Pro 2400 settings archive, place the file beside the Mac
  app or portable executable. The archive still has to match the live Hub.

The Linux workflow builds a separately named owner archive and Debian package
using `linux/package.py package <runtime.zip> --owner-setup`. Its bundle check
rejects a different Setup profile. The Debian packages are alternatives and
share one package name. Hardware validation needs a spare Hub on each OS.
Check cable reconnect, overlapping subnets, multiple Hubs, an interrupted
update and preservation of a saved pairing before promoting a download.

## Hub selection introduced in Windows Setup 30

Setup checks USB and listens for Harmony-NG Hubs on the local network when the
Hub list opens. Choose **Look again** after a network change.

- **Install Harmony-NG** opens the first-install review for a supported Logitech
  USB Hub. A firmware match alone cannot confirm owner access. This build still
  requires an existing owner key and trusted host record.
- **Update** opens the update review for the selected Harmony-NG Hub. Setup
  rechecks the selection after discovery. A different Hub is never substituted
  automatically. Choose **Check for updates** to verify access and the version.
- **Other connections** offers manual address entry, the Pro 2400 Ethernet check
  and Logitech settings backup. A Pro 2400 on Logitech firmware needs its address
  and existing owner access.
- **Manage** and **Update remote** stay available regardless of USB state.

## Windows Setup 28

- **Update Hub** preselects a sole usable result for review. When several Hubs
  appear, choose one. A refresh never switches to a different address.
  Use **Enter address** to type an IP address or host name.
- **Check for updates** checks access and software. When an identified Hub on
  the expected platform reports the same version as the complete signed stable
  release, choose **Manage** or **Done**. This compares version numbers only.
  Setup leaves the firmware and backups alone.
- Missing owner files and an unexpected Hub identity have separate recovery
  guidance. Confirm a new USB connection explicitly. Setup can reuse approval
  saved before a failed release check after rechecking the device and files.
- **Review again** returns to the read-only check. After a failed final restart
  check, **Check again** repeats only that check. Neither repeats the write.
- To preview the version-match screen, set `HNG_DEMO=update-current` and
  launch Setup with `--preview`. This uses simulated data.

## Windows Setup 27

| Situation | Setup handles | Owner action |
| --- | --- | --- |
| Known Hub on USB and LAN | Groups the two connections. Checks the actual adapter and SSH identity again on connection. | Choose the Hub once. |
| Existing owner key | Finds the Harmony owner file, including the standard Windows key without a public sidecar. | Use **Owner access options** for a different file. |
| First verified USB connection | Checks the approved host key over the direct cable, authenticates with the existing owner key and reads the factory ID. | Select **Trust and remember USB Hub** once on a trusted PC. Earlier session-only approvals expire. |
| Returning USB Hub | Rechecks the local approval, original key file revision, USB adapter, host key and factory ID. | Confirm again if verification inputs change. |
| Hub account | Restores an unambiguous saved grant for the selected Hub and checks its role before configuration. | Create the admin account, sign in if needed or choose between accounts. |
| Manage → Matter | For a running compatible bridge and an identified admin, checks pairing immediately. Can use a matching approved USB link independently of LAN SSH. | Scan in the home app, or use the existing home to share a paired bridge. |
| Apple TV | Selects a single reusable connection when there is no conflicting record or merge decision. | Choose between alternatives, confirm changes or enter a device PIN when required. |

USB approval is local to the Windows user. Setup stores a factory fingerprint
in a file named `harmony_ng_usb_*.trust` under the user's SSH directory. Its
name binds the USB identity to the owner file revision and trusted-hosts path.
It contains no password, private key, bearer token, raw serial or pairing code.
To remove it, connect the Hub, select **Update Hub → Owner access options →
Forget this USB Hub**. Forgetting USB approval leaves the Hub, SSH files, account
grant and home pairings intact. A read-only profile may require approval again.

## Acceptance checks for future changes

- On a second launch, the same approved Hub and unchanged files need no SSH
  confirmation. A change of LAN address alone never authorizes a new SSH key.
- A network host-key mismatch must leave saved SSH records intact. USB approval
  can authorize only the direct link. Recheck the signed-in Hub's factory ID
  before requesting pairing data over USB.
- A missing key, unrecognized Hub, expired grant or insufficient role must lead
  to a specific recovery step. Do not generate an unrecognized replacement key,
  grant admin rights, or silently retry a write.
- Never display a cached Matter code after losing the bridge, or request its
  original code for an already paired home. Keep existing activities and pairings.
- Work with OS and device consent prompts. Resume automatically once the
  requested permission is granted, where the platform supports it.
- Keep destructive operations, installing software and granting access to
  another app explicit. Keep optional setup skippable.
