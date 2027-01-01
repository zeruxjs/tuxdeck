#!/usr/bin/env bash
# Build as the invoking user. Only the distribution package manager runs as root.
set -euo pipefail
umask 022
cd "$(dirname "$0")/.."
(( EUID != 0 )) || { echo "Run as a normal user. Polkit handles installation." >&2; exit 1; }
case "${1:-}" in
    remove)
        [[ $# == 1 ]] || exit 2
        systemctl --user stop tuxdeck-agent.service
        pkexec /usr/bin/dpkg --remove tuxdeck-services
        systemctl --user daemon-reload
        exit ;;
    build|install|update|build-keyboard-recovery|build-keyboard-rgb) ;;
    *) echo "Usage: $0 build|install|update [read-only|test-panel|verified-panel] or remove" >&2; exit 2 ;;
esac
[[ $# -le 2 ]] || exit 2
mode=${2:-read-only}
case "$mode" in
    read-only|test-panel|verified-panel) ;;
    *) echo "Unknown panel mode" >&2; exit 2 ;;
esac
if [[ $1 == update ]]; then
    [[ $(dpkg-query -W -f='${Status}' tuxdeck-services) == 'install ok installed' ]]
fi
cargo build --release --locked -p tuxdeck-daemon -p tuxdeck-agent
stage=$(mktemp -d target/services.XXXXXXXX)
trap 'find "$stage" -depth -delete' EXIT
deb="$PWD/target/tuxdeck-services-$mode.deb"
install -d "$stage/DEBIAN"
install -Dm644 LICENSE "$stage/usr/share/doc/tuxdeck-services/copyright"
for script in postinst prerm postrm; do
    install -m755 "packaging/debian/$script" "$stage/DEBIAN/"
done
version=$(./scripts/version.py)
cat >"$stage/DEBIAN/control" <<META
Package: tuxdeck-services
Version: ${version}~local1
Architecture: $(dpkg --print-architecture)
Maintainer: TuxDeck developers <tuxdeck@localhost>
Depends: systemd, dbus, polkitd, libglib2.0-0t64, libc6
Description: TuxDeck system and session D-Bus services
 Local build for this Ubuntu host. Panel authorization mode $mode.
META
for role in daemon agent; do
    install -Dm755 "target/release/tuxdeck-$role" "$stage/usr/libexec/tuxdeck-$role"
done
unit="$stage/usr/lib/systemd/system/tuxdeck-daemon.service"
install -Dm644 packaging/systemd/tuxdeck-daemon.service "$unit"
if [[ $mode != read-only ]]; then
    kernel=$(uname -r)
    [[ $kernel =~ ^[a-zA-Z0-9.+_-]+$ ]]
    sed -i "/^ExecStart=/s/$/ --$mode intel_backlight $kernel/" "$unit"
fi
if [[ $1 == build-keyboard-recovery || $1 == build-keyboard-rgb ]]; then
    deb="$PWD/target/tuxdeck-services-keyboard-$mode.deb"
    flag=--keyboard-recovery
    if [[ $1 == build-keyboard-rgb ]]; then
        flag=--keyboard-rgb
        install -Dm644 packaging/polkit/40-tuxdeck-keyboard.rules "$stage/usr/share/polkit-1/rules.d/40-tuxdeck-keyboard.rules"
        deb="$PWD/target/tuxdeck-services-rgb-$mode.deb"
    fi
    sed -i "/^ExecStart=/s/$/ $flag/" "$unit"
    echo "ReadWritePaths=-/sys/bus/wmi/devices/7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56/keyboard_lighting" >>"$unit"
fi
install -Dm644 packaging/systemd/tuxdeck-agent.service "$stage/usr/lib/systemd/user/tuxdeck-agent.service"
install -Dm644 packaging/polkit/io.github.tuxdeck.policy "$stage/usr/share/polkit-1/actions/io.github.tuxdeck.policy"
for item in Hardware1:system-services Session1:services; do
    name="io.github.tuxdeck.${item%:*}"
    install -Dm644 "packaging/dbus/$name.service" "$stage/usr/share/dbus-1/${item#*:}/$name.service"
    install -Dm644 "packaging/dbus/$name.xml" "$stage/usr/share/dbus-1/interfaces/$name.xml"
done
install -Dm644 packaging/dbus/io.github.tuxdeck.Hardware1.conf "$stage/usr/share/dbus-1/system.d/io.github.tuxdeck.Hardware1.conf"
dpkg-deb --root-owner-group --build "$stage" "$deb"
dpkg-deb --info "$deb"
sha256sum "$deb"
if [[ $1 == install || $1 == update ]]; then
    pkexec /usr/bin/dpkg --install "$deb"
    systemctl --user daemon-reload
    systemctl --user try-restart tuxdeck-agent.service
fi
