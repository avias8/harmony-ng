#!/bin/bash
# Save pictures of every screen of a debug build, against the loopback fixture.
# usage: ./shots.sh OUTPUT_FOLDER [screen,screen…]
# The copy has its own bundle identifier, so the settings and Keychain of an installed app stay apart.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p "$1"
out=$(cd "$1" && pwd)
app="$PWD/build/shots/Harmony-NG Shots.app"
mkdir -p build/shots
ditto "build/Harmony-NG Companion.app" "$app"
plutil -replace CFBundleIdentifier -string org.harmony-ng.MacCompanion.shots "$app/Contents/Info.plist"
codesign --force --sign - "$app" 2>/dev/null
port=${HNG_FIXTURE_PORT:-18207}
python3 Tests/fixture.py "$port" > /dev/null &
hub=$!
trap 'kill $hub' EXIT
sleep 1
HNG_FIXTURE_PORT="$port" HNG_SHOTS="$out" HNG_SHOTS_ONLY="${2:-}" "$app/Contents/MacOS/HarmonyMac" -fixture -ApplePersistenceIgnoreState YES ${HNG_SHOTS_SIZE:+-displaySize $HNG_SHOTS_SIZE}
