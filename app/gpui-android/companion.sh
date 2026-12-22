#!/usr/bin/env bash
# Build the standalone Companion APK on Linux or macOS. Windows uses suite.ps1 -CompanionOnly.
#
#   ./companion.sh [--abi arm64-v8a|x86_64] [--release] [--lab] [--install SERIAL]
#
# --lab builds a separate package that can only reach the simulated Hub in tests/hub.py.
# Needs a JDK 17+, cargo-ndk 4.1.2, and in ANDROID_HOME: platforms;android-35,
# build-tools;35.0.1, platform-tools and ndk;29.0.13113456.
set -euo pipefail
cd "$(dirname "$0")"

abi=arm64-v8a release=false lab=false serial=
while (($#)); do
    case $1 in
        --abi) abi=${2:?}; shift ;;
        --release) release=true ;;
        --lab) lab=true ;;
        --install) serial=${2:?}; shift ;;
        *) sed -n '2,8s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
    esac
    shift
done
[[ $abi == arm64-v8a || $abi == x86_64 ]] || { echo "Unknown ABI $abi" >&2; exit 2; }

: "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK}"
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/29.0.13113456}
tools=$ANDROID_HOME/build-tools/35.0.1
platform=$ANDROID_HOME/platforms/android-35/android.jar
suite=io.github.avias8.harmonyng.android
package=io.github.avias8.harmonyng.companion
label="Harmony-NG Companion"
features=companion-only
variant=debug
$release && variant=release
if $lab; then
    package+=.lab label="Harmony-NG Lab" features=companion-lab variant+=-lab
fi

version=$(sed -n 's/.*android:versionName="\([^"]*\)".*/\1/p' suite/AndroidManifest.xml)
for cargo in Cargo.toml companion/Cargo.toml; do
    grep -q "^version = \"$version\"$" "$cargo" || { echo "Versions differ in $cargo" >&2; exit 1; }
done

key=$HOME/.android/debug.keystore
if [[ ! -f $key ]]; then
    mkdir -p "$(dirname "$key")"
    keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias androiddebugkey \
        -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
fi

dest=target/companion-$abi-$variant
rm -rf "$dest"
mkdir -p "$dest"/{generated,classes}
flags=(ndk -t "$abi" --platform 29 -o "$dest/lib" build --locked --features "$features")
if $release; then
    flags+=(--release)
    # Keep local paths out of a build someone may share.
    root=$(cd ../.. && pwd)
    export CARGO_PROFILE_RELEASE_STRIP=symbols
    export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"$'\x1f'"--remap-path-prefix=$root=/harmony-ng"$'\x1f'"--remap-path-prefix=$HOME=/home/builder"
fi
cargo "${flags[@]}"
library=lib/$abi/libhng_quest.so
readelf=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-readelf)
"$readelf" --program-headers --wide "$dest/$library" |
    awk '$1 == "LOAD" { n++; if ($NF != "0x4000" && $NF != "0x10000") bad = 1 } END { exit !n || bad }' ||
    { echo "The native library needs 16 KB alignment" >&2; exit 1; }

# The Companion package renames the app, not its Java classes.
sed -e "s/package=\"$suite\"/package=\"$package\"/" \
    -e "s/android:name=\"\.HarmonyActivity\"/android:name=\"$suite.HarmonyActivity\"/" \
    -e "s/android:label=\"Harmony-NG\"/android:label=\"$label\"/" \
    -e '/android\.hardware\.usb\.host/d' suite/AndroidManifest.xml > "$dest/AndroidManifest.xml"
"$tools/aapt2" compile --dir suite/res -o "$dest/resources.zip"
"$tools/aapt2" link -I "$platform" --manifest "$dest/AndroidManifest.xml" -o "$dest/raw.apk" \
    --java "$dest/generated" --custom-package "$suite" --auto-add-overlay "$dest/resources.zip"
find suite/java "$dest/generated" -name '*.java' -print0 |
    xargs -0 javac -encoding UTF-8 --release 11 -Xlint:-options -cp "$platform" -d "$dest/classes"
jar cf "$dest/classes.jar" -C "$dest/classes" .
java -cp "$tools/lib/d8.jar" com.android.tools.r8.D8 --min-api 29 --lib "$platform" --output "$dest" "$dest/classes.jar"
jar uf "$dest/raw.apk" -C "$dest" classes.dex
jar uf "$dest/raw.apk" -C "$dest" "$library"
"$tools/zipalign" -f -P 16 4 "$dest/raw.apk" "$dest/aligned.apk"
apk=$dest/Harmony-NG-Companion-$version-$abi.apk
"$tools/apksigner" sign --ks "$key" --ks-key-alias androiddebugkey --ks-pass pass:android --out "$apk" "$dest/aligned.apk"
"$tools/apksigner" verify "$apk"
echo "Built $apk"
if [[ -n $serial ]]; then
    "$ANDROID_HOME/platform-tools/adb" -s "$serial" install -r "$apk"
fi
