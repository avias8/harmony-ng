#!/bin/bash
# Uses the menu bar menu of a debug build against the loopback fixture: windows, activities,
# an outage and switching Hubs. The menu shows on screen for a moment each time.
# usage: ./build.sh debug && Tests/menu-bar.sh
set -euo pipefail
cd "$(dirname "$0")/.."
app="$PWD/build/shots/Harmony-NG Shots.app"
mkdir -p build/shots
ditto "build/Harmony-NG Companion.app" "$app"
plutil -replace CFBundleIdentifier -string org.harmony-ng.MacCompanion.shots "$app/Contents/Info.plist"
codesign --force --sign - "$app" 2>/dev/null
port=${HNG_FIXTURE_PORT:-18208}
hub() { python3 Tests/fixture.py "$port" > /dev/null 2>&1 & hub=$!; }
hub
trap 'kill $hub 2>/dev/null' EXIT
sleep 1
while IFS= read -r line; do
  case $line in
    DROP) kill "$hub"; wait "$hub" 2>/dev/null || true ;;
    RESTORE) hub ;;
    *) echo "$line"; case $line in FAIL*) bad=1 ;; esac ;;
  esac
done < <(HNG_MENU_CHECK=1 HNG_FIXTURE_PORT="$port" HNG_SHOTS="${HNG_SHOTS:-}" \
  "$app/Contents/MacOS/HarmonyMac" -fixture -ApplePersistenceIgnoreState YES 2>/dev/null; echo "exit $?")
exit "${bad:-0}"
