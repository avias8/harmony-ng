# AppleHubKit

Shared Swift client for Harmony-NG by iranl and contributors. The library has no UI dependency. See [the Hub API](../../docs/API.md) and [the TV example](../tvos/TV/Session.swift).

Create one `HubClient(address:)` per Hub session. Plain names, IP addresses and HTTP URLs default to port 8089. Specify HTTPS for a TLS proxy. Credentials in URLs, redirects, query strings and base paths are rejected. HTTP is unencrypted. Use a trusted LAN.

Call `status()` first. On `HubError.unauthorized`, call `login(username:password:)` and retry. The actor holds the bearer token in memory. Call `logout()` before discarding the session. Avoid overlapping authorization changes. The client uses an ephemeral URLSession by default and accepts an injected session for tests.

Read `activities()`, `devices()` and `currentActivity()`. Activity changes are asynchronous on the Hub. Refresh state after `start(activityID:)` or `powerOff()`. A state of 1 or 3 denotes a transition. For an admin session choose a paired RF slot, preferring a screen, and call `mapping(slot:)`. For other sessions use `RemoteMapping()`. Pass only the activity's devices to `command(for:activityID:devices:)`. Explicit blank and unsupported bindings suppress guesses. Submit the returned device ID and name through `send(deviceID:command:)`.

PS3 input registration requires compatible firmware. A missing `bd_remote` before registration is normal. Call `pairPS3()` only on explicit user action, then poll `bluetooth()` for a nonzero address. A 404 on registration indicates missing firmware support.

Run `swift test --scratch-path /tmp/harmony-tv-kit` here. Tests use a synthetic URLProtocol and never connect to a Hub.
