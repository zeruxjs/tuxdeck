#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $EUID == 0 || ${XDG_SESSION_TYPE:-} != wayland || -z ${WAYLAND_DISPLAY:-} ]]; then
    echo "Run the desktop checks as a regular user in Wayland." >&2
    exit 1
fi

G_DEBUG=fatal-criticals cargo test --locked -p tuxdeck-desktop -- --ignored
cargo test --locked -p tuxdeck-storage --test restart
