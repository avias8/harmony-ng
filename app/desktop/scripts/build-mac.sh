#!/bin/sh
# Builds the setup app as a macOS app bundle: target/release/Harmony-NG Setup.app.
#
#   scripts/build-mac.sh                 release build, signed ad hoc (runs on this Mac)
#   scripts/build-mac.sh --into <dir>    and copies the bundle into a Harmony-NG folder (a release
#                                        unpacked or a checkout), where the app finds its files
#   scripts/build-mac.sh --open          and opens it (from the folder, with --into)
#   IDENTITY=<sha1> scripts/build-mac.sh   sign with that certificate instead
#
# Not notarized: a copy downloaded on another Mac needs right-click > Open the first time.
# Nothing is uploaded and nothing is created on the Apple developer account.
set -eu
cd "$(dirname "$0")/.."
into= open_it= owner_setup=
while [ $# -gt 0 ]; do
  case "$1" in
    --owner-setup) owner_setup=1; shift ;;
    --into) into=$2; shift 2 ;;
    --open) open_it=1; shift ;;
    *) echo "usage: $0 [--owner-setup] [--into <harmony-ng folder>] [--open]" >&2; exit 2 ;;
  esac
done
export MACOSX_DEPLOYMENT_TARGET=12.0

# GPUI 0.3 uses NoopTextSystem on macOS without this platform feature.
features=gpui_platform/font-kit
if [ -n "$owner_setup" ]; then
  : "${HNG_REMOTE_SHA256:?Pin the final update-only helper before building owner Setup}"
  export HNG_EXISTING_REMOTES_ONLY=1
  features=$features,owner-setup
fi
cargo build --release --locked --features "$features"
app="target/release/Harmony-NG Setup.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/harmony-ng-setup "$app/Contents/MacOS/harmony-ng-setup"
cp macos/Info.plist "$app/Contents/Info.plist"

# The icon: the app icon of the repository, at every size macOS asks for
work=$(mktemp -d)
iconset="$work/AppIcon.iconset"
mkdir "$iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s ../../android-app/icon.png --out "$iconset/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  [ $d -le 512 ] && sips -z $d $d ../../android-app/icon.png --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
rm -rf "$work"

# For website-matched AutoFill, specify a matching Mac profile and signing identity.
if [ -n "${HNG_MAC_PROFILE:-}" ]; then
  : "${IDENTITY:?Set IDENTITY to the certificate for HNG_MAC_PROFILE}"
  python3 ../apple-passwords/sign.py mac "$app"
else
  if [ -f "$app/Contents/embedded.provisionprofile" ]; then
    unlink "$app/Contents/embedded.provisionprofile"
  fi
  codesign --force --options runtime --sign "${IDENTITY:--}" --timestamp=none "$app"
  codesign --verify --strict "$app"
fi
echo "Built $app"

if [ -n "$into" ]; then
  [ -f "$into/tools/root_hub_usb.py" ] || { echo "$into is not a Harmony-NG folder (no tools/root_hub_usb.py)" >&2; exit 1; }
  rm -rf "$into/Harmony-NG Setup.app"
  cp -R "$app" "$into/"
  app="$into/Harmony-NG Setup.app"
  echo "Copied to $app"
fi
[ -z "$open_it" ] || open "$app"
