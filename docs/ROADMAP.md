# Delivery plan

Each row depends on the indicated phases and a passing scripts/check.sh on its changes.
Keep physical evidence per board and BIOS. A passing fixture never authorizes a write.

| Phase | Depends on | Work | Exit evidence | Progress |
|---|---|---|---|---|
| 0 Foundation | — | Audit tree, host and ABI, define trust boundaries, policy and CI | Local checks pass and pinned workflow reviewed, hosted run tracked separately | Local checks and [Ubuntu CI](https://github.com/zeruxjs/tuxdeck/actions/runs/52251329779) passed |
| 1 Discovery | 0 | Shared provider contract, Linux discovery, Acer classifier, CLI, adaptive desktop, search, persistent appearance | Unknown, denied, malformed and conflict fixtures pass, host CLI agrees with sysfs, Wayland launch and manual keyboard/resize/restart checks | Implemented and validated locally on GNOME Wayland |
| 2 Monitoring | 1 | Monitoring and power crates, CPU deltas per core, GPU/VRAM, RAM/swap, disk/network rates, processes/services, uptime, battery health and sensor history | Compare two samples per source with kernel counters, test counter reset and hotplug, bound graph history, verify hidden graphs stop | Implemented and validated locally, GPU and fan readings fixture-tested |
| 3 Controls | 1,2 | Version IPC, isolate agent and daemon, reuse logind and power services, prototype brightness | Private bus tests reject spoofed, stale, unauthorized and concurrent requests, verify restore after failure and resume in simulation | Implemented and tested on private buses, no deployment |
| 4 Nitro | 3 | Collect variant evidence, validate each fan, charging, keyboard, USB and performance interface independently | Record physical approval and readback per feature and firmware, test conflicts and automatic recovery before enabling any curve | Read-only integration verified. Physical control acceptance blocked |
| 5 OEM expansion | 4 | Add ASUS, Lenovo, Dell, HP, MSI, Gigabyte/AORUS, Samsung, Surface and Framework adapters as evidence arrives | Positive and near-match negative fixture per adapter, unknown firmware stays locked | Planned |
| 6 Session tools | 1,3 | Clipboard history, pins, snippets, private mode, launcher, shortcuts, capture, QR, notes, search, OCR evaluation, notifications and window actions | Test retention and byte caps, portal denial and revocation on GNOME and Plasma, no sensitive logs | Planned |
| 7 Integrations | 2,3 | NetworkManager, BlueZ, VPN/DNS/firewall adapters, PipeWire/WirePlumber, packages, fwupd, logs, backups and cleanup preview | Test service disappearance, audio routing and rollback, zero deletion without confirmed preview | Planned |
| 8 Rules | 2,3,7 | Typed power, thermal, app, schedule and display events, conditions and profile actions | Replay storms with virtual clock, reject cycles, enforce debounce, cooldown and per-action authorization | Planned |
| 9 Companion | 3,6,7 | Evaluate interoperable pairing, Android then iOS, scoped clipboard/files, notifications, media, input, battery and location | Offline by default, test revocation, replay, path escape, transfer quotas and independent consent for each scope | Planned |
| 10 Release | 2–9 | Profile, audit, sign and package CLI, DEB, RPM and Arch, evaluate sandbox GUI | Clean install, upgrade, removal and rollback on documented versions, publish notices, review threats and benchmark deltas | Planned |

Start distribution testing on Ubuntu 24.04 and 26.04, then Debian, Mint, Fedora and Arch.
Track Pop!_OS, Manjaro and openSUSE separately. Require actual compositor and package
tests before claiming support. Deferred capabilities remain unavailable.

## Validation record

Phase 0 and Phase 1 passed local workspace checks on 2026-12-28. The linked
hosted run covers the initial commit only. Phase 1 has ten headless tests
and one native display test. The display test exercises the production shell
at 940 and 360 logical pixels and back, registered keyboard shortcuts, search
focus, filtering, dark mode and conditional Hardware navigation. Two separate
processes save and load appearance in a private test directory.

The CLI matched direct sysfs reads for DMI, BIOS, graphics, USB device count,
battery and backlight. Fixtures exercise missing and malformed attributes,
a real permission denial under an unprivileged UID and conflict removal.
No hardware controls were tested or enabled.

Automated GTK checks exercise the registered actions directly. Physical
keystrokes, assistive technology and other compositors remain manual release
checks. Phase 2 can begin independently of those checks.

### Phase 2 validation

The [monitoring implementation](architecture/monitoring.md) passed workspace
and native Wayland checks. The native test visits all eleven categories,
waits for graph history, hides Monitor for longer than a sampling interval,
checks that the cards stay cleared and reopens the page. Unit tests cover
guest ticks, reset, zero duration, device changes, capacity units, invalid
charge, bounded history and synthetic GPU, fan and temperature inputs.

Two CLI runs on the AN515-56 were compared with independent kernel reads.
CPU samples were 18.2% and 24.1% versus 18.06% and 24.31%. CPU package
temperatures matched at 66 and 64 °C. Memory, swap, battery, NVMe and Wi-Fi
were cross-checked. Separate measurement windows included small differences
in I/O and process counts. Both service cgroup counts matched. No battery
unplug, physical fan control or GPU workload test was performed.

### Phase 3 validation

The [service prototype](architecture/services.md) comprises versioned interfaces,
a session capability agent, a system daemon, one Polkit action and shared CLI
and desktop clients. The test uses the real daemon dispatcher, authorization
code and private D-Bus connections with simulated logind, Polkit and backlight.
It checks invalid signatures and bounds, stale snapshots, denial, overlap,
successful readback, suspend and resume signals, rollback and caller loss.
A second test launches the unprivileged agent on a disposable session bus.
The daemon is read-only by default. Live policy, installation, panel changes
and real suspend/resume remain unverified and require explicit approval.

Local Phase 3 validation passed 22 headless Rust tests, the session-agent
smoke test and the Wayland integration test under isolated Weston. The
host desktop was locked during the direct Wayland run, which timed out.
No hosted result is claimed for the new CI configuration.

### Phase 4 validation

The [Acer reference audit](hardware/an515-56.md#phase-4-reference-audit)
records the per-feature decisions and outstanding physical tests. The CLI
matched direct DMI, EC parameter, cooling state and missing input checks.
The isolated Wayland test exercised the Nitro shortcut and generic fallback.
Fixtures cover different firmware, mismatched board or PCI evidence, WMI
binding and overrides, conflicting managers, malformed thresholds, keyboard
channels, platform profiles and ACPI fan feedback. No supported OEM write
interface was established. Live approval and recovery testing remain open.

### Phase 4 follow-up on AN515-56 V1.10

See [interface evidence and the test record](hardware/nitro-phase4.md).
Each row depends on the evidence in the preceding column.

| Stage | Requires | Result and remaining exit criteria |
|---|---|---|
| A Upstream audit | Exact variant | Reviewed Linux, NBFC and three Acer projects. No transferable write profile established. |
| B Firmware mapping | A and local ACPI | Mapped read methods. Establish documented fan ownership, automatic mode and reset semantics before D. |
| C Tachometers | B | Read both channels on the laptop. Verify channel response independently, especially GPU under load. |
| D Manual and automatic | B, C and exclusive ownership | Simulator only. Require safe automatic recovery, verified bounds and explicit physical approval. |
| E Curves | D | Simulated interpolation, hysteresis and fault release. Require independent watchdog and physical failover before activation. |
| F Peripherals | A and B | Read keyboard firmware setting. UPower clients implemented. Verify lighting, charge limit and USB power independently before claiming device support. |
| G Profiles | System power manager | Balanced and Performance verified, original restored. Check AC changes, resume and thermal behavior. Acer-specific modes remain unverified. |
| H Acceptance | C through G | Temporary adapter test and profile transaction passed. Physical control, recovery, restart and lifecycle matrix still open. |

The follow-up adds a build-only sensor package, refreshable desktop readings
and read-only per-fan mode and duty probes to stages B–D. The new probes
await physical testing. Stage F has private-bus keyboard and battery
transaction coverage. The physical gates in the table still apply.
