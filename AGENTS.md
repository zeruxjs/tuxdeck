# TuxDeck — AI Agent Development Instructions

## Project vision

TuxDeck is a native, secure, extremely lightweight,
high-performance, all-in-one Linux desktop and hardware
control center.

It should eventually consolidate hardware control,
system management, productivity, monitoring, automation
and mobile device integration into one application.

## Fixed technology decisions

- Rust stable, Edition 2024.
- GTK4 + Libadwaita + Relm4.
- Native UI, not Electron or browser-based UI.
- Modular Cargo workspace.
- Linux only.
- Wayland only.
- Ubuntu is the highest-priority distribution.
- Support Fedora, Debian, Arch, Linux Mint, Pop!_OS,
  openSUSE and other popular distributions.
- Support GNOME, KDE Plasma and other Wayland compositors
  according to their available capabilities.
- D-Bus for inter-process communication.
- Polkit for privileged operations.
- systemd for background services where supported.
- Local-first functionality.
- No mandatory internet connection.
- No mandatory user account.
- No telemetry by default.

## Dependency policy

Prioritize, in this order:

1. Rust standard library.
2. Existing native Linux kernel interfaces and services.
3. Native GTK, GLib, GIO and Libadwaita APIs.
4. Well-maintained, trusted Rust crates.
5. External utilities only when no suitable native
   or reliable Rust alternative exists.

Evaluate maintenance, security, licensing, dependency
size, performance and upstream reputation before adding
a dependency.

Do not reinvent cryptography or critical security
protocols merely to avoid dependencies.

Do not add unused dependencies.
Avoid git dependencies and unofficial forks.
Use Cargo.lock and reproducible dependency resolution.
Enable only necessary crate features.

Potential approved technologies, subject to verification:
zbus, tokio, serde, toml, tracing, thiserror, anyhow,
rusqlite, sysinfo, udev and clap.

## Architecture requirements

Maintain independent crates for:

- Desktop GUI.
- Core business logic.
- Hardware abstraction.
- System daemon.
- User-session agent.
- CLI.
- IPC.
- Linux platform integrations.
- Monitoring.
- Clipboard.
- Networking.
- Audio.
- Power.
- Automation.
- Configuration and storage.
- Security.
- Productivity.
- Mobile connectivity.
- System maintenance.

The GUI must never run as root.

The user agent handles session-level operations.

The system daemon handles only explicitly authorized
privileged operations through narrow, typed D-Bus APIs.

Use system services directly when they already provide
secure functionality. Do not duplicate existing daemons.

The CLI and GUI must share business logic.

Do not create circular dependencies.

Do not place business logic directly in UI components.

## Hardware architecture

The first physical target is:

Brand: Acer
Series: Nitro
Model: AN515-56

Support hierarchy:

Brand -> Series -> Model -> Variant -> Firmware.

Separate generic hardware providers from OEM providers.

Focus exclusively on Acer Nitro 5 AN515-56 and automatically identified
board, graphics, keyboard and firmware variants. Keep generic Linux support.
Do not implement other OEMs in this development cycle. Future contributors
with physical devices may add independent providers and verification records.
Follow CONTRIBUTING.md and docs/hardware/providers.md. Do not claim support
without physical operation, readback and documented recovery. Phases 3 and 4
take precedence over unrelated work. Simulation alone cannot close either.

Use DMI, PCI, USB, udev, kernel driver discovery,
sysfs, system services and capability probing.

Do not depend only on brand or model names.

Hardware detection must be automatic.

Use typed capability descriptors representing support,
read-only access, permission requirements, unavailable
features, conflicts, errors and verification status.

The GUI must adapt to discovered capabilities.

Unknown hardware must receive safe generic support.

Unverified controls must not be enabled.

## Hardware safety

Hardware safety is mandatory.

- No guessed embedded-controller registers.
- No blind use of another laptop's hardware profile.
- No arbitrary sysfs writes.
- No arbitrary root shell execution.
- No disabling firmware thermal protection.
- No unsafe fan curves.
- No disabling safety mechanisms.
- No unverified firmware modifications.
- No automatic kernel module installation.
- No arbitrary downloading and execution of scripts.
- Never expose generic privileged command execution.
- Validate every requested hardware operation.
- Verify hardware identity before model-specific actions.
- Detect conflicting third-party hardware tools.
- Implement safe recovery and rollback where supported.
- Return to firmware automatic fan management when
  custom control fails, where the hardware supports it.
- Handle suspend, resume, reboot and shutdown carefully.
- Preserve unrelated hardware settings.
- Treat every firmware version as potentially different.

Do not perform live hardware writes, modify system
services, install kernel modules or deploy privileged
configuration during development without explicit
user approval.

Use read-only detection and simulated hardware providers
for automated testing.

## Security

- Follow least privilege.
- Use narrow Polkit actions.
- Authorize each privileged operation.
- Validate D-Bus caller identity and inputs.
- Never trust data from the GUI or remote devices.
- Prevent path traversal and symlink-related attacks.
- Restrict privileged file operations to known interfaces.
- Use bounded messages, queues and timeouts.
- Protect against concurrent hardware write operations.
- Protect configuration and local databases.
- Never record sensitive clipboard contents in logs.
- Avoid collecting serial numbers and personal data.
- Do not expose unnecessary network listeners.
- Add threat models for privileged and remote interfaces.
- No hardcoded secrets.
- No insecure permission workarounds.

## UI/UX

Read and follow [DESIGN.md](DESIGN.md) before changing desktop UI. Update
the guide when changing shared visual, responsive or interaction rules.

Build a modern, sleek, native and interactive interface.

Use GTK4 and Libadwaita with Relm4 components.

Requirements:

- Adaptive and responsive layouts.
- Light, dark and system themes.
- Accessible controls and keyboard navigation.
- Consistent layouts and spacing.
- Searchable settings.
- Dynamic hardware-dependent navigation.
- Useful performance graphs.
- Honest loading, empty, disabled and error states.
- Clear reasons for unsupported functionality.
- No fake sensor readings.
- No nonfunctional controls presented as functional.
- Avoid excessive animation.
- Avoid unnecessary background operations.

The design must remain an original TuxDeck interface.

## Performance

Optimize based on measurements, not assumptions.

Target:

- Fast startup.
- Minimal idle CPU usage.
- Low memory consumption.
- Small distribution size.
- Responsive UI.
- Minimal battery impact.
- No memory or resource leaks.
- No unnecessary polling.
- No blocking I/O on the main UI thread.
- Event-driven architecture where possible.
- Adaptive sensor sampling.
- Lazy loading of expensive components.
- Bounded caches and history.
- Efficient cancellation and shutdown.
- Selective UI updates.

Use native APIs instead of repeatedly spawning commands.

Keep the privileged daemon independent of GTK and
unrelated desktop dependencies.

Do not sacrifice correctness or safety for optimization.

## Rust coding standards

- Prefer safe Rust.
- Unsafe code is denied by default.
- Any necessary exception requires justification,
  isolation, documentation and dedicated tests.
- Use typed domain models and errors.
- Never use panic, unwrap or expect as normal error
  handling in production code.
- Handle missing hardware and unavailable services.
- Avoid unnecessary allocations and cloning.
- Avoid global mutable state.
- Use explicit ownership and concurrency boundaries.
- Prefer small focused modules and reusable components.
- Document public APIs and complicated logic.
- Avoid dead code, duplicated logic and TODO-only
  implementations.

## Quality standards

Before treating any phase as completed, run:

- cargo fmt --all -- --check
- cargo check --workspace --locked
- cargo clippy --workspace --all-targets --locked -- -D warnings
- cargo test --workspace --locked
- cargo deny check advisories sources
- git diff --check

Use ./scripts/check.sh.

Add unit tests, integration tests, hardware fixtures,
mock providers, failure-path tests and regression tests.

Use real, verified APIs and documentation.

Never suppress compiler or linter errors merely to make
checks pass.

Never claim that untested hardware is supported.

Clearly distinguish between implemented, simulated,
verified, partially supported and planned features.

## Git policy

Respect all existing working-tree changes.

Do not overwrite unrelated files.
Do not reset, clean or force-push.
Do not commit or push unless requested.
Never include installation artifacts, target directories,
credentials or user data in Git.

## Documentation

Maintain:

- docs/PRODUCT.md
- docs/ROADMAP.md
- docs/architecture/
- docs/development/
- docs/hardware/
- docs/security/

Record architecture decisions and their rationale.
Record verified device capabilities.
Record supported distribution versions.
Record known limitations and testing requirements.

Keep the roadmap updated as development progresses.

## Release numbering

For each delivered change set, increment the workspace patch version once
(0.1.9 → 0.1.10, 0.1.99 → 0.1.100). Never roll over at a digit boundary.
Keep Cargo.lock synchronized. Build with make build and keep the version
in each package filename under build/ so earlier versions remain available.
