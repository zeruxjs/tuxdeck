# Delivery plan

0.1.36 replaces the RGB button grid with one effect selector and contextual controls. Timeout writes and alternate physical colors need verification.

0.1.35 adds slow and fast purple breathing. Brightness 35% had no visible effect compared with 100% and remains a preview for this controller.

0.1.34 adds individually confirmed Neon, blue Shifting and green Zoom. Static readback did not match visible behavior and remains preview-only.
0.1.33 removes manual save and apply steps for fan and keyboard preferences. Verified keyboard effects apply on selection. Fan changes and custom RGB parameters remain local previews.

0.1.32 separates local saves from hardware application and adds CLI status and window focus refresh. Five additional animation requests matched firmware but the owner saw no transition. They remain gated.

0.1.31 provides a scoped RGB Polkit rule, driver diagnostics and an explicit one-boot module loader. No automatic module loading.

0.1.30 adds two physically observed AN515-56 RGB effects. Remaining work includes installed service verification, power transitions, independent static zones and additional effects. See [device evidence](hardware/nitro-phase4.md).

0.1.23 implements offline Acer WMI fan request encoding and reply verification. Live control is blocked on a verified transition sequence, safe duty limits, independent failover and physical verification. No write transport is enabled.

0.1.22 audits NBFC-Linux 0.4.0 against Scala_TLM V1.10 and separates manual targets from RPM and firmware auto. The AN515-57 word-write profile fails the width check. Physical writes remain blocked.

0.1.21 restores Fan Control settings, local save and discard, and two-channel mode readback. SSDT14 inspection found no verified actuator mapping. Hardware writes remain blocked pending verified mode transitions, independent failover and physical recovery checks.

0.1.20 separates GPU identity from fan telemetry, replaces ineffective draft controls with live monitoring and peak tracking. Bounded GPU exercise and read-only controller comparison both returned zero on the second channel. Manual operation and recovery remain unverified.

0.1.19 adds profile-gated Fan Monitor, two independent RPM displays and local speed drafts. Observed 1764 and 1935 CPU RPM, GPU 0 RPM, both modes automatic. Pending live UI review, nonzero GPU evidence, validated writes, an independent watchdog and recovery verification. Phase 4 remains open.

0.1.18 introduces symbolic clipboard row actions in GNOME integration version 2. Live panel review pending.

0.1.17 adds live GTK language bindings and defers GNOME discovery to normal login. Verify on a live session with all three languages and a fresh package install.

0.1.16 adds sparse desktop and GNOME menu translations, English fallback and an opt-in language selector. Hindi and Spanish are partial. Plural forms and full RTL layout review remain pending.

0.1.15 distinguishes missing package files, pending GNOME discovery, global extension disablement and activation failures. Activation waits for discovery and respects per-user opt-out. Live verification pending.

0.1.14 bundles GNOME Shell 50 panel menus and opt-in cross-app history.
Pending live verification of activation, upgrades with integration disabled,
background capture, privacy transitions and tray fallback.

0.1.13 adds optional XDG Clipboard access across apps and a tray preview
permission action. GNOME grant, transfer, cancellation and revocation
remain unverified in a live session.

0.1.12 introduces the compact clipboard picker, GNOME tray actions, icon
styles, custom input styling and a title bar app menu. Clipboard now uses
one full-height page container. Visual and desktop integration review is pending.

0.1.11 adds a dedicated clipboard tray icon while history is enabled.
Panel placement and interaction await desktop verification.

0.1.10 replaces the earlier extension approach with native GTK clipboard
history, search, pinning, restore, expiry and optional PNG capture. Capture
is limited to clipboard offers while focused. Global capture, source app
exclusions and runtime verification remain open.

0.1.8–0.1.9 introduced the tray, session worker, CPU and memory sampling
and privacy controls. See [session design](architecture/background.md).

0.1.7 adopts MIT for the application and services. The separate kernel
driver retains GPL-2.0-only. Store publication remains optional.

0.1.6 adds a searchable Settings directory, project links, AppStream metadata
and packaged launcher icon sizes. Software-center rendering is unverified.

0.1.5 adds bundled navigation icons, compact mode and a pinned Settings
footer with an upward submenu. Short-window and touch review are pending.

0.1.4 keeps Settings pages in one column. Customization uses dropdowns
that move below their labels on narrow screens. Visual review is pending.

0.1.2 adds adaptive page columns and persistent appearance and motion choices.
Visual verification is pending. See [DESIGN.md](../DESIGN.md).

0.1.1 resets the desktop to a custom navigation shell. Only About is populated.
Prior hardware panels, monitoring and appearance settings are disconnected
pending redesign. CLI and service capabilities are separate from GUI availability.

Desktop packaging now includes login startup, launcher, CLI, scoped brightness
authorization and confirmed self-removal. Installation, upgrade, login,
authorization and uninstall verification remain pending.

Each row depends on the indicated phases and a passing scripts/check.sh on its changes.
Keep physical evidence per board and BIOS. A passing fixture never authorizes a write.

| Phase | Depends on | Work | Exit evidence | Progress |
|---|---|---|---|---|
| 0 Foundation | — | Audit tree, host and ABI, define trust boundaries, policy and CI | Local checks pass and pinned workflow reviewed, hosted run tracked separately | Local checks and [Ubuntu CI](https://github.com/zeruxjs/tuxdeck/actions/runs/52251329779) passed |
| 1 Discovery | 0 | Shared provider contract, Linux discovery, Acer classifier, CLI, adaptive desktop, search, persistent appearance | Unknown, denied, malformed and conflict fixtures pass, host CLI agrees with sysfs, Wayland launch and manual keyboard/resize/restart checks | Implemented and validated locally on GNOME Wayland |
| 2 Monitoring | 1 | Monitoring and power crates, CPU deltas per core, GPU/VRAM, RAM/swap, disk/network rates, processes/services, uptime, battery health and sensor history | Compare two samples per source with kernel counters, test counter reset and hotplug, bound graph history, verify hidden graphs stop | Implemented and validated locally, GPU and fan readings fixture-tested |
| 3 Controls | 1,2 | Version IPC, isolate agent and daemon, reuse logind and power services, prototype brightness | Private bus tests reject spoofed, stale, unauthorized and concurrent requests, verify restore after failure and resume in simulation | Test package installed. Both services and bounded brightness transaction verified. Lifecycle acceptance open |
| 4 Nitro | 3 | Collect variant evidence, validate each fan, charging, keyboard, USB and performance interface independently | Record physical approval and readback per feature and firmware, test conflicts and automatic recovery before enabling any curve | Profile switch and earlier sensor trial recorded. OEM controls pending |
| 5 Contributor providers | 4 | Future community contributions only | Physical evidence per variant and recovery path | Deferred |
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

## Remaining work in priority order

Acer Nitro 5 AN515-56 is the only OEM implementation in scope. Leave later
phases deferred. A checked software test does not close a physical gate.

### Phase 3 deployment

- [x] Private system and user bus contracts, denied callers, readback failures, sleep and stale generation tests.
- [x] Build and inspect all three DEB modes with policy, activation files and hardened units. Verify private agent activation.
- [ ] Verify revocation and package removal on the target host.
- [x] Verify both bus activations and recovery after service restarts on the target Ubuntu system.
- [x] Test the exact panel through the installed service and verify authenticated increase and raw rollback.
- [x] Obtain visual confirmation, install and upgrade through dpkg, enroll the normal panel slider and verify it in GNOME.
- [ ] Exercise lock, denial, sleep, resume and shutdown on the target. Never replay hardware requests at startup.
- [x] Verify settings persistence and display actionable service errors in both clients.

### Phase 4 physical acceptance

- [x] Match reference DMI, PCI, WMI, kernel and EC. Review SSDT and upstream protocols before additional sensor reads.
- [x] Read both RPM, temperature, mode and duty channels at idle. Cross-check GPU with NVIDIA and CPU with coretemp.
- [x] Run separate bounded CPU and GPU workloads. Stop on thermal limits and verify cooling afterward.
- [ ] Establish independent GPU tachometer response. The load trial returned zero and hit its CPU stop threshold.
- [ ] Resolve competing access. Confirm safe automatic restoration and independent failover before exposing maximum, manual or curves.
- [ ] Verify red keyboard brightness and timeout. The owner confirmed single-color hardware. Verify visual effect and exact restoration.
- [ ] Check charging bounds on AC, health and shutdown USB behavior with external observation.
- [ ] Verify CPU and GPU policy, thermal behavior, AC transitions and resume. Preserve the prior profile.
- [x] Publish the contributor guide, schema and compatibility matrix. Reconcile every result with the physical record.

### Local validation of deployment and controls

On Ubuntu 26.04.1, scripts/check.sh passed with 38 successful test executions
including managed-session rejection, authorized test rollback, overlapping
sleep and shutdown, peripheral status and restart persistence. The isolated
Weston suite passed, including expanding and collapsing the Nitro graphs.
The three service package modes passed staged unit and policy checks and
private agent activation. The expanded read-only sensor package built with
vermagic 7.0.0-56-generic. Before installation, when locked, the panel reported 0 actual and 5894 requested
steps. This fails the enrollment precondition. Resume physical checks only
when unlocked and approved, using [the runbook](development/services.md)
and [the device matrix](hardware/compatibility.md).


### Installed trial

The [service trial](development/services.md#installed-test-mode-trial-on-ubuntu-26041)
and [updated adapter trial](hardware/nitro-phase4.md#physical-follow-up-on-the-expanded-adapter-2026-12-28)
supersede the earlier locked-session record. The later approved upgrade enabled the verified brightness slider. The read-only sensor package is installed for 7.0.0-56-generic and manually loaded for this boot. The native GNOME Wayland test passed on the unlocked laptop. The isolated
test now starts and stops the local agent before closing its private bus.
This resolved a teardown signal error. Weston still logs a layer warning
after the tests pass when the disposable compositor shuts down.

### 0.1.24 — Phase 4 cooling recovery
- [x] Offline two-channel transitions, readback and recovery tests.
- [x] Compile isolated guard object and exercise expiry with a fake clock.
- [ ] Verify the AN515-56 firmware command sequence, safe ranges and automatic reset.
- [ ] Integrate the guard with a verified driver, lifecycle hooks and authorized service. Require approved physical recovery tests before enabling manual controls.

### 0.1.25 — Native Acer fan transport
- [x] Inspect Acer's AN515-56 channel metadata and compile isolated Linux WMI operations for automatic, maximum and manual targets.
- [ ] Establish firmware recovery guarantees and verify Max to Auto separately from manual duty. No live approval or actuator enrollment yet.

### 0.1.26 — Terminal entry points

- [x] Package detached desktop launch, command registry, nested help, version aliases and shell completions. Include private report export.
- [ ] Verify installed launcher lifetime and interactive Bash, Zsh and Fish completion on desktop sessions.
- [ ] Future work includes developer helpers, plugin permissions, package preferences and consent-based backup, import and device sync. See [CLI guide](development/cli.md).

### 0.1.27 — Developer CLI

- [x] Add developer tool discovery, local SSH inventory, randomness, TLS, foreground proxy, Docker, Git, IP and port commands.
- [x] Add explicit Docker repository installer, per-user package manifest, APT constraints, tracked updates, help, completion and [operator guide](development/cli.md).
- [ ] Validate workflows in disposable sessions, including interrupted installs, certificate renewal, network recovery and port ownership.
- [ ] Evaluate provider-specific release selection beyond APT. Desktop panels, plugins, backup and sync remain separate work.

### 0.1.28 — Separate developer and desktop commands

- [x] Scope execution, help and shell completion to tux for developer tools and tuxdeck for system controls. Preserve the combined tuxdeck-cli entry point for scripts.

### 0.1.29 — Keyboard Backlit

- [x] Read actual keyboard fields and verify the distinction between reported state and visible lighting. See [physical record](hardware/nitro-phase4.md#keyboard-lighting-on-the-reference-unit--0129).
- [x] Add a UPower brightness client to the page, layout-dependent presets, four zone switches and colors, and five animated previews.
- [x] Build an isolated, authorized red recovery path for the exact dark state.
- [ ] Owner deferred recovery. Verify visible red and brightness before any further color testing. Determine whether all four zones can light independently. Keep hardware animation writes disabled pending physical verification.
