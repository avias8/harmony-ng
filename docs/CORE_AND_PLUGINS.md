# Core and plugins

A new network device should normally ship as a plugin. Add a Hub feature only
when it needs shared state, resource arbitration or a hardware capability that
plugins cannot provide through the existing API. Keep each addition small enough
to justify its cost on Hubs that never install the plugin.

| Owner | Responsibility | Example |
| --- | --- | --- |
| Hub firmware | Radio ownership, input routing, activity execution, configuration, plugin lifecycle and shared network services | Run one discovery and pairing session, persist the selected device and update key maps. |
| Plugin manifest | Device matching, discovery filters, commands, default keys and declared capability requirements | Choose the mDNS service, map Menu to Home and specify which commands replace IR commands. |
| Plugin process | Vendor protocols, authentication, session secrets, reconnects and protocol-specific retries | Apple TV Companion Link and its credentials, or the Matter bridge and its fabric state. |
| Setup, web and mobile clients | User choices, status, progress and recovery instructions | Select a device and activities, enter a PIN, or show the Matter pairing QR code. |
| Remote firmware | Normal operation and optional setup controls | Send keys, display the saved activity layout and relay pairing input on capable remotes. |

## Network device setup

1. The Hub reads the installed [manifest](PLUGINS.md#network-pairing-fields)
   and runs the common mDNS or SSDP parser. A new vendor filter belongs in
   the manifest. A new transport needs an independent design review.
2. A client uses the [pairing session](API.md#311-network-device-pairing-session).
   The plugin performs the protocol handshake. Keep private credentials in
   plugin storage. Return only declared configuration fields to the Hub.
3. The Hub backs up existing files before the first configuration save. If an
   existing file cannot be backed up, setup stops. These backups cover local
   configuration. They cannot undo an external pairing or make multiple saves
   atomic.
4. The Hub applies the chosen activity and key changes and uses the existing
   remote configuration sync. Web and app setup work with existing remotes.
   This branch also lets capable remotes use the same session through the
   [RF protocol](HARMONY_RF_PROTOCOL.md). The Hub can request a connection
   when an activity starts. The
   plugin decides how to establish it.

## Review boundaries

- Matter uses a shared IPv6 capability where the firmware provides it. The
  bridge owns commissioning, fabrics and the mapping to Matter endpoints.
  Another IPv6 consumer should need no Matter code in the Hub.
- For Bluetooth, separate a host connection from a remote used as an input.
  The existing PS3 host profile must work with any input. Review the BD Remote
  input driver separately. Prefer plugin-defined actions and device mappings
  over new console-specific actions in the dispatcher.
- A catalog ID alone cannot establish that two packages share credentials or
  an upgrade path. Keep trusted download and compatibility rules in the app's
  bundled catalog. Never infer permission to replace an unknown implementation
  from its version number.
- Test discovery with captured or synthetic packets and pairing with a fake
  plugin socket. Include failure before configuration writes and both screen
  and screenless maps. Validate vendor handshakes separately on authorized
  hardware before shipping.
