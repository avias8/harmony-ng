# Setup goal

After the owner chooses a Hub and a task, Setup should handle routine access,
permission checks and pairing preparation. Creating the Hub admin account and
choosing its password should be the only routine credential step. A returning
owner with a valid saved grant should go straight to the requested task.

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
