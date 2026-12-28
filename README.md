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
