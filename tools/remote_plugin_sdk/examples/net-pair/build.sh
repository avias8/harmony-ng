#!/bin/sh
# Builds net-pair for the remote (default) or the host emulator, and packs it.
#   ./build.sh            bin/net-pair for the remote, net-pair-0.1.0.tar.gz
#   ./build.sh host       build/net-pair-host, for ../../hng_emu
set -eu
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$HERE/../../../.."
INC="-I$REPO/payload/source/remote -I$HERE/../.."
cd "$HERE"
if [ "${1:-}" = "host" ]; then
    mkdir -p build
    ${CC:-cc} -O2 -Wall -Wextra $INC src/net_pair.c -o build/net-pair-host
    echo "$HERE/build/net-pair-host"
    exit 0
fi
CC="${CC:-arm-buildroot-linux-uclibcgnueabi-gcc}"
mkdir -p bin
$CC -static -Os -Wall -Wextra $INC src/net_pair.c -o bin/net-pair
${STRIP:-${CC%gcc}strip} bin/net-pair 2>/dev/null || true
tar -czf net-pair-0.1.0.tar.gz manifest.json bin/net-pair locale
echo "$HERE/net-pair-0.1.0.tar.gz"
