#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
mode=${1:-release}
cargo build --locked --release --manifest-path ../input-editor/Cargo.toml --target-dir .build/input
swift build -c "$mode" -Xswiftc -DHNG_INPUT -Xswiftc -I -Xswiftc "$PWD/../input-editor/include" -Xlinker "$PWD/.build/input/release/libhng_input_editor.a"
bin=$(swift build -c "$mode" --show-bin-path)
app="$PWD/build/Harmony-NG Companion.app"
res="$app/Contents/Resources"
mkdir -p "$app/Contents/MacOS" "$res"
cp "$bin/HarmonyMac" "$app/Contents/MacOS/"
cp Info.plist "$app/Contents/"
cp ../../LICENSE ../gpui-ios/assets/products/*.png "$res/"
python3 photos.py > "$res/photos.json"
icons=.build/AppIcon.iconset
mkdir -p "$icons"
for size in 16 32 128 256 512; do
 for scale in 1 2; do
  suffix=""
  if [[ $scale == 2 ]]; then suffix=@2x; fi
  sips -Z $((size*scale)) ../gpui-ios/ios/Assets.xcassets/AppIcon.appiconset/Harmony-NG.png --out "$icons/icon_${size}x${size}$suffix.png" >/dev/null
 done
done
iconutil -c icns "$icons" -o "$res/AppIcon.icns"
# For website-matched AutoFill, specify a matching Mac profile and signing identity.
if [ -n "${HNG_MAC_PROFILE:-}" ]; then
  : "${IDENTITY:?Set IDENTITY to the certificate for HNG_MAC_PROFILE}"
  python3 ../apple-passwords/sign.py mac "$app"
else
  if [ -f "$app/Contents/embedded.provisionprofile" ]; then
    unlink "$app/Contents/embedded.provisionprofile"
  fi
  codesign --force --sign - "$app"
  codesign --verify --strict "$app"
fi
echo "$app"
