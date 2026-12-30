#!/usr/bin/env bash
# Stage a kernel-specific module package. Never install, load or enable it.
set -euo pipefail
cd "$(dirname "$0")/.."
kernel=$(uname -r)
[[ "$kernel" =~ ^7\.0\.[0-9]+-[0-9]+-generic$ && $(dpkg --print-architecture) == amd64 ]] || {
    echo "This experimental build targets Ubuntu amd64 7.0 generic only" >&2
    exit 1
}
./scripts/build-nitro-sensors.sh
module=target/nitro-sensors/tuxdeck_nitro.ko
[[ $(modinfo -F vermagic "$module") == "$kernel "* ]]
[[ -z $(modinfo -F alias "$module") ]]
stage=$(mktemp -d target/nitro-deb.XXXXXXXX)
trap 'find "$stage" -depth -delete' EXIT
package="tuxdeck-nitro-sensors-$kernel"
install -d "$stage/DEBIAN"
install -Dm644 "$module" "$stage/usr/lib/modules/$kernel/extra/tuxdeck_nitro.ko"
install -Dm644 docs/hardware/nitro-phase4.md "$stage/usr/share/doc/$package/README.md"
install -Dm644 /usr/share/common-licenses/GPL-2 "$stage/usr/share/doc/$package/COPYING"
version=$(./scripts/version.py)
cat > "$stage/DEBIAN/control" <<META
Package: $package
Architecture: amd64
Version: ${version}~experimental1
Section: kernel
Priority: optional
Depends: linux-image-$kernel | linux-image-unsigned-$kernel
Maintainer: TuxDeck developers <tuxdeck@localhost>
Description: Experimental read-only Acer Nitro AN515-56 sensors
 Unsigned module for the reference firmware. No automatic loading.
META
dpkg-deb --build --root-owner-group "$stage" "target/$package.deb"
dpkg-deb --contents "target/$package.deb"
