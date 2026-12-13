#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
mode=${1:-release}
swift build -c "$mode"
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
codesign --force --sign - "$app"
echo "$app"
