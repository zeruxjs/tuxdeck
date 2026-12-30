#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if [ "${XDG_SESSION_TYPE:-}" != "wayland" ] ||
   [ -z "${WAYLAND_DISPLAY:-}" ]; then
    echo "TuxDeck requires a Wayland session."
    exit 1
fi

export GDK_BACKEND=wayland

export GSETTINGS_SCHEMA_DIR="$PWD/target/dev-schemas"
mkdir -p "$GSETTINGS_SCHEMA_DIR"
glib-compile-schemas --strict --targetdir="$GSETTINGS_SCHEMA_DIR" packaging/desktop
exec cargo run --locked -p tuxdeck-desktop "$@"
