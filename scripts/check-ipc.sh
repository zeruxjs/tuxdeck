#!/usr/bin/env bash
# Start only the unprivileged session agent on a disposable bus.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked -p tuxdeck-agent -p tuxdeck-cli -p tuxdeck-daemon
export TUXDECK_TEST_BIN="${CARGO_TARGET_DIR:-target}/debug"
dbus-run-session -- bash -eu -c '
    "$TUXDECK_TEST_BIN/tuxdeck-agent" &
    agent=$!
    trap "kill $agent 2>/dev/null || true" EXIT
    gdbus wait --session --timeout 5 io.github.tuxdeck.Session1
    "$TUXDECK_TEST_BIN/tuxdeck-cli" session
    if gdbus call --session --dest io.github.tuxdeck.Session1 \
        --object-path /io/github/tuxdeck/Session1 \
        --method io.github.tuxdeck.Session1.SetPanelBrightness 60 1 >/dev/null 2>&1; then
        echo "Unexpected session write method" >&2
        exit 1
    fi
'
