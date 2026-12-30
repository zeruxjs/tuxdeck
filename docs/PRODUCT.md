# TuxDeck Product Requirements

## Objective

Build a comprehensive native Linux control center
combining hardware, system, productivity, connectivity
and automation capabilities into one cohesive application.

## Current hardware scope

Acer Nitro 5 AN515-56 is the sole OEM target. Detect board, graphics,
keyboard and firmware variants independently. Preserve generic Linux
capabilities. Other manufacturers are reserved for community contributors
with direct access to the target hardware. Gate each control on its own
physical verification and recovery record. Prioritize deployable services
and this device over all later work.

## Hardware management

- Automatic hardware and capability detection.
- CPU and GPU information.
- RAM, motherboard and BIOS information.
- Fan RPM monitoring.
- Automatic and manual fan control where verified.
- Custom fan curves with safety validation.
- CPU, GPU, SSD and system temperatures.
- Keyboard backlight brightness.
- RGB lighting and supported effects.
- Screen brightness.
- Refresh rate and display configuration.
- Battery health.
- Battery charge limits.
- Power-off USB charging.
- CPU performance settings.
- GPU performance and hybrid graphics.
- Power profiles.
- Lid behavior.
- Webcam, microphone and touchpad switches.
- Supported manufacturer-specific options.

## System monitoring

- CPU utilization and per-core graphs.
- CPU frequencies.
- GPU utilization and VRAM.
- Memory and swap utilization.
- Disk health, storage usage and throughput.
- Network throughput.
- Running processes and resource consumption.
- Battery and power consumption.
- System uptime.
- Temperature history.
- Fan speed history.
- Configurable dashboards.
- Process and service monitoring.

## Clipboard

Bundle one optional GNOME integration with TuxDeck for native panel
menus and opt-in clipboard capture. Preserve per-user disablement on
upgrade. Keep focused GTK access available without Shell integration.

- Text and image clipboard history.
- Search and pin items.
- Text snippets.
- Global clipboard shortcuts where supported.
- Configurable retention.
- Size limits.
- Sensitive-content protection.
- Private clipboard mode.
- Application exclusions where available.
- Local-first storage.
- No mandatory synchronization.

Account for Wayland compositor limitations. Never
bypass desktop security boundaries.

## Productivity

- Application launcher.
- Global shortcuts.
- Screenshot tools.
- Screen recording.
- Color picker.
- QR code functionality.
- Quick notes.
- File search.
- OCR where justified.
- Keep-awake mode.
- Supported window-management functionality.
- Quick actions.
- Notification management.

## Networking

- Wi-Fi.
- Bluetooth.
- Hotspots.
- VPN management.
- DNS configuration.
- Network monitoring.
- Connection status.
- Network diagnostics.
- Firewall management where supported.

Use NetworkManager and BlueZ APIs where available.

## Audio

- PipeWire and WirePlumber integration.
- Output and input device management.
- Per-application volume.
- Microphone settings.
- Audio profiles.
- Equalizer where appropriate.
- Supported noise suppression integrations.

## Power management

- Battery information.
- Battery health.
- Charging thresholds.
- Performance and power-saving profiles.
- Suspend and resume handling.
- Lid behavior.
- Keep-awake actions.
- Charger events.
- Battery notifications.

## System maintenance

- Startup applications.
- System and user services.
- Package information and updates.
- Distribution-specific package integrations.
- Firmware information and fwupd integration.
- Disk information.
- Large file finder.
- Duplicate file finder.
- Safe temporary-file cleanup.
- USB information.
- System logs.
- Driver information.
- Backup management.
- System diagnostics.

Do not implement destructive cleanup automatically.

## Automation

Create a typed trigger, condition and action engine.

Example triggers:

- AC power connected or disconnected.
- Battery percentage.
- Temperature thresholds.
- Application launch or exit.
- External display connected.
- Scheduled time.
- Hardware state changes.

Example actions:

- Apply power profile.
- Apply verified cooling profile.
- Change brightness.
- Change keyboard lighting.
- Display notification.
- Toggle supported system controls.

Add conflict prevention, debounce, rate limiting,
validation and safe failure handling.

## Mobile integration — future expansion

Design extensible interfaces for future Android and
possibly iOS companion applications.

Future features:

- Secure device discovery.
- Explicit device pairing.
- Encrypted communication.
- Device revocation.
- Clipboard sharing.
- File transfer.
- Notification synchronization.
- Battery information.
- Media control.
- Remote input where desktop permissions allow.
- Device location functions only with explicit consent.
- Selected remote system controls.

Consider interoperability with existing protocols
where practical.

Do not invent cryptographic protocols.
Do not enable network services by default.
Do not allow unpaired remote devices to control TuxDeck.

## Distribution

Primary:
- Ubuntu.
- Debian.
- Linux Mint.
- Fedora.
- Arch Linux.

Future:
- Pop!_OS.
- Manjaro.
- openSUSE.
- Other major distributions.

Packaging:
- DEB.
- RPM.
- Arch packaging.
- Optional standalone CLI.
- Optional Flatpak or AppImage GUI where compatible
  with an appropriately installed system service.

## Development phases

Phase 0:
- Audit development environment.
- Validate architecture.
- Threat model.
- Dependency policy.
- Product roadmap.
- Build and test infrastructure.
- CI configuration.
- Design hardware capability contracts.

Phase 1:
- Foundational desktop shell.
- Navigation and component architecture.
- Settings and configuration.
- Native Wayland integration.
- Hardware discovery.
- Typed capability model.
- Generic hardware providers.
- Read-only device diagnostics.
- Mock hardware provider.
- CLI foundation.

Phase 2:
- System monitoring.
- Resource graphs.
- Event-driven data updates.
- Power and battery monitoring.
- Process information.

Phase 3:
- D-Bus interfaces.
- System daemon.
- User-session agent.
- Polkit authorization.
- Safe generic hardware controls.

Phase 4:
- Acer Nitro AN515-56 integration.
- Read-only model verification.
- Safe individual feature verification.
- Model-specific hardware profiles.
- Document required physical tests.

Phase 5 (deferred):
- Community contributions with physical test evidence per device.

Phase 6:
- Clipboard and productivity tools.

Phase 7:
- Networking, Bluetooth, audio and system maintenance.

Phase 8:
- Automation engine and profiles.

Phase 9:
- Secure mobile connectivity and companion integration.

Phase 10:
- Production hardening.
- Multi-distribution testing.
- Security review.
- Performance benchmarking.
- Packaging.
- Release infrastructure.

Every phase must have measurable acceptance criteria.
