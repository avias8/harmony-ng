#!/bin/sh
# Builds the GPUI experiment as an iOS app bundle, then installs and launches it.
#
#   scripts/build-ios.sh sim [SIMULATOR_UDID]      simulator (default: the booted one), debug build
#   TEAM=ABCDE12345 PROFILE=<path>.mobileprovision IDENTITY=<sha1> DEVICE=<udid> \
#     scripts/build-ios.sh device                  a connected iPhone or iPad, release build
#
# The device build is signed the way app/shell/scripts/ios-device-install.sh signs the Tauri app:
# with an existing development profile that covers the bundle id (a wildcard `TEAM.*` profile
# does) and lists the device. Nothing is created on the Apple developer account.
set -eu
cd "$(dirname "$0")/.."
BUNDLE_ID=com.harmony.hubcontrol.gpui
mode=${1:-sim}
export IPHONEOS_DEPLOYMENT_TARGET=15.0

case "$mode" in
  sim)
    target=aarch64-apple-ios-sim; profile=debug; flags= ;;
  device)
    : "${TEAM:?}" "${PROFILE:?}" "${IDENTITY:?}" "${DEVICE:?}"
    target=aarch64-apple-ios; profile=release; flags=--release ;;
  *) echo "usage: $0 sim [udid] | device" >&2; exit 2 ;;
esac

cargo build --target "$target" $flags
app="target/$target/$profile/HNG GPUI.app"
rm -rf "$app"
mkdir -p "$app"
cp "target/$target/$profile/hng-gpui" "$app/hng-gpui"
cp ios/Info.plist "$app/Info.plist"

if [ "$mode" = sim ]; then
  sim=${2:-booted}
  # The Keychain entitlement is linked into the binary (build.rs), as Xcode does.
  codesign --force --sign - "$app"
  xcrun simctl install "$sim" "$app"
  xcrun simctl launch "$sim" "$BUNDLE_ID"
  echo "Installed $app on simulator $sim"
  exit 0
fi

work=$(mktemp -d)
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
cp "$PROFILE" "$app/embedded.mobileprovision"
codesign --force --sign "$IDENTITY" --entitlements "$work/ent.plist" --timestamp=none "$app"
codesign --verify --strict "$app"
rm -rf "$work"
for attempt in 1 2 3; do
  xcrun devicectl device install app --device "$DEVICE" "$app" && break
  [ "$attempt" = 3 ] && exit 1
  sleep 5
done
xcrun devicectl device process launch --device "$DEVICE" "$BUNDLE_ID"
