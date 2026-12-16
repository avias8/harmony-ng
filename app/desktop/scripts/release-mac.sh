#!/bin/sh
# Build, sign, optionally notarize, and package macOS Setup owner releases (arm64 and x86_64).
#
# Usage:
#   sh app/desktop/scripts/release-mac.sh [options]
#     --arch <both|universal|arm64|x86_64>   Target macOS architectures (default: both)
#     --full                       Factory Hub and touchscreen installation too (default: owner key only)
#     --output <dir>               Destination directory for ZIP + .sha256 (default: app/desktop/dist)
#     --runtime <dir>              Directory holding setup-runtime-v<HUB_VERSION>.zip
#                                  (default: download from setup-runtime-v<HUB_VERSION> release via gh)
#     --notarize <profile>         Submit each ZIP to xcrun notarytool with this keychain profile
#
# Environment variables:
#   IDENTITY          Developer ID Application cert SHA-1 / name (default: "-" ad-hoc)
#   HNG_MAC_PROFILE   Optional Mac provisioning profile with Associated Domains (for AutoFill)
set -eu

SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)
DESKTOP_DIR=$(cd "$SCRIPT_DIR/.." && pwd)
REPO_ROOT=$(cd "$DESKTOP_DIR/../.." && pwd)

PYTHON=${PYTHON:-python3}
ARCH_MODE=both
OUT_DIR="$DESKTOP_DIR/dist"
RUNTIME_DIR=
NOTARY_PROFILE=
PROFILE=--owner-setup

while [ $# -gt 0 ]; do
  case "$1" in
    --arch) ARCH_MODE=${2:?missing --arch value}; shift 2 ;;
    --full) PROFILE=--full; shift ;;
    --output) OUT_DIR=${2:?missing --output value}; shift 2 ;;
    --runtime) RUNTIME_DIR=${2:?missing --runtime value}; shift 2 ;;
    --notarize) NOTARY_PROFILE=${2:?missing --notarize profile}; shift 2 ;;
    -h|--help)
      sed -n '2,18p' "$0"
      exit 0
      ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done

case "$ARCH_MODE" in
  both) ARCHS="arm64 x86_64" ;;
  universal|arm64|x86_64) ARCHS="$ARCH_MODE" ;;
  *) echo "Unsupported --arch '$ARCH_MODE' (expected both, universal, arm64, or x86_64)" >&2; exit 2 ;;
esac

if [ "$(uname -s)" != "Darwin" ]; then
  echo "release-mac.sh must run on macOS." >&2
  exit 1
fi

VERSION=$("$PYTHON" -c 'import tomllib, pathlib; print(tomllib.loads(pathlib.Path(r"'"$DESKTOP_DIR/Cargo.toml"'").read_text("utf8"))["package"]["version"])')
HUB_VERSION=$(tr -d '[:space:]' < "$DESKTOP_DIR/assets/hub-version.txt")
RUNTIME_ZIP="setup-runtime-v${HUB_VERSION}.zip"

if [ -z "$RUNTIME_DIR" ]; then
  RUNTIME_DIR="$DESKTOP_DIR/target/runtime-inputs"
  mkdir -p "$RUNTIME_DIR"
  if [ ! -f "$RUNTIME_DIR/$RUNTIME_ZIP" ]; then
    echo "==> Downloading $RUNTIME_ZIP from avias8/harmony-ng release setup-runtime-v${HUB_VERSION}..."
    gh release download "setup-runtime-v${HUB_VERSION}" \
      --repo avias8/harmony-ng \
      --pattern "$RUNTIME_ZIP" \
      --dir "$RUNTIME_DIR"
  fi
fi
[ -f "$RUNTIME_DIR/$RUNTIME_ZIP" ] || { echo "Missing $RUNTIME_DIR/$RUNTIME_ZIP" >&2; exit 1; }

if [ -z "${HNG_REMOTE_PHOTOS:-}" ]; then
  PHOTOS_DIR="$DESKTOP_DIR/target/remote-photos"
  if "$PYTHON" -B "$SCRIPT_DIR/windows_release.py" photos --folder "$PHOTOS_DIR" 2>/dev/null; then
    export HNG_REMOTE_PHOTOS="$PHOTOS_DIR"
  elif [ -d "$REPO_ROOT/app/gpui-ios/assets/products" ]; then
    export HNG_REMOTE_PHOTOS="$REPO_ROOT/app/gpui-ios/assets/products"
  fi
fi

mkdir -p "$OUT_DIR"

for arch in $ARCHS; do
  case "$arch" in
    universal) rust_target="aarch64-apple-darwin x86_64-apple-darwin" ;;
    arm64) rust_target="aarch64-apple-darwin" ;;
    x86_64) rust_target="x86_64-apple-darwin" ;;
  esac

  echo ""
  echo "================================================================"
  echo " Building Harmony-NG Setup $VERSION for macOS ($arch)"
  echo "================================================================"

  for target in $rust_target; do
    rustup target list --installed | grep -qx "$target" || rustup target add "$target"
  done

  if [ "$PROFILE" = --full ]; then
    sh "$SCRIPT_DIR/build-mac.sh" --arch "$arch"
  else
    sh "$SCRIPT_DIR/build-mac.sh" --owner-setup --arch "$arch"
  fi

  "$PYTHON" -B "$SCRIPT_DIR/upgrade_runtime.py" package \
    "$PROFILE" --source "$RUNTIME_DIR" --output "$OUT_DIR" --arch "$arch"

  ZIP_PATH="$OUT_DIR/Harmony-NG-Setup-${VERSION}-macos-${arch}.zip"
  if [ "$PROFILE" = --full ]; then
    BUILD=$(plutil -extract CFBundleVersion raw "$DESKTOP_DIR/macos/Info.plist")
    ZIP_PATH="$OUT_DIR/Harmony-NG-Setup-${VERSION}-build${BUILD}-macOS-${arch}-unnotarized.zip"
  fi
  if [ -n "$NOTARY_PROFILE" ]; then
    echo "==> Submitting $ZIP_PATH to Apple notarization ($NOTARY_PROFILE)..."
    xcrun notarytool submit "$ZIP_PATH" --keychain-profile "$NOTARY_PROFILE" --wait
  fi
done

echo ""
echo "==> Packaged macOS Setup artifacts in $OUT_DIR:"
ls -lh "$OUT_DIR"/Harmony-NG-Setup-"${VERSION}"-*.zip*
