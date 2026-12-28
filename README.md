# TuxDeck

Native Linux control center in early development. Discovery is read-only.
No privileged services or hardware controls are enabled.

## Development

Use Rust stable with Clippy and rustfmt. The desktop requires a non-root
Wayland session and GTK 4.12+ and Libadwaita 1.4+ development packages.
See the [validation guide](docs/development/validation.md) for native library
requirements and the separate Wayland test.

- Launch the desktop with `./scripts/run.sh`.
- Inspect hardware without GTK with `cargo run --locked -p tuxdeck-cli -- discover`.
- Run local checks with `./scripts/check.sh` and cargo-deny installed.

Dashboard shows identity and unavailable features. Hardware appears when
readable inputs exist. Search Settings for the color scheme. The preference
is stored in `$XDG_CONFIG_HOME/tuxdeck/theme` or `~/.config/tuxdeck/theme`.

## Project documentation

[Product](docs/PRODUCT.md) · [Roadmap](docs/ROADMAP.md) ·
[Architecture](docs/architecture/design.md) · [Threat model](docs/security/model.md) ·
[Acer discovery](docs/hardware/an515-56.md)

## Keyboard navigation

After discovery, use Ctrl+1 for Dashboard, Ctrl+2 for Hardware when available,
Ctrl+, for Settings and Ctrl+F to focus settings search.

Run `./scripts/check-wayland.sh` to exercise navigation, resizing, search and
appearance persistence in an unprivileged Wayland session.

## Live monitoring

Open **Monitor** with Ctrl+3. Select a category for per-core load, frequencies,
RAM, swap, disk and network rates, GPU counters, temperatures, fan speed,
battery, processes, system services or uptime. Graphs start after two readings.
Switching away stops updates and clears the in-memory history.

Run `cargo run --locked -p tuxdeck-cli -- monitor` for one report from two
samples about a second apart. It includes local process and service names.
See [monitoring details](docs/architecture/monitoring.md) for measurement
definitions and unsupported interfaces.

## Optional services

The [Phase 3 services](docs/architecture/services.md) are not installed by
the build. The hardware service defaults to read-only. The desktop shows
panel controls only when a verified panel has been enrolled. Inspect service
presence with `cargo run --locked -p tuxdeck-cli -- session` and panel status
with `cargo run --locked -p tuxdeck-cli -- brightness`. An unavailable
service is expected on a development checkout.

Run `./scripts/check-ipc.sh` for the isolated session-agent smoke test.
The full workspace checks also exercise the hardware transaction on a
private bus with simulated hardware, logind and Polkit.

For CI or a locked desktop, `./scripts/check-headless.sh` runs the Wayland
suite on a temporary Weston display. It requires Weston and dbus-run-session.

## Acer Nitro AN515-56

Press Ctrl+4 on a matching device to open **Nitro**. The read-only startup
report includes firmware, driver evidence, cooling states, charging, lighting
and performance interfaces. The CLI includes the same evidence in discover.
See [the hardware audit](docs/hardware/an515-56.md#phase-4-reference-audit)
for limitations and physical verification requirements.

The Hardware or Nitro page also queries system power profiles, keyboard
brightness and battery charge limiting. Only supported services offer changes.
Use these commands for status or an offline cooling simulation.

```sh
cargo run --locked -p tuxdeck-cli -- profile
cargo run --locked -p tuxdeck-cli -- keyboard
cargo run --locked -p tuxdeck-cli -- charge-limit
cargo run --locked -p tuxdeck-cli -- fan-preview 30:40,60:70,80:100 30,45,60,80,79,90
```

The optional [sensor experiment](docs/hardware/nitro-phase4.md) is separate
from the desktop build. Manual fan control and curves are simulation only.

On the Nitro page, refresh **Firmware sensors** to rescan after a driver
change. Sensor availability depends on the matching kernel module. The
[local package build](docs/development/validation.md) does not install or
load a driver. Running the desktop as root is never required.

See [Ubuntu service deployment](docs/development/services.md) for local
builds and explicit enrollment. The [compatibility matrix](docs/hardware/compatibility.md)
separates physical results from pending work. In Nitro, expand Live cooling
graphs for on-demand sampling. Fan curve drafts are offline preferences.
No service applies a draft. See [contributing](CONTRIBUTING.md).
