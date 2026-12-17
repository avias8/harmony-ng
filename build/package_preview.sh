#!/usr/bin/env bash
# Build a v4 preview from a clean checkout's cross-compiled outputs and the pinned v4 userspace.
# Arguments: original v4 ZIP, fresh web build with WASM assets, output directory.
set -euo pipefail
cd "$(dirname "$0")/.."
base=$(realpath "$1")
web=$(realpath "$2")
mkdir -p "$3"
out=$(realpath "$3")
version=$(tr -d '\r\n' < VERSION)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
[ "$(cat build/output/platform)" = v4 ]
# A successful Vite build alone omits the web remote's downloadable themes.
# Prepare them with tools/remote_render/build_theme.py --tar before npm run build.
for asset in remote_render.wasm remote_render.js remote_preview.js themes/index.json themes/{aurora,colourful,dark,dusk,light,tide}.tar; do
    test -s "$web/assets/$asset" || { echo "Missing web asset $asset" >&2; exit 1; }
done
echo "818d31f11fca6e11204092167288cf814e53277418f48152cbbb4adf9a2f7464  $base" | sha256sum -c -
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
pkg="$tmp/pkg"
k=build/output/kernel6
mkdir -p "$pkg"/{kernel6/static,bin,tools/bin,scripts,config,www}
unzip -p "$base" kernel6/harmony-hub-rootfs.sqfs > "$tmp/base.sqfs"
root="$tmp/root"
unsquashfs -q -d "$root" "$tmp/base.sqfs" >/dev/null
[ "$(cat "$root/etc/harmony/platform")" = v4 ]
mv "$root/lib/modules" "$tmp/old-modules"
mkdir "$root/lib/modules"
tar xzf "$k/kernel6-modules.tgz" -C "$root/lib/modules"
grep -q '/ipv6.ko:' "$root"/lib/modules/*/modules.dep
test -s "$root"/lib/modules/*/kernel/net/ipv6/ipv6.ko
install "$k/bin/busybox" "$root/bin/busybox"
install payload/bin/hub_util "$root/usr/lib/kernel6/bin/hub_util"
install build/kernel6/{modprobe,rc,udhcpc,usb_gadget,usb_storage}.sh "$root/usr/lib/kernel6/"
install build/kernel6/modprobe.sh "$root/sbin/modprobe"
mksquashfs "$root" "$pkg/kernel6/harmony-hub-rootfs.sqfs" -comp xz -b 256K -all-root -no-xattrs -noappend -quiet
cp "$k"/harmony-hub-{flash,recovery}.uImage "$pkg/kernel6/"
stat -c "%n %s" "$pkg"/kernel6/harmony-hub-*
[ "$(stat -c %s "$pkg/kernel6/harmony-hub-rootfs.sqfs")" -le $((0x400000)) ]
[ "$(stat -c %s "$pkg/kernel6/harmony-hub-flash.uImage")" -le $((0x1e0000)) ]
install "$k/static/hub_util" "$pkg/kernel6/static/"
install build/kernel6/{rc,udhcpc,modprobe,usb_gadget}.sh "$pkg/kernel6/"
install payload/bin/hub_{daemon,rf,util,fetch,btstack,sntp,usbwifi} payload/lib/libbearssl.so.0 "$pkg/bin/"
cp build/output/platform "$pkg/bin/"
cp build/deploy_hub.py "$pkg/"
printf '%s\n' "$version" > "$pkg/VERSION"
install payload/scripts/{*.sh,dropbearkey,hub_sshd,rcS.local} "$pkg/scripts/"
cp payload/config/{cacert.pem,cmn_crt_authorities.csv} "$pkg/config/"
install payload/bin/busybox_stock "$pkg/tools/bin/busybox"
install tools/bin/dropbearmulti_mips "$pkg/tools/bin/"
cp tools/{root_hub_usb,harmony_hid,harmony_firmware,migrate_hub_configs,backup_hub,restore_stock,factory_reset,ssh_hostkeys,icon_pack,install_kernel6,rollback_kernel6,uboot_mm_load}.py "$pkg/tools/"
cp -r "$web/index.html" "$web/assets" "$web/favicon.png" "$pkg/www/"
python3 build/gzip_assets.py "$pkg/www" >/dev/null
name="harmony-hub-v$version.zip"
(cd "$pkg"
    if [ -n "${SOURCE_DATE_EPOCH:-}" ]; then
        find . -exec touch -d "@$SOURCE_DATE_EPOCH" {} +
    fi
    find . -type f -printf '%P\n' | LC_ALL=C sort | TZ=UTC zip -q -X "$tmp/$name" -@
)
cp "$tmp/$name" "$out/"
(cd "$out" && sha256sum "$name" | tee "$name.sha256")
