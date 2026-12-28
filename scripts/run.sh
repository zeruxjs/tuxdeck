#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if [ "${XDG_SESSION_TYPE:-}" != "wayland" ] ||
   [ -z "${WAYLAND_DISPLAY:-}" ]; then
    echo "TuxDeck requires a Wayland session."
    exit 1
fi

export GDK_BACKEND=wayland

exec cargo run --locked -p tuxdeck-desktop "$@"
