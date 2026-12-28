# Phase 3 services

Use the lockfile's GIO 0.21.5 bindings directly. This retains the native
GLib event loop without requiring GTK, another async runtime or another
D-Bus implementation. Fixed XML in packaging/dbus is compiled into each
server. Incompatible changes require a new interface version. New optional methods must fail closed with older services.

| Bus and name | Object path | Methods |
|---|---|---|
| Session, io.github.tuxdeck.Session1 | /io/github/tuxdeck/Session1 | GetFeatures() → as, FeaturesChanged signal |
| System, io.github.tuxdeck.Hardware1 | /io/github/tuxdeck/Hardware1 | GetPanel() → (u percent, t generation, b enabled), SetPanelBrightness(u percent, t generation) → u applied, TestPanel(t generation) → u restored |

GetFeatures reports observed owners of the desktop portal, UPower, logind
and TuxDeck hardware service. Owner changes trigger an invalidation signal.
Absence of a name can mean a service has not started. A name grants no
permission. Power monitoring continues to use UPower and kernel readings.

Hardware requests use the system bus directly. The user agent never acts as
a privileged relay. Status is loaded when Hardware opens. The CLI accepts
session and brightness for read-only inspection. A brightness argument is
an explicit change request. Both interfaces use the same typed clients.
Errors include Invalid, Denied, Busy, Unsupported, Conflict, Failed and
RecoveryFailed. A transport timeout can leave the outcome unknown. Refresh
before retrying and never automatically replay a failed operation.

## Enrollment and deployment boundary

The default package is read-only. The optional test and verified modes
are mutually exclusive. The administrator selects the unit arguments
`--test-panel intel_backlight KERNEL` or `--verified-panel intel_backlight KERNEL`.
Only the test mode allows TestPanel. It increases raw brightness by three
percentage points for 1.2 seconds and restores the exact raw baseline after
checking for intervening changes. Only verified mode allows the normal slider.
The daemon checks the running kernel, DMI record, exact i915 PCI path,
connector state and 19200-step raw panel on each operation. The kernel
device name alone grants no access. The test package does not self-enroll.

One raw panel with at least 100 steps, matching requested and actual values,
and a canonical device under /sys/devices is required. The client input is
5–100 percent of the raw maximum. Preserve the raw level if the displayed percentage is unchanged. For changes, round up the target to avoid going below
the requested floor. Read only fixed sysfs fields. Only
[logind SetBrightness](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html)
performs changes. Its active seat and device checks still apply.

See [deployment](../development/services.md) for the package lifecycle.
The systemd units restart on failure. D-Bus activation starts the daemon
and agent on demand. The agent never forwards changes. System power profiles
and eligible UPower peripherals use their own service policy through core.

## Session resolution

Prefer GetSessionByPID. Only NoSessionForPID permits an additional lookup.
On this GNOME host VS Code belongs to the systemd user manager. Verify its
system unit against the sender UID with GetUnitByPID, then obtain logind's
Display for that user and require a user-class session on an actual seat.
Both paths require an active local unlocked Wayland session, no sleep or
shutdown transition, and Polkit authorization of the original unique sender.
Never select a session solely by UID. Private bus tests cover both paths
including a mismatched unit. A live positive panel probe passed. The negative Polkit test is still open.
