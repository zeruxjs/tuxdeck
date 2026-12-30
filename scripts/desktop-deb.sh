#!/usr/bin/env bash
set -euo pipefail
umask 022
cd "$(dirname "$0")/.."
if (( EUID == 0 )); then
    echo "Build as your normal user. Installation requests authorization separately." >&2
    exit 1
fi
version=$(./scripts/version.py)
arch=$(dpkg --print-architecture)
name="tuxdeck_${version}_$arch.deb"
output="$PWD/build/$name"
case ${1:-build} in
    build|install|sudo-install) ;;
    check) dpkg-deb --info "$output"; exec dpkg-deb --contents "$output" ;;
    *) echo "Usage: $0 [build|install|sudo-install|check]" >&2; exit 2 ;;
esac

cargo build --locked --release --target-dir target -p tuxdeck-desktop -p tuxdeck-cli
mkdir -p build
stage=$(mktemp -d "$PWD/target/tuxdeck-deb.XXXXXXXX")
trap 'find "$stage" -depth -delete' EXIT
root="$stage/package"
id=io.github.tuxdeck.TuxDeck
install -d -m755 "$root/DEBIAN" "$stage/debian" "$root/etc/xdg/autostart"
install -Dm755 target/release/tuxdeck-desktop "$root/usr/bin/tuxdeck"
install -Dm755 target/release/tuxdeck-cli "$root/usr/bin/tuxdeck-cli"
install -Dm644 "packaging/desktop/$id.desktop" "$root/usr/share/applications/$id.desktop"
ln -s "/usr/share/applications/$id.desktop" "$root/etc/xdg/autostart/$id.desktop"
install -Dm644 "assets/icons/$id.svg" "$root/usr/share/icons/hicolor/scalable/apps/$id.svg"
/usr/bin/python3 scripts/package-icons.py "$root/usr/share/icons/hicolor" "assets/icons/$id.svg"
install -Dm644 packaging/polkit/40-tuxdeck-brightness.rules "$root/usr/share/polkit-1/rules.d/40-tuxdeck-brightness.rules"
docs="$root/usr/share/doc/tuxdeck"
install -d "$root/usr/share/metainfo" "$docs"
install -m644 LICENSE "$docs/copyright"
install -m644 README.md CONTRIBUTING.md docs/legal/{terms,privacy}.md "$docs/"
build_date=$(date -u -d "@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%F)
sed -e "s/@VERSION@/$version/g" -e "s/@DATE@/$build_date/g" \
    "packaging/desktop/$id.metainfo.xml.in" > "$root/usr/share/metainfo/$id.metainfo.xml"
size=$(du -sk "$root/usr" "$root/etc" | awk '{total += $1} END {print total}')
cat > "$stage/debian/control" <<CONTROL
Source: tuxdeck
Section: utils
Priority: optional
Maintainer: TuxDeck developers <tuxdeck@localhost>

Package: tuxdeck
Architecture: any
Description: Native Linux desktop control center
CONTROL
deps=$(cd "$stage" && dpkg-shlibdeps -O package/usr/bin/tuxdeck package/usr/bin/tuxdeck-cli)
[[ $deps == shlibs:Depends=?* ]]
cat > "$root/DEBIAN/control" <<CONTROL
Package: tuxdeck
Version: $version
Architecture: $arch
Section: utils
Priority: optional
Maintainer: TuxDeck developers <tuxdeck@localhost>
Depends: ${deps#shlibs:Depends=}, polkitd, pkexec, dbus, librsvg2-common, hicolor-icon-theme
Suggests: tuxdeck-services
Installed-Size: $size
Homepage: https://github.com/zeruxjs/tuxdeck
Bugs: https://github.com/zeruxjs/tuxdeck/issues
Description: TuxDeck - native Linux control center for Wayland
 Customize appearance and motion, search settings and inspect hardware
 with tuxdeck-cli discover. MIT-licensed desktop built with Rust, GTK 4 and Libadwaita.
 No account is required. Hardware panels and device groups are in development.
 .
 Installation adds a launcher, login startup and a Polkit rule allowing
 active local sudo-group users to adjust enrolled panel brightness without
 a password. Services and sensor drivers are separate packages.
 .
 Source and documentation: https://github.com/zeruxjs/tuxdeck
 Contribute: https://github.com/zeruxjs/tuxdeck/blob/master/CONTRIBUTING.md
 Report bugs: https://github.com/zeruxjs/tuxdeck/issues
CONTROL
dpkg-deb --root-owner-group --build "$root" "$stage/$name"
mv -fT "$stage/$name" "$output"
printf 'Created %s\n' "$output"
if [[ ${1:-build} == install ]]; then
    pkexec /usr/bin/dpkg --install "$output"
elif [[ ${1:-build} == sudo-install ]]; then
    /usr/bin/sudo -- /usr/bin/dpkg --install "$output"
fi
