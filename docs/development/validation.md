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
USB and service inventory are manual audit evidence. Future hotplug work
should reconcile udev events with fresh snapshots.
