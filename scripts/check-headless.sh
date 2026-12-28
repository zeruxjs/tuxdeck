#!/usr/bin/env bash
# Run inside a disposable Weston session without depending on desktop focus.
set -euo pipefail
cd "$(dirname "$0")/.."
runtime="$(mktemp -d)"
export XDG_RUNTIME_DIR="$runtime" XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=tuxdeck-test
export GSK_RENDERER=cairo GSETTINGS_BACKEND=memory GIO_USE_VFS=local
export XDG_CONFIG_HOME="$runtime/config" XDG_DATA_HOME="$runtime/data" XDG_CACHE_HOME="$runtime/cache"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
cargo build --locked -p tuxdeck-agent
export TUXDECK_TEST_AGENT="${CARGO_TARGET_DIR:-target}/debug/tuxdeck-agent"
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
        # Start the local build before mapping Hardware. Reap it before the private bus exits.
        dbus-run-session -- bash -eu -c '
            "$TUXDECK_TEST_AGENT" &
            agent=$!
            cleanup_agent() {
                kill "$agent" 2>/dev/null || true
                wait "$agent" || true
            }
            trap cleanup_agent EXIT
            gdbus wait --session --timeout 5 io.github.tuxdeck.Session1
            ./scripts/check-wayland.sh
            kill -0 "$agent"
        '
        sleep 0.3
        exit 0
    fi
    kill -0 "$pid"
    sleep 0.05
done
echo "Weston did not create its Wayland socket" >&2
exit 1
