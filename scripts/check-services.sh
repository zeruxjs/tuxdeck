#!/usr/bin/env bash
# Inspect packages without installing them or running any maintenance hooks.
set -euo pipefail
cd "$(dirname "$0")/.."
stage=$(mktemp -d target/service-check.XXXXXXXX)
trap 'find "$stage" -depth -delete' EXIT
stage=$(realpath "$stage")
for mode in read-only test-panel verified-panel; do
    ./scripts/services.sh build "$mode"
    pkg="target/tuxdeck-services-$mode.deb"
    dpkg-deb --raw-extract "$pkg" "$stage/$mode"
    root="$stage/$mode"
    for hook in postinst prerm postrm; do
        sh -n "$root/DEBIAN/$hook"
        cmp "packaging/debian/$hook" "$root/DEBIAN/$hook"
    done
    [[ -z $(find "$root" \( -type l -o -perm /6022 \) -print -quit) ]]
    unit="$root/usr/lib/systemd/system/tuxdeck-daemon.service"
    args=''
    if [[ $mode != read-only ]]; then args=" --$mode intel_backlight $(uname -r)"; fi
    grep -Fx "ExecStart=/usr/libexec/tuxdeck-daemon$args" "$unit"
    for role in daemon agent; do
        cmp "$root/usr/libexec/tuxdeck-$role" "target/release/tuxdeck-$role"
        [[ -x "$root/usr/libexec/tuxdeck-$role" ]]
    done
done
root="$stage/read-only"
python3 - "$root" <<'PY'
import sys,xml.etree.ElementTree as ET
from pathlib import Path
base=Path(sys.argv[1])/'usr/share'
interface=ET.parse(base/'dbus-1/interfaces/io.github.tuxdeck.Hardware1.xml')
policy=ET.parse(base/'dbus-1/system.d/io.github.tuxdeck.Hardware1.conf')
methods={m.attrib['name'] for m in interface.findall('.//method')}
allowed=policy.findall(".//allow[@send_destination]")
assert methods=={a.attrib['send_member'] for a in allowed}
assert all(a.attrib['max_fds']=='0' for a in allowed)
actions=ET.parse(base/'polkit-1/actions/io.github.tuxdeck.policy')
assert actions.findtext('.//allow_active')=='auth_admin'
assert actions.findtext('.//allow_inactive')==actions.findtext('.//allow_any')=='no'
PY
# Validate against the host's dependency units, redirecting only staged binary paths.
for scope in system user; do
    file=$(find "$root/usr/lib/systemd/$scope" -name '*.service')
    sed "s|^ExecStart=/usr/|ExecStart=$root/usr/|" "$file" >"$stage/${file##*/}"
    systemd-analyze "--$scope" verify --generators=no --recursive-errors=no --man=no "$stage/${file##*/}"
done
activation="$root/usr/share/dbus-1/services/io.github.tuxdeck.Session1.service"
sed -i "s|^Exec=/usr/|Exec=$root/usr/|" "$activation"
XDG_DATA_DIRS="$root/usr/share" dbus-run-session -- target/debug/tuxdeck-cli session
