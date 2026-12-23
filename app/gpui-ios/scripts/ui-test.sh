#!/bin/sh
# Builds the app for a new simulator of the named kind and runs the UI tests on it, against the
# simulated Hub. Pictures and results go to OUTPUT.
#
#   scripts/ui-test.sh "iPad Pro 11-inch" OUTPUT
set -eu
cd "$(dirname "$0")/.."
kind=$1; out=$2
mkdir -p "$out"
case "$kind" in iPhone*) tests=PhoneTests ;; *) tests=PadTests ;; esac
type=$(xcrun simctl list devicetypes -j | KIND="$kind" python3 -c '
import json, os, sys
kinds = [d for d in json.load(sys.stdin)["devicetypes"] if d["name"].startswith(os.environ["KIND"])]
# The very name wins, so that "iPhone 17 Pro" is not the Pro Max.
print(max(kinds, key=lambda d: (d["name"] == os.environ["KIND"], d["minRuntimeVersion"]))["identifier"])')
runtime=$(xcrun simctl list runtimes available -j | python3 -c '
import json, sys
ios = [r for r in json.load(sys.stdin)["runtimes"] if r["platform"] == "iOS"]
print(max(ios, key=lambda r: [int(n) for n in r["version"].split(".")])["identifier"])')
echo "$type on $runtime"
sim=$(xcrun simctl create "HNG UI test" "$type" "$runtime")
hub=
trap '[ -z "$hub" ] || kill "$hub"; xcrun simctl delete "$sim"' EXIT
xcrun simctl boot "$sim"
xcrun simctl bootstatus "$sim" -b

python3 ../macos-companion/Tests/fixture.py 18189 --log-socket > "$out/hub.log" 2>&1 & hub=$!
scripts/build-ios.sh sim "$sim"
id=com.harmony.hubcontrol.gpui
xcrun simctl terminate "$sim" "$id" || true
data="$(xcrun simctl get_app_container "$sim" "$id" data)/Library/Application Support/hng-gpui"
mkdir -p "$data"
printf http://127.0.0.1:18189 > "$data/hub"
printf off > "$data/cover-art"

xcodegen generate --quiet --spec ios/uitests/project.yml
status=0
xcodebuild test -project ios/uitests/UITests.xcodeproj -scheme UITests \
  -destination "platform=iOS Simulator,id=$sim" -parallel-testing-enabled NO -only-testing:"UITests/$tests" \
  -derivedDataPath target/uitests -resultBundlePath "$out/results.xcresult" \
  CODE_SIGNING_ALLOWED=YES CODE_SIGN_IDENTITY=- > "$out/xcodebuild.log" 2>&1 || status=$?
grep -E "Test Case|error:|\*\* TEST" "$out/xcodebuild.log" || tail -40 "$out/xcodebuild.log"
xcrun xcresulttool export attachments --path "$out/results.xcresult" --output-path "$out/pictures" || true
exit $status
