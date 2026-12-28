# Phase 3 services

Use the lockfile's GIO 0.21.5 bindings directly. This retains the native
GLib event loop without requiring GTK, another async runtime or another
D-Bus implementation. Fixed XML in packaging/dbus is compiled into each
server. Changing the wire contract requires a new interface version.

| Bus and name | Object path | Methods |
|---|---|---|
| Session, io.github.tuxdeck.Session1 | /io/github/tuxdeck/Session1 | GetFeatures() → as, FeaturesChanged signal |
| System, io.github.tuxdeck.Hardware1 | /io/github/tuxdeck/Hardware1 | GetPanel() → (u percent, t generation, b enabled), SetPanelBrightness(u percent, t generation) → u applied |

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

The packaged daemon starts with **no panel enrolled**. Only the administrator
launch argument --verified-panel NAME can select a previously verified kernel
name. It is not a D-Bus field. Never enroll by model name alone. Before any
deployment, obtain approval for the specific panel, board, firmware, driver,
kernel and recovery test. Remove enrollment after changes until reverified.
The prototype does not maintain a durable firmware verification registry.

One raw panel with at least 100 steps, matching requested and actual values,
and a canonical device under /sys/devices is required. The client input is
5–100 percent of the raw maximum. Round up the target to avoid going below
the requested floor. Read only fixed sysfs fields. Only
[logind SetBrightness](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html)
performs changes. Its active seat and device checks still apply.

Packaging contains inactive templates for system and user units, D-Bus
activation, system bus policy and Polkit. Expected binary locations are
/usr/libexec/tuxdeck-daemon and /usr/libexec/tuxdeck-agent. Distribution
integration must review paths, sandbox compatibility and policy ownership
before deployment. No package installation is part of the test suite.

## Validation and remaining limits

Private bus tests replace hardware and both system authorities. They never
export the hardware interface on the host bus. The read-only development
probe found that logind GetSessionByPID could not associate this shell
with a session. Processes in a user-manager scope may encounter this even
on a Wayland desktop. Deny those clients. Never substitute another active
session based on UID alone. No physical panel, OEM feature, privileged
installation or live Polkit prompt was verified.
