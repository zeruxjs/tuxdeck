# Delivery plan

Each row depends on the indicated phases and a passing scripts/check.sh on its changes.
Keep physical evidence per board and BIOS. A passing fixture never authorizes a write.

| Phase | Depends on | Work | Exit evidence | Progress |
|---|---|---|---|---|
| 0 Foundation | — | Audit tree, host and ABI, define trust boundaries, policy and CI | Local checks pass and pinned workflow reviewed, hosted run tracked separately | Local checks passed, hosted CI pending |
| 1 Discovery | 0 | Shared provider contract, Linux discovery, Acer classifier, CLI, adaptive desktop, search, persistent appearance | Unknown, denied, malformed and conflict fixtures pass, host CLI agrees with sysfs, Wayland launch and manual keyboard/resize/restart checks | Implemented, manual UX checks pending |
| 2 Monitoring | 1 | Monitoring and power crates, CPU deltas per core, GPU/VRAM, RAM/swap, disk/network rates, processes/services, uptime, battery health and sensor history | Compare two samples per source with kernel counters, test counter reset and hotplug, bound graph history, verify hidden graphs stop | Planned |
| 3 Controls | 1,2 | Version IPC, isolate agent and daemon, reuse logind and power services, prototype brightness | Private bus tests reject spoofed, stale, unauthorized and concurrent requests, verify restore after failure and resume in simulation | Planned |
| 4 Nitro | 3 | Collect variant evidence, validate each fan, charging, keyboard, USB and performance interface independently | Record physical approval and readback per feature and firmware, test conflicts and automatic recovery before enabling any curve | Discovery only |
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

On 2026-12-28 the phase 0 and phase 1 local check runs passed. Seven tests
ran in the headless suite. The separate Wayland test passed for settings
navigation and dark appearance. CLI output matched board, BIOS, graphics
IDs, battery, backlight and NBFC evidence. Permission mapping was unit
tested. A real denied sysfs file and interactive keyboard, resize and
restart behavior still need coverage. Hosted CI has not run.
