# Mac & Apple Auth / Setup Release To-Do

Follow-up work to execute on a macOS workstation against branch `staging/mac-setup-0.60` (synced with `main`) so Mac Setup, Mac Companion, iOS, tvOS, visionOS, and watchOS ship with the unified `1–63` `[A-Za-z0-9_.@+-]` auth, PAT Keychain binding, Apple Passwords AutoFill, and SSH recovery updates.

---

## 1. Shared Apple Auth Layer (`app/apple-shared` / `AppleHubKit`)
- [ ] Run `swift test --package-path app/apple-shared` on macOS to verify:
  - `HubLogin.validUsername(_:)` accepts `admin` and email usernames (`user+home@example.com`) up to 63 ASCII bytes from `[A-Za-z0-9_.@+-]`.
  - `HubLogin.fill(username:password:)` and `HubClient.login(username:password:)` trim surrounding whitespace cleanly.
  - `HubKeychain` `unitID` helpers (`key(forUnitID:)`, `read(unitID:)`, `add(_:forUnitID:)`, `remove(unitID:)`) work and pass `HubLoginTests`.
- [ ] Run `python3 app/apple-passwords/check_domains.py --live` to confirm `https://harmony-ng.downwithmusk.ca/.well-known/apple-app-site-association` lists all active Mac and iOS bundle IDs.

## 2. Mac Setup `0.60.0` (Apple Silicon `arm64` + Intel `x86_64`)
- [ ] Verify unified `hub_login.rs` Setup login flow on macOS:
  - Pre-fills `admin`, accepts email usernames, keeps password inputs intact on validation/Hub error, renders macOS **AutoFill** button (`macos::autofill_button`), and exposes **Recover your Hub › Reset Hub web UI sign-in over SSH** (`Recovery::ResetLogin`).
- [ ] Build, Developer ID sign (with `IDENTITY` and optional `HNG_MAC_PROFILE` for website-matched AutoFill), notarize, and package both `macos-arm64` and `macos-x86_64` owner-setup `0.60.0` archives:
  ```sh
  sh app/desktop/scripts/release-mac.sh \
    --arch both \
    --output dist/mac-0.60.0 \
    --notarize "<NOTARYTOOL_KEYCHAIN_PROFILE>"
  ```
- [ ] Smoke-test both extracted bundles (`./Harmony-NG Setup.app/Contents/MacOS/harmony-ng-setup --preview` and `--check-bundle --require-owner-setup`).
- [ ] Publish `Harmony-NG-Setup-0.60.0-macos-arm64.zip`, `Harmony-NG-Setup-0.60.0-macos-x86_64.zip`, and their `.sha256` files to a GitHub release.

## 3. Mac Companion (`app/macos-companion`)
- [ ] Wire `HubLogin.validUsername(_:)` and inline username format guidance (`admin` or email address, `1–63` characters `[A-Za-z0-9_.@+-]`) into the Mac Companion sign-in sheet.
- [ ] Migrate `app/macos-companion/Sources/Session.swift` from origin-keyed `enum Vault` session storage to `AppleHubKit`'s `HubKeychain` `unitID`-keyed PAT storage (`read(unitID:)` / `add(_:forUnitID:)` / `remove(unitID:)`) so DHCP IP changes do not lose saved access and token revocation tracks the verified token ID.
- [ ] Add an optional `--arch x86_64` / universal build mode to `app/macos-companion/build.sh` if distributing Mac Companion to Intel Macs as well as Apple Silicon.
- [ ] Run `swift test --package-path app/macos-companion`, sign with `IDENTITY` + `HNG_MAC_PROFILE` (`app/apple-passwords/sign.py` now uses `--timestamp`), notarize, and publish an updated Mac Companion DMG.

## 4. iOS & iPadOS Companion (`app/gpui-ios`)
- [ ] Run `cargo test --manifest-path app/gpui-ios/Cargo.toml` on macOS (verifying `check_turn_on` email username acceptance and the HTTP `400` `"32 bytes"` friendly error in `app/gpui-ios/src/plugins.rs`).
- [ ] Test on a physical iPhone/iPad:
  - First-account setup (`plugin_screen.rs`) pre-fills `admin`, accepts email usernames (`user+home@example.com`), and uses `TextContentType::Password` so iOS does not trigger premature Apple Passwords save sheets before Hub confirmation.
  - Main sign-in (`sign_in_screen.rs`) fills cleanly from Apple Passwords AutoFill, trims whitespace, stores the issued PAT behind Face ID / Touch ID Keychain access control, and shows upgrade guidance if targeting older 31-byte Hub firmware.
- [ ] Adopt `unitID`-bound Keychain lookup (matching `HubKeychain` `unitID` helpers) so DHCP IP changes keep saved logins without risking token replay to another unit at a reused IP.
- [ ] Build, sign (with Associated Domains profile), and publish an updated IPA / TestFlight build.

## 5. tvOS, visionOS & watchOS (`app/tvos`, `app/visionos`, `app/watchos`)
- [ ] Run Swift test suites for `app/tvos`, `app/visionos`, and `app/watchos` against the updated `AppleHubKit` (`HubClient.login` trimming and `HubLogin.validUsername(_:)`).
- [ ] Adopt `HubKeychain` `unitID` helpers in:
  - `app/tvos/TV/Session.swift`
  - `app/visionos/Vision/Core/Session.swift`
  - `app/watchos/Watch/HubAccessStore.swift`
- [ ] Rebuild and ship updated TestFlight / Xcode source archives (`Harmony-NG · Vision Pro` tokens are now also listed & revocable from Desktop Setup's **Other remembered apps** view).

## 6. End-to-End Hardware Smoke Test (Setup → Companion → Recovery)
- [ ] Enable Hub sign-in in Setup using an email username (e.g. `user+home@example.com`) and save the credential in Apple Passwords.
- [ ] Sign in on Mac Companion and iOS via Apple Passwords AutoFill; confirm remembered token issuance succeeds and appears under Desktop Setup **Other remembered apps**.
- [ ] Revoke a companion device token from Desktop Setup and verify the companion transitions cleanly back to a single sign-in prompt.
- [ ] Lock out an account intentionally and verify owner SSH recovery via both `hng hub reset-auth` and Setup **Recover your Hub › Reset Hub web UI sign-in over SSH** (`DisableAuth` and `SetAdmin`).
