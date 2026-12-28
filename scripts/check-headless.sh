#!/usr/bin/env bash
# Run inside a disposable Weston session without depending on desktop focus.
set -euo pipefail
cd "$(dirname "$0")/.."
runtime="$(mktemp -d)"
export XDG_RUNTIME_DIR="$runtime" XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=tuxdeck-test
export GSK_RENDERER=cairo GSETTINGS_BACKEND=memory
weston --backend=headless-backend.so --use-pixman --no-config --idle-time=0 \
    --width=1400 --height=900 --socket="$WAYLAND_DISPLAY" &
pid=$!
cleanup() {
    kill "$pid" 2>/dev/null || true
    wait "$pid" || true
    rm -rf -- "$runtime"
}
trap cleanup EXIT
for _ in {1..100}; do
    if [[ -S "$runtime/$WAYLAND_DISPLAY" ]]; then
        dbus-run-session -- ./scripts/check-wayland.sh
        exit 0
    fi
    kill -0 "$pid"
    sleep 0.05
done
echo "Weston did not create its Wayland socket" >&2
exit 1
