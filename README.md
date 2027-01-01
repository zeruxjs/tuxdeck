# TuxDeck

Native Linux control center in early development. Hardware controls depend on
available services and verified hardware.

## Terminal commands

After installing, run `tuxdeck` to launch the desktop and return to the shell.
Use `tux` for developer tools and `tuxdeck --help` for desktop and hardware commands.
Both names accept `version`, `--version` and `-v`.

The DEB includes Bash, Zsh and Fish completions. Open a new shell and press
Tab after `tuxdeck report save ./` to complete a path. See the
[CLI guide](docs/development/cli.md) for setup and extension conventions.

Use `tux doctor` to find local developer tools and `tux update --dry-run`
to preview updates to recorded packages. See the [developer commands](docs/development/cli.md#developer-tools-in-0127)
for SSH, random strings, TLS, Nginx, Docker, Git, network and package workflows.
APT normally installs recommended Nginx and Certbot packages. The distribution
may start a web server on port 80. Use `--no-install-recommends` to skip them.

## Ubuntu desktop package

Run these commands as your regular user from the repository root. Building
requires the development dependencies below, Make, Python 3.11+, dpkg-dev, python3-gi, gir1.2-gdkpixbuf-2.0 and librsvg2-common.

- `make build` creates `build/tuxdeck_<version>_<architecture>.deb`.
- `make build INSTALL=1` builds first, then installs the resulting desktop
  package using sudo. Enter your password at the terminal prompt if needed.
  Never pass credentials to Make or run the build itself with sudo.
- `make version` prints the version. Edit `[workspace.package].version` in
  Cargo.toml (MAJOR.MINOR.PATCH), then run `cargo check --workspace --offline`
  to refresh Cargo.lock before rebuilding.
- `make install` builds and requests Polkit approval to install or
  update the desktop with dpkg. To resolve missing dependencies, install the
  generated file with `sudo apt install ./build/tuxdeck_0.1.37_amd64.deb`
  using your actual filename.
- Open **Settings → About TuxDeck → Uninstall TuxDeck** in the installed app
  or run `make remove`. Removal requires administrator approval and preserves
  user preferences, separate services and sensor packages.

The package adds a launcher, icon, CLI and separate desktop and session worker login entries.
The window opens on compatible Wayland logins. To opt out, copy the launcher
from `/usr/share/applications/io.github.tuxdeck.TuxDeck.desktop` into
`~/.config/autostart/` and add `Hidden=true` under [Desktop Entry].

The [brightness authorization rule](docs/security/model.md) applies to all
processes of active local sudo-group users. Existing panel enrollment stays
in place. On fresh systems see [service setup](docs/development/services.md).
`make services` and `make sensors` build separate read-only service and
experimental sensor packages in `build/`. Neither is installed by make install.

## Tray and background features

The desktop DEB installs and upgrades one TuxDeck integration for GNOME
Shell 50. TuxDeck requests activation on first launch for each account.
If the main GNOME Extensions switch is off, review other enabled extensions before turning it on. Sign out and back in for GNOME to discover new files. Check **Settings →
Customization → Desktop Integration** for status or use **Enable TuxDeck**.
Disabling integration persists through upgrades. Package files remain shared.

**Settings → Clipboard → Enable clipboard history** opts into capture.
With integration active, open the separate clipboard panel icon to search,
pin, delete, clear or restore copies without focusing TuxDeck. Hide text
previews for sensitive environments. Private mode pauses capture. With
Background Process on and the worker running, history survives desktop Quit.
Disable history to clear all entries. Shell restarts and logout clear history.

Without integration, GTK captures focused offers only. Other desktops can
request a clipboard portal session where available. The fallback tray
requires a StatusNotifier host. Close exits when no tray is available.

In **Settings → Customization**, these session preferences default to on.

- **Keep App Running** hides the window on close when a tray is available.
- **Show on Top** controls the app tray icon. Keep App Running forces this
  on. Disable Keep App Running to change it. The separate clipboard icon appears when history is enabled on supported trays. Select it to open history.
- **Background Process** allows enabled features to continue after Quit.
  When off, the worker exits and the GUI samples resources locally.
- **Show Background Process Notice** lists affected enabled features when
  background access is off. Dismiss hides the notice until the next launch.
  Enable turns background access on without changing feature selections.

If you previously enabled the legacy extension, disable it before upgrading
and sign out and back in to unload old session code. See [session design](docs/architecture/background.md).

## Development

Use Rust stable with Clippy and rustfmt. The desktop requires a non-root
Wayland session and GTK 4.12+ and Libadwaita 1.4+ development packages.
See the [validation guide](docs/development/validation.md) for native library
requirements and the separate Wayland test.

- Launch the desktop with `./scripts/run.sh`.
- Inspect hardware without GTK with `cargo run --locked -p tuxdeck-cli -- discover`.
- Run local checks with `./scripts/check.sh` and cargo-deny installed.

Settings lists all subpages and offers search. Dashboard, Clipboard, Customization and About are populated. Other pages are in development.
See [DESIGN.md](DESIGN.md) for layout, theme and motion rules.
The top bar switches between labels and icons on wide windows. Settings stays
at the bottom. Select the gear for its page or the arrow for its submenu.
Edit [terms.md](docs/legal/terms.md) and [privacy.md](docs/legal/privacy.md)
and rebuild with `make build`. The native dialogs support `#` titles, `##`
headings, `- ` bullets and one paragraph per line. Other text displays literally.

Use the CLI for status or an offline cooling simulation.

```sh
cargo run --locked -p tuxdeck-cli -- profile
cargo run --locked -p tuxdeck-cli -- keyboard
cargo run --locked -p tuxdeck-cli -- charge-limit
cargo run --locked -p tuxdeck-cli -- fan-preview 30:40,60:70,80:100 30,45,60,80,79,90
```

The optional [sensor experiment](docs/hardware/nitro-phase4.md) is separate
from the desktop build. On the matched Nitro profile, Fan Control displays
live CPU and GPU RPM, mode and temperature when the adapter is loaded.
The GPU identity is separate from fan feedback. A dash means no confirmed
speed. The detail line distinguishes zero from missing data. Choose Both or Separate
and save or discard local presets. The read-only adapter cannot apply them.
Manual speed changes and return-to-auto commands remain locked. The live
mode label comes from both firmware channels, independently of the preset.

See [Ubuntu service deployment](docs/development/services.md) for local
builds and explicit enrollment. The [compatibility matrix](docs/hardware/compatibility.md)
separates physical results from pending work. See [contributing](CONTRIBUTING.md).

## Software center information

The desktop package includes an AppStream component, launcher, SVG and PNG
icons and local documentation under `/usr/share/doc/tuxdeck/`. Edit the
[metadata template](packaging/desktop/io.github.tuxdeck.TuxDeck.metainfo.xml.in)
and [Debian description](scripts/desktop-deb.sh) together. The build supplies
the version and build date. Local DEB viewers can show fewer details than
a distribution catalog. Installing a local package does not publish it.

See the [source](https://github.com/zeruxjs/tuxdeck), [contribution guide](CONTRIBUTING.md)
and [issue tracker](https://github.com/zeruxjs/tuxdeck/issues). Please keep
sensitive reports private.

## License and distribution

The TuxDeck application, CLI and services use the [MIT License](LICENSE).
Anyone may build, modify, rename and distribute their own edition for free
or for a price. Keep the copyright and license notice in all copies or
substantial portions. No store purchase is required to build from source.
Official store builds and support may carry a fee to cover distribution
and development costs.

For independent releases, use distinct branding and application identifiers
to avoid confusion with official builds. The MIT license does not imply
endorsement by TuxDeck contributors.

The separate [Nitro kernel driver](packaging/kernel/an515-56/tuxdeck_nitro.c)
is GPL-2.0-only. AppStream metadata is CC0-1.0. Third-party components
retain their own licenses. Review their redistribution terms before shipping.

## Language

Choose **Settings → Customization → Language** to switch the interface immediately.
English is the default. Hindi and Spanish are partially translated.
[Contribute a translation](locales/README.md) by adding a single JSON file.

For the AN515-56 RGB build, see [keyboard commands and prerequisites](docs/development/cli.md#nitro-keyboard).
