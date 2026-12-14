# Companion authentication and reconnect checks

Run `python3 -B app/macos-companion/Tests/fixture.py 0 --lifecycle` from the repository root. The first line gives the port on 127.0.0.1. Use only the fixture account from the tests. Control routes exist only on the test server. They are outside the firmware API.

| Action on the fixture | Expected client behavior |
| --- | --- |
| Open the Hub without a login, then sign in | Show the ordinary login form on the first 401. Use the authenticated session for subsequent reads. |
| GET /api/test/offline, then request activity 3 | Show **Hub unavailable** on HTTP 503. Keep the saved grant. |
| GET /api/test/online, then refresh | Read the existing activity 2. No retry of the failed start. |
| GET /api/test/forbidden, then request activity 3 | Show **Administrator required** on HTTP 403. Keep the session. A new socket upgrade also receives 403 in this mode. |
| GET /api/test/online, then explicitly request activity 3 | Accept the single fresh start. |
| GET /api/test/expire, then read state | A previously valid bearer now receives 401. Show **Sign in again**, stop requests with that grant and cancel pending commands. |
| Sign in again, then GET /api/test/stats | Activity 3 is still active. Expect three attempted writes, one accepted write and one rejected bearer. Login and token issuance are excluded from the write counters. |

For a separate handshake check, use a new fixture and GET /api/test/socket-expired before opening the socket. HTTP reads still work and the upgrade alone returns 401. Compare with /api/test/forbidden, where ordinary HTTP reads should remain usable.

Run the independent `--reconnect` scenario with [activity-reconnect.json](activity-reconnect.json). Drop the socket after one command and one start. Restore the activity and its associated sleep timer together, even if the snapshot arrives twice. Verify exactly two sockets and the original two writes at GET /api/test/reconnect.

The Swift workflows in [Workflows.swift](../../app/macos-companion/Tests/Workflows.swift) and the Rust tests in [live.rs](../../app/gpui-ios/src/live.rs) start separate ephemeral fixtures. For firmware comparisons, pin the Hub, remote, plugins, browser and Companion revisions with the same scenarios. Keep the synthetic control routes out of production builds.

## Apple Companion and Hub 4.0.3

In the loopback server, the authenticated `--lifecycle` scenario includes the optional version 1 policy on `GET /api/auth/me`. The separate reconnect fixture omits the policy for compatibility with 4.0.2. Probe the account using its bearer. An open Hub can answer successfully without verifying a credential. Do not store that response as validation of a login.

- A new temporary session reports `expires_in` in seconds. The RC1 limit is 86,400 seconds from issuance. Requests do not extend it. Logout, restart, eviction or account changes can end it sooner.
- The optional `lifecycle` object describes the whole Hub. Never derive time remaining, token type or privileges from it. A restored session has no new issuance timestamp. Ignore unknown versions and tolerate missing fields.
- An account-owned personal token has no automatic expiry under the RC1 policy. The Hub still checks the account and role. An explicit personal token deletion needs a positive acknowledgement. A temporary logout cannot confirm it.
- Keep synthetic login values and the policy out of saved test artifacts containing real account data. Use only loopback fixtures for expiry, dropped connections and revocation.

The Apple tests cover old and new account responses, authentication disabled, unknown policy fields, rejected grants and explicit versus ambiguous removal. Run the Swift suites in `app/apple-shared` and `app/macos-companion`, and the Rust suite in `app/gpui-ios`. The optional Cargo feature `manual-hub-selection` skips saved-address probes and uses temporary password sign-in for device validation.
