#!/bin/bash
# Package Harmony-NG for TestFlight, or just validate an unsigned archive.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
  cat <<'HELP'
Usage: TEAM=<Apple team ID> scripts/ios_testflight_release.sh [options]
  --build-name X.Y.Z    Marketing version (default 1.0.0)
  --build-number N      Positive build number (default 1)
  --no-codesign         Archive locally without signing or contacting Apple
  --upload              Send to App Store Connect (internal-only by default)
  --external            Allow external beta review and App Store distribution
By default, export a signed local IPA. Signing allows Xcode to manage provisioning.
HELP
}

version=1.0.0
build=1
mode=export
internal=true
while (($#)); do
  case "$1" in
    --build-name) version=${2:?Missing version}; shift 2 ;;
    --build-number) build=${2:?Missing build number}; shift 2 ;;
    --external) internal=false; shift ;;
    --no-codesign|--upload)
      if [[ $mode != export ]]; then usage >&2; exit 2; fi
      if [[ $1 == --upload ]]; then mode=upload; else mode=unsigned; fi
      shift ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
done
if ! [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $build =~ ^[1-9][0-9]*$ ]]; then
  usage >&2; exit 2
fi
if [[ $mode == unsigned ]]; then
  signing=(CODE_SIGNING_ALLOWED=NO)
else
  if ! [[ ${TEAM:-} =~ ^[A-Z0-9]{10}$ ]]; then
    echo 'Set TEAM to your 10-character Apple developer team ID.' >&2
    exit 2
  fi
  signing=(-allowProvisioningUpdates "DEVELOPMENT_TEAM=$TEAM")
fi

command -v xcodegen >/dev/null || { echo "Install XcodeGen with brew install xcodegen" >&2; exit 1; }
out="$PWD/target/testflight"
mkdir -p "$out"
run=$(mktemp -d "$out/$version-$build-$mode.XXXXXX")
archive="$run/Harmony-NG.xcarchive"
app="$archive/Products/Applications/Harmony-NG.app"
echo "Harmony-NG $version ($build) · $mode · $run"
xcodegen generate --spec ios/project.yml
xcodebuild -quiet -project ios/Harmony-NG.xcodeproj -scheme Harmony-NG \
  -configuration Release -destination 'generic/platform=iOS' \
  -derivedDataPath "$out/DerivedData" -archivePath "$archive" \
  "MARKETING_VERSION=$version" "CURRENT_PROJECT_VERSION=$build" "${signing[@]}" archive

check() {
  if [[ $(plutil -extract "$1" raw "$app/Info.plist") != "$2" ]]; then
    echo "Unexpected $1 in $app" >&2; exit 1
  fi
}
check CFBundleIdentifier com.avias8.harmonyng
check CFBundleShortVersionString "$version"
check CFBundleVersion "$build"
check CFBundleIcons.CFBundlePrimaryIcon.CFBundleIconName AppIcon
check CFBundleIcons~ipad.CFBundlePrimaryIcon.CFBundleIconName AppIcon
plutil -lint "$app/PrivacyInfo.xcprivacy"
test -s "$app/Assets.car"
cmp ../../LICENSE "$app/LICENSE"
uuid() { xcrun dwarfdump --uuid "$1" | awk '/^UUID:/ {print $2}'; }
binary_uuid=$(uuid "$app/Harmony-NG")
symbol_uuid=$(uuid "$archive/dSYMs/Harmony-NG.app.dSYM")
if [[ -z $binary_uuid || $binary_uuid != "$symbol_uuid" ]]; then
  echo 'Missing or mismatched archive symbols' >&2; exit 1
fi
echo "Verified archive $archive"
if [[ $mode == unsigned ]]; then exit 0; fi
codesign --verify --strict "$app"

# External builds must be explicitly requested. This never submits to review.
cat >"$run/ExportOptions.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>$mode</string>
  <key>teamID</key><string>$TEAM</string>
  <key>signingStyle</key><string>automatic</string>
  <key>testFlightInternalTestingOnly</key><$internal/>
  <key>manageAppVersionAndBuildNumber</key><false/>
  <key>uploadSymbols</key><true/>
</dict></plist>
PLIST
xcodebuild -exportArchive -allowProvisioningUpdates -archivePath "$archive" \
  -exportPath "$run/export" -exportOptionsPlist "$run/ExportOptions.plist"
if [[ $mode == export ]]; then
  test -s "$run/export/Harmony-NG.ipa"
  echo "TestFlight IPA (internal only: $internal) $run/export/Harmony-NG.ipa"
else
  echo "Uploaded $version ($build) for TestFlight (internal only: $internal). Check processing in App Store Connect."
fi
