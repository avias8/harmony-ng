# Hub accounts on Windows

This guide covers the local Windows review build. The published 0.3.0 preview predates these account screens. In the legacy Windows shell, first launch removes old plaintext shell login entries from local storage. Be ready to sign in again. This cleanup leaves old Hub grants unchanged.

## Start on the PC

1. **Already using Harmony-NG?** Open **Manage a Hub → Hub access** in Setup. No firmware update is required to use this screen. Choose the Hub on the local network.
2. **Still using Logitech firmware?** First check [Windows installation requirements](../app/desktop/WINDOWS_RELEASE.md). This build needs a Hub that already accepts your owner key. It can detect an untouched Hub over USB but cannot convert it. Keep a stock touchscreen and its Hub together if you depend on them. Once an authorized install completes its identity, backup and boot checks, Setup opens Hub access before Matter.
3. **Check the name and address.** On a normal LAN the Hub uses unencrypted HTTP on port 8089. Use a trusted network. If the Hub or the address is wrong, go back. Setup discards the entry.
4. **If sign-in is off**, anyone on the LAN can change the Hub. Choose a new admin name and a unique password, then enter it again. Choose **Create account and sign in once** or **Create account and remember** when available. This changes the Hub’s sign-in settings. Other clients will need access again. Review any warning about older accounts or tokens. Skip for now if you are not ready to enable sign-in.
5. **If you already have an account**, use the username on that Hub. The default is `admin`. Paste with **Ctrl+V** or type, then explicitly select **Sign in once** or **Sign in and remember**. Tab and Shift+Tab move between controls. Enter in an edit box does not send the password. An operator keeps the permissions assigned by the Hub. Some management tasks require an admin.
6. **Connect other devices** from the account summary. Continue to Matter, optional device plugins and remote management. The wizard can reuse sign-in for the same verified unit. Finish with **Done**. Advanced web settings remain optional.

A Hub account is separate from the owner key used for installation. Never paste a Hub password into Wi-Fi, Apple TV pairing, the Matter code, Bluetooth pairing, a plugin prompt or a signing-key field. These screens do not use the Hub password manager.

## Use Bitwarden

Choose **Use a password manager** in Setup or Companion, or **Password manager help** in the Windows shell. Save a separate, clearly named entry for each Hub and account. **Copy AutoFill URL** gives you the shared first URI. When **Copy Hub URL** is available, use it for the second URI. It copies a local hostname that includes the Hub’s identifier. The example below uses a placeholder. Keep the real hostname out of public posts and screenshots.

| Bitwarden field | Value |
| --- | --- |
| Name | Harmony-NG – Theatre |
| Username | `admin` or your Hub username |
| Password | Existing Hub account password |
| URI 1 | `https://harmony-ng.downwithmusk.ca/` |
| URI 2 | `http://harmony-ng-<unit-id>.local:8089` |

Use **Host** matching where available. It checks the hostname and the specified port. [Bitwarden explains URI matching](https://bitwarden.com/help/uri-match-detection/) and notes that iOS keyboard suggestions use base-domain matching. [Apple’s AutoFill workflow](https://developer.apple.com/documentation/security/about-the-password-autofill-workflow) relies on associated domains to suggest logins. The shared URI cannot pick the right Hub. Confirm the entry name, username and selected Hub before signing in. The apps never submit credentials or configuration to the AutoFill domain. The [iOS support site](https://www.avivarma.ca/harmony-ng-ios/) remains a support link.

**Copy current address** in the connection guide gives you the current numeric endpoint for manual connection. Use **Copy Hub URL** for a stable Bitwarden entry. If the local hostname cannot be verified, the second button is hidden. Keep the named entry with just the first URI and use manual sign-in. For a custom proxy, check its actual address independently. Setup never inserts a temporary IP or unverified proxy address into a saved login.

The local hostname can stay the same when the router assigns a new IP. For safety, Windows still requires fresh sign-in at the new address. Select the right Hub again and remove the obsolete grant from **Hub access** after checking that your new session works. Forget the old account on this PC separately. A wrong or stale Harmony hostname stops sign-in. Select the Hub again from discovery rather than trying a different password.

Windows supports manual selection and paste. The automated checks used sample values. Use the clipboard only on a trusted PC and clear it after use. The app does not read it in the background. Browser-extension matching, automatic Bitwarden desktop fill, biometric unlocking and physical Bitwarden entry have not been validated for these builds.

## Connect from another screen

- **iPhone or iPad** — On the same trusted network, select the Hub with this name and address in Harmony-NG. If discovery misses it, use the address shown in Setup. Choose the matching login, confirm sign-in on the device and opt into remembering only on a trusted device.
- **Apple TV** — Select this Hub in Harmony-NG. Choose **AutoFill with iPhone** or use the **Password** field. Review the account before signing in. Anyone using this TV can use a remembered account. Pairing an Apple TV as a controlled device is a different task that uses a PIN.
- **Apple Watch** — In the standalone watchOS app, enter the local address shown by Setup. Choose **AutoFill** or type your account, confirm the Hub, then choose **Sign in once** or **Sign in & remember**. The watch connects directly. No iPhone relay is required. Hardware validation remains open.
- **Windows Companion** — Select a local Hub. At launch it reconnects automatically only when one saved account matches a freshly discovered, sign-in-enabled Hub and its address. Multiple accounts require a choice. **Switch Hub** leaves remembered access in place.

Back in Setup, select **Refresh remembered apps** to see other recognized Harmony-NG grants for this account and role. Only remembered app grants appear. Check the creation time and short reference if two devices have the same label. A listed grant does not prove the device is currently online. No password or bearer token needs to be copied between clients.

## Remove or recover access

| Action | What happens |
| --- | --- |
| **Sign in once** | The session stays in memory. On Hub 4.0.2 this type of session expires after 24 hours. Closing the app discards its local copy. Use **Sign out** to end it on the Hub. |
| **Sign in and remember** | The Hub issues a revocable token with the account’s role. Windows Credential Manager keeps it for this Windows user, app, Hub identity, address and account. The password is never saved by the client. |
| **Sign out** | The app removes its local login and requests logout or deletion of its own token on the Hub. If the Hub cannot confirm, use a connected client to review and revoke the grant. |
| **Forget this Hub** on Windows | Select the exact account under **Hub access** or **Saved accounts on this PC** and confirm. This works offline and removes only this app’s local copy. It leaves the Hub grant and other clients alone. |
| **Revoke access** | In **Hub access**, check the other app’s label and short reference, then confirm. The owner, role, ID and metadata are checked again on the same Hub before removal. That app will need to sign in again. |

On Apple TV and Watch, Forget also requests revocation. Check Hub access later if that device was offline.

If a Hub changes address, select it explicitly and verify it before signing in again. An offline Hub, disabled sign-in, ambiguous identity or unavailable vault prevents automatic use. Missing token support on older firmware can leave you signed in once. If the account was just created and the connection dropped, reselect the Hub to check whether sign-in is already on. Avoid repeating the account change blindly. If a saved token expired or was revoked, sign in again. A failed device action is never automatically replayed by the login flow.

Internet access is unnecessary for local sign-in. Downloading plugins and updates can still require it.

## Custom addresses and gateways

Windows Companion accepts a local host, an explicit port such as `http://hub.local:8090`, or a trusted TLS origin such as `https://hub.example.net` or `https://hub.example.net:8443`. HTTPS defaults to 443 and uses WSS for live updates. HTTP defaults to 8089 and must resolve locally. Enter the final origin without a path, embedded credentials, query or fragment. Custom endpoints use **Sign in once** only. Only use an endpoint you trust to carry the Hub login. HTTPS authenticates that endpoint, and a reverse proxy can see the traffic it terminates.

A gateway login is separate from a Hub session. Companion checks the public Hub health response before offering credentials and refuses redirects. A browser challenge or HTML sign-in page stops the flow. Cloudflare Access can require a [separate authorization cookie](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/authorization-cookie/). Opening a browser alone does not authenticate the native HTTP client or its WebSocket. This build has no interactive gateway broker or cookie import. Use the local address. Setup and the legacy Windows shell stay on the local Hub API port.

See [the client handoff](MAC_HUB_ACCOUNT_HANDOFF.md) for transport details, platform boundaries and physical checks.
