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

cargo build --locked --release --target-dir target -p tuxdeck-desktop -p tuxdeck-cli -p tuxdeck-background
mkdir -p build
stage=$(mktemp -d "$PWD/target/tuxdeck-deb.XXXXXXXX")
trap 'find "$stage" -depth -delete' EXIT
root="$stage/package"
id=io.github.tuxdeck.TuxDeck
install -d -m755 "$root/DEBIAN" "$stage/debian" "$root/etc/xdg/autostart"
install -Dm755 target/release/tuxdeck-desktop "$root/usr/libexec/tuxdeck-desktop"
install -Dm755 target/release/tuxdeck-background "$root/usr/libexec/tuxdeck-background"
install -Dm755 packaging/desktop/tuxdeck-install-docker "$root/usr/libexec/tuxdeck-install-docker"
background=io.github.tuxdeck.Background1
install -Dm644 "packaging/desktop/$background.desktop" "$root/usr/share/tuxdeck/$background.desktop"
ln -s "/usr/share/tuxdeck/$background.desktop" "$root/etc/xdg/autostart/$background.desktop"
install -Dm644 "packaging/dbus/$background.service" "$root/usr/share/dbus-1/services/$background.service"
install -Dm644 "packaging/desktop/$background.gschema.xml" "$root/usr/share/glib-2.0/schemas/$background.gschema.xml"
integration="$root/usr/share/gnome-shell/extensions/integration@tuxdeck.local"
install -d "$integration"
install -m644 packaging/gnome/metadata.json "$integration/"
python3 -I scripts/locales.py shell > "$integration/extension.js"
cat packaging/gnome/extension.js >> "$integration/extension.js"
install -Dm755 target/release/tuxdeck-cli "$root/usr/bin/tux"
ln -s tux "$root/usr/bin/tuxdeck"
ln -s tux "$root/usr/bin/tuxdeck-cli"
bash_dir="$root/usr/share/bash-completion/completions"
fish_dir="$root/usr/share/fish/vendor_completions.d"
install -Dm644 packaging/completions/tux.bash "$bash_dir/tux"
install -Dm644 packaging/completions/_tux "$root/usr/share/zsh/vendor-completions/_tux"
install -Dm644 packaging/completions/tux.fish "$fish_dir/tux.fish"
for alias in tuxdeck tuxdeck-cli; do
    ln -s tux "$bash_dir/$alias"
    ln -s tux.fish "$fish_dir/$alias.fish"
done
install -Dm644 "packaging/desktop/$id.desktop" "$root/usr/share/applications/$id.desktop"
ln -s "/usr/share/applications/$id.desktop" "$root/etc/xdg/autostart/$id.desktop"
for icon in {tuxdeck,tuxdeck-clipboard}{"",-plain-symbolic,-filled-symbolic}; do
    install -Dm644 "assets/icons/$icon.svg" "$root/usr/share/icons/hicolor/scalable/apps/$icon.svg"
    /usr/bin/python3 scripts/package-icons.py "$root/usr/share/icons/hicolor" "assets/icons/$icon.svg"
done
install -Dm644 packaging/polkit/40-tuxdeck-brightness.rules "$root/usr/share/polkit-1/rules.d/40-tuxdeck-brightness.rules"
docs="$root/usr/share/doc/tuxdeck"
install -d "$root/usr/share/metainfo" "$docs"
install -m644 LICENSE "$docs/copyright"
install -m644 README.md CONTRIBUTING.md docs/development/cli.md docs/legal/{terms,privacy}.md "$docs/"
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
deps=$(cd "$stage" && dpkg-shlibdeps -O package/usr/libexec/tuxdeck-desktop package/usr/bin/tux package/usr/libexec/tuxdeck-background)
[[ $deps == shlibs:Depends=?* ]]
cat > "$root/DEBIAN/control" <<CONTROL
Package: tuxdeck
Version: $version
Architecture: $arch
Section: utils
Priority: optional
Maintainer: TuxDeck developers <tuxdeck@localhost>
Depends: ${deps#shlibs:Depends=}, openssh-client, openssl (>= 3.0), python3 (>= 3.9), iproute2, util-linux, polkitd, pkexec, dbus, librsvg2-common, hicolor-icon-theme
Recommends: nginx, certbot
Suggests: tuxdeck-services, git, curl, gpg, network-manager, flatpak, snapd, sudo
Installed-Size: $size
Homepage: https://github.com/zeruxjs/tuxdeck
Bugs: https://github.com/zeruxjs/tuxdeck/issues
Description: TuxDeck - native Linux control center for Wayland
 Customize appearance and motion, search settings and inspect hardware
 with tuxdeck discover. MIT-licensed desktop built with Rust, GTK 4 and Libadwaita.
 Includes GNOME Shell 50 integration. Optional clipboard history and background CPU and memory
 sampling are off by default. Customize tray and background behavior in Settings.
 No account is required. Hardware panels and device groups are in development.
 .
 Installation adds a launcher, login startup and a Polkit rule allowing
 active local sudo-group users to adjust enrolled panel brightness without
 a password. Hardware services and drivers are separate packages.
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
