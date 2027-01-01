#!/usr/bin/env bash
# Explicit, one-boot operation. Never invoked by package hooks or startup.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $EUID != 0 && $# == 1 && $1 == --load-for-this-boot ]] || exit 2
version=$(./scripts/version.py)
ko="$PWD/build/tuxdeck-nitro-rgb-$(uname -r)_$version.ko"
device=/sys/bus/wmi/devices/7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56
module=/sys/module/tuxdeck_nitro
fail() { echo "$*" >&2; exit 1; }
[[ -f $ko && ! -L $ko ]] || fail 'Build the matching module with make keyboard-rgb first.'
[[ -d $device && ! -e /run/nbfc_service.socket ]] || fail 'Missing WMI device or NBFC conflict.'
for m in ec_sys facer linuwu_sense acer_nitro_ec; do
    [[ ! -d /sys/module/$m ]] || fail "Conflicting module: $m"
done
expected=$(modinfo -F srcversion "$ko")
[[ -n $expected ]] || fail 'Cannot identify the module.'
if [[ -d $module && $(cat "$module/srcversion") != "$expected" ]]; then
    [[ $(cat "$module/refcnt") == 0 && $(cat "$module/srcversion") == "$(modinfo -F srcversion tuxdeck_nitro)" && ! -e $device/keyboard_lighting ]] || fail 'Unexpected or busy driver. No replacement attempted.'
    pkexec /usr/sbin/rmmod tuxdeck_nitro
    if ! pkexec /usr/sbin/insmod "$ko"; then
        pkexec /usr/sbin/modprobe tuxdeck_nitro
        fail 'RGB loading failed. Restored the packaged sensor.'
    fi
elif [[ ! -d $module ]]; then
    pkexec /usr/sbin/insmod "$ko"
fi
[[ $(cat "$device/keyboard_effects") == 'breathing wave neon shifting zoom breathing-speed' ]] || fail 'RGB endpoint unavailable.'
state=$(cat "$device/keyboard_lighting")
[[ $state =~ ^(010[248]6401ff00ff|0305640132ff32|0204640132ff32|04046401001eff|0504640100ff00)[[:xdigit:]]{24}$ ]] || fail 'Current firmware mode is outside the verified presets.'
if systemctl show -p ExecStart --value tuxdeck-daemon.service | grep -q -- --keyboard-rgb; then
    pkexec /usr/bin/systemctl restart tuxdeck-daemon.service
else
    echo 'Install the matching RGB service DEB to enable the app.'
fi
