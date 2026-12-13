#!/bin/sh
# Builds the iOS app unsigned, signs it with an existing development profile and installs it on a
# connected iPhone or iPad. Nothing is created on the Apple developer account (no App ID, no
# profile): the profile must already cover the bundle id (a wildcard `TEAM.*` profile does) and
# list the device.
#
#   TEAM=ABCDE12345 PROFILE=~/Library/.../<uuid>.mobileprovision \
#   IDENTITY=<sha1 of an "Apple Development" certificate> DEVICE=<udid> \
#   app/shell/scripts/ios-device-install.sh
#
# `security find-identity -v -p codesigning` lists identities, `xcrun devicectl list devices`
# devices.
set -eu
: "${TEAM:?}" "${PROFILE:?}" "${IDENTITY:?}" "${DEVICE:?}"
BUNDLE_ID=com.harmony.hubcontrol
cd "$(dirname "$0")/.."

cargo tauri ios build --debug --target aarch64 --no-sign
work=$(mktemp -d)
unzip -q gen/apple/build/arm64/Harmony-NG.ipa -d "$work"
app="$work/Payload/Harmony-NG.app"

cat > "$work/ent.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>application-identifier</key><string>$TEAM.$BUNDLE_ID</string>
  <key>com.apple.developer.team-identifier</key><string>$TEAM</string>
  <key>get-task-allow</key><true/>
  <key>keychain-access-groups</key><array><string>$TEAM.$BUNDLE_ID</string></array>
</dict></plist>
PLIST

python3 ../apple-passwords/sign.py ios "$PROFILE" "$work/ent.plist"
cp "$PROFILE" "$app/embedded.mobileprovision"
codesign --force --sign "$IDENTITY" --entitlements "$work/ent.plist" --timestamp=none "$app"
codesign --verify --strict "$app"
# Over Wi-Fi the transfer is sometimes reset: try three times.
for attempt in 1 2 3; do
  xcrun devicectl device install app --device "$DEVICE" "$app" && break
  [ "$attempt" = 3 ] && exit 1
  sleep 5
done
xcrun devicectl device process launch --device "$DEVICE" "$BUNDLE_ID"
rm -rf "$work"
