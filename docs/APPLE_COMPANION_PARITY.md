# Apple Companion parity review

Base `avias8/harmony-ng` / `staging/unified-4.0.3` at `f8e8c92725e7df7d8063757d6648d73820932258`. The shared Rust mapper remains at the unified revision. Opal's local `73edb220` was unavailable.

## Feature matrix

**Yes** means implemented in this checkout. **Partial** describes a narrower workflow. **Missing** identifies a gap. **Other** means intentionally handled on another platform. These entries describe code paths. See the validation scope below for what actually ran.

| Feature | Mac SwiftUI | Mac GPUI | iPhone / iPad | Apple Watch | Apple TV | Vision Pro |
|---|---|---|---|---|---|---|
| Hub discovery and switching | Yes | Yes | Yes | Partial, known addresses and IDs | Yes | Yes |
| Remembered access | Yes | Yes | Yes | Yes | Yes | Yes, optional device grant |
| Activity launch, state and direct device commands | Yes | Yes | Yes | Yes, Crown volume | Yes, focus and selection | Yes, spatial controls |
| RF and Bluetooth status | Yes | Yes | Yes | Yes, refresh on open | Yes | Yes |
| Live physical key feedback | Yes | Yes | Yes | Missing | Missing | Partial, latest key text |
| IR library and JSON imports | Yes | Yes via Apple sheet | Yes | Other | Other | Other |
| Device and input plugins | Yes | Yes | Yes | Other | Partial, status | Other |
| Apple TV pairing with IR combination | Partial, opens Setup | Yes in desktop equipment | Yes | Other | Other | Other |
| PS3 and RF assignment editing | Yes | Yes via shared editor | Yes | Other, summary | Other | Partial, PS3 read-only |
| Matter overrides | Yes | Yes | Yes | Partial, configured labels | Other | Partial, configured labels |
| Touchscreen command filtering and restore | Yes | Yes | Yes | Other | Other | Other |
| Activity and device editing | Yes | Yes | Yes | Other | Yes, including sequences | Partial, rename with conflict checks and readback |

Mac Setup remains a separate configuration target. The Rust desktop equipment tests cover pairing and combining, editor safeguards and hardware layouts. The SwiftUI Mac plugin shelf delegates Apple TV combination to Setup. The GPUI Mac port of the mobile client and the desktop Companion binary are distinct builds. No live READYWARE lookup was enabled.

## Mac Companion since this review

The SwiftUI app is the Mac Companion. It has since gained input switching, activity Help, device removal, and plugin pairing, controls and settings in the app. The matrix above keeps the state at the reviewed revision.

## Operational boundaries

- Apple Watch supports explicit checks of known addresses and firmware-style Hub IDs. These probes use HTTP status without credentials. Unknown-Hub browsing is missing. [Apple TN3135](https://developer.apple.com/documentation/technotes/tn3135-low-level-networking-on-watchos) restricts Bonjour for standalone watch apps. An opt-in phone handoff needs an agreed delivery path and should convey only a user-confirmed address.
- Watch and TV use the first screen-equipped RF layout, falling back to the first RF handset when available to the account. Explicit blank bindings suppress guessed commands. Ambiguous combined commands require a mapped selector or a direct inventory choice. Watch and Vision Matter labels describe stored assignments and do not imply bridge availability.
- TV Control sends on selection. Focus alone has no side effects. Reconnect fetches state and inventory, never a queued command. Switch to Activities, Devices or Remotes for configuration.
- Vision Pro uses the Apple device-only, origin-scoped Keychain implementation. Switching preserves remembered access. Forget removes it locally and requests remote revocation. The PS3 viewer uses the registered photo and hotspot data, validates the digest and accepts selection from a list. It cannot write assignments. The user must edit complex mappings on Mac, iPhone or iPad.
- The AutoFill website remains an identifier. AppleHubKit rejects it as a Hub destination and refuses redirects. No new firmware endpoints or mapping formats were added.

## Local validation

| Suite | Passed | Scope |
|---|---:|---|
| AppleHubKit | 24 | 21 Swift Testing and 3 XCTest, including AutoFill destination rejection and routing |
| Watch | 24 | 17 session and 7 simulator UI tests, including onboarding, sign-in, control, timer and recovery |
| TV | 18 | 11 session and 7 simulator UI tests, including control availability, focus, login and sequence editing |
| Vision | 6 | Host URLProtocol fixtures, injected credential vault, button events and session isolation |
| Mac native | 9 | Swift loopback workflows, switching and reconnect |
| Device Library | 11 | Archive, READYWARE JSON, learned command protection, interrupted import and activity membership |
| GPUI mobile | 85 | Rust host tests |
| Desktop | 105 | Rust host tests across three binaries, six ignored |
| Input editor | 24 | Rust fixture tests counted once, plus separate Swift checks |

The table counts suite executions across targets. Shared cases can run in several suites. UI suites ran in stages with targeted reruns after changes. The Swift editor fixture verified all 51 PS3 coordinates, late Hub change, role loss, missing acknowledgement, changed inventory and readback, and Elite visibility restoration. The Companion layout test covers HA1/HA2 on the left, HA3/HA4 on the right and the centred dimmer.

Mac Setup 0.3.0 (4), native Companion 1.0 (1), mobile GPUI Mac 0.1.0 (1) and desktop Companion debug compiled. Unsigned generic Release builds and Debug simulator builds compiled for iOS/iPadOS 1.0.0 (7), watchOS 1.0.0 (1), tvOS 1.0.0 (5) and visionOS 1.0.0 (1). These are local project values. Assign new distribution build numbers before any future submission.

Mac bundles passed local signature checks. Eight remote images were verified in the Mac bundles and universal iOS simulator binary. Both Vision bundles preserved the registered PS3 digest. The standalone Setup bundle check returned **Missing Hub files**. Opal should run `Harmony-NG Setup.app/Contents/MacOS/harmony-ng-setup --check-bundle` next to the matching **Hub files** release folder.

## Remaining validation

Screenshots came from fictional loopback Hubs and isolated native editor previews. iPhone and iPad used the standalone editor preview. There was no full mobile onboarding walkthrough, GPUI or Setup visual walkthrough, visionOS runtime, real Keychain test on Vision, or physical device test. Verify Crown responsiveness, watch network resolution, real Siri Remote navigation, spatial targeting, multi-handset routing, Matter bridge state, Bluetooth pairing and hardware readback before release.

After integrating `73edb220`, rerun desktop equipment tests and `app/input-editor/check.sh` with both PS3 and Elite fixture captures. Recheck Matter validation against the bridge inventory, older shared Bluetooth mapping, scoped PS3 overrides and RF touchscreen restoration. No companion work requires a Hub API change.
