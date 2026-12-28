# Engineering baseline

2026-12-28 local audit — Ubuntu 26.04.1 LTS, 7.0.0-56-generic, GNOME Wayland,
Rust/Cargo stable 1.101.0, cargo-deny 0.22.3, GTK 4.22.4 and Adwaita 1.9.1.
Bus inventory includes systemd, login1, PolicyKit1, UPower, PowerProfiles,
NetworkManager, BlueZ, fwupd, PackageKit, UDisks2 and GNOME/GTK portals.
PipeWire and WirePlumber active. Presence alone establishes no permissions.

Keep [resolver 3](https://doc.rust-lang.org/edition-guide/rust-2024/cargo-resolver.html)
and the locked [Relm4 0.10.1](https://docs.rs/crate/relm4/0.10.1/features)
family with gtk4 0.10.3 and libadwaita 0.8.1. GNOME 45 feature selects GTK
4.12 and Adwaita 1.4 for [adaptive split views](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/1-latest/class.OverlaySplitView.html).
No GNOME shell dependency. CI targets Ubuntu 24.04 LTS. Recheck native floors
including Pango 1.52 and GIO 2.78 before adding older distributions.

Prefer std, kernel/services, GTK stack, then reviewed crates before utilities.
Review maintainer history, advisories, features, lock diff, license and binary
cost for each addition. Use cargo tree -e features and cargo deny list -l license.
No git sources. Allow MIT, Apache-2.0, Unicode-3.0 and target-lexicon's LLVM
exception. Private unpublished workspace license is undecided. Review native
LGPL redistribution and notices separately before packaging.

Run ./scripts/check.sh per phase. Use fixture trees and mock providers in CI.
On a non-root Wayland session compare CLI with dashboard, switch sidebar by
keyboard, shrink to 360px, search appearance, restart and verify persistence.
Test missing services, malformed settings, denied reads and a second compositor.
For release builds record ten cold/warm launch times, idle RSS and CPU over
60 seconds, package bytes and battery discharge under fixed load. Compare
medians on the same machine before accepting regressions. No baseline yet.
Use one-shot discovery, bounded history and cancellable subscriptions for live
pages, measure idle wakeups after hiding them.

Run the extra display test from an unprivileged Wayland session with
`G_DEBUG=fatal-criticals cargo test --locked -p tuxdeck-desktop -- --ignored`.
The normal workspace suite intentionally skips this display-dependent test.
The original bootstrap had two identity tests, unused workspace aliases,
synchronous UI reads, no CI and no license gate. All project files were
untracked at audit time, so also scan untracked source for trailing whitespace.

The Linux provider samples the first readable matching input per category.
Hardware shows a startup snapshot, with temperature and fan input names
only. No continuous monitoring. NBFC markers may outlive the process.
PCI graphics IDs come from the [kernel PCI ABI](https://docs.kernel.org/PCI/sysfs-pci.html).
USB discovery counts device entries without serials, interfaces or root hubs.
Service inventory remains manual audit evidence. Future hotplug work
should reconcile udev events with fresh snapshots.

### Phase 1 regression checks

Run ./scripts/check.sh as a regular user so the mode-000 fixture produces
a real permission error. Run ./scripts/check-wayland.sh inside the graphical
session. It presents a temporary native window, tests wide and narrow layouts,
and checks theme restart behavior with an isolated XDG directory. No input
injection or changes to the user’s settings are required.

### Phase 3 regression checks

Install development prerequisites dbus-daemon and libglib2.0-bin on Ubuntu
for private bus tests. Run ./scripts/check.sh as an unprivileged user. It
includes the simulated daemon test and scripts/check-ipc.sh, which launches
the real session agent on an isolated user bus. The agent may observe
existing system service owners. Nothing is installed. No test calls a live
brightness setter. Run ./scripts/check-wayland.sh for the GTK path.

The local systemd verification used temporary unit copies with ExecStart
pointing at built debug binaries because /usr/libexec was not populated.
The user manager reported an unrelated spice-vdagent unit warning. Parsed
the wire XML with gdbus-codegen and checked policy XML well-formedness.
Real bus policy loading, service activation and Polkit prompts remain
deployment tests. No third-party version was added to Cargo.lock.

For a locked desktop or CI runner, use ./scripts/check-headless.sh with
Weston available. It runs the same Wayland assertions on a temporary socket
and private session bus. In Phase 3 the locked GNOME session timed out
waiting for the monitored page to map. The isolated Weston 14.0.2 run
passed. The modified hosted workflow still needs a push to run.

### Phase 4 checks

Use cargo test --locked -p tuxdeck-hardware -p tuxdeck-platform for isolated
profile tests. The ACPI regression fixture includes 370 unrelated entries,
matching the scale of the reference host. Synthetic PWM, threshold and
lighting attributes test parsing only. The hardware comparison and native
Wayland tests are separate from these fixtures. Headless Weston may emit
portal warnings about missing desktop input seats or PipeWire.

For the optional Nitro adapter, run `./scripts/build-nitro-sensors.sh` on
the reference kernel with matching headers and GCC. This builds only under
target/nitro-sensors. Check vermagic with modinfo and review the
[hardware record](../hardware/nitro-phase4.md). Loading is outside CI and
requires explicit approval. Ordinary tests must never change live profiles.

On the reference Ubuntu kernel, `./scripts/package-nitro-sensors.sh` builds
a local experimental amd64 Debian package in target. It checks the module
vermagic and absence of an autoload alias. Inspect the archive with dpkg-deb.
There are no installation hooks or module loading steps. The package is
unsigned and tied to the exact kernel release. Do not disable Secure Boot
or change kernel policy to load it.

The core keyboard and battery tests run a fake UPower on a disposable bus.
They cover typed reads, writes, stale requests and false acknowledgements.
The Wayland suite exercises the Nitro refresh button even on generic hosts.
