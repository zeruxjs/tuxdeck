# Trust boundaries and safety

Protect thermal management, session data, credentials and device integrity.
Treat local callers, firmware strings, profiles, automation and paired peers as
untrusted. Same-user malware can read user settings. Store no secrets there.

* System bus spoofing and confused deputy attacks — resolve the unique sender
  from the bus, authorize that system-bus-name with Polkit for every operation
  (e.g. io.github.tuxdeck.set-panel-brightness). Default deny, require active
  local session, cancel on disconnect. Never trust a supplied UID or proxy a
  remote request using ambient session authority.
* Races and denial of service — cap request size, queues, caller rates and
  deadlines. Lock per device, recheck generation, identity, driver, safe range
  and competing managers after authorization. Resolve only fixed kernel
  attributes under trusted descriptors, reject unexpected symlink traversal.
* Firmware damage — no raw EC, copied profiles, forced quirks or module loads.
  Preserve unrelated settings, read back changes and roll back on mismatch.
  Require a tested firmware-auto fallback and watchdog before manual cooling.
  Validate curve bounds and hysteresis. Restore auto on sensor loss, crash,
  suspend or shutdown, re-probe on resume and boot. Keep thermal protections.
* Clipboard and mobile — default off, redact content and identifiers, private
  retention limits, no listeners until opt-in. Use reviewed mutual authentication
  and encrypted transport libraries, explicit pairing confirmation, keyring
  storage, per-device grants and immediate revocation. Require local approval
  for remote controls and portal consent for input. Isolate received files,
  reject traversal, symlinks and overwrite. No remote privileged endpoint.

## Phase 3 enforcement and residual risks

- The system service connects to the fixed Linux system socket. The bus
  assigns the unique sender. Resolve UID and PID through the bus, then
  require matching logind session ownership, active, local, unlocked,
  Wayland and outside sleep. Reject UID 0 as a requesting client.
- Check [Polkit](https://polkit.pages.freedesktop.org/polkit/polkit.8.html)
  with subject system-bus-name and action io.github.tuxdeck.set-panel-brightness
  for each change. Default policy denies inactive and other callers and
  requests administrator authentication for active users. No retained grant.
  Require an affirmative, non-challenge response. Recheck session and sender
  after authorization. Losing the caller prevents a pending decision being
  used. An outstanding prompt may remain until Polkit finishes or times out.
- Fixed-size input signatures, one in-flight request, one-second minimum
  between authorization starts, 1.5-second backend call timeouts and a
  30-second authorization timeout bound the worker. Other clients can see
  Busy while authentication is pending. Flood resistance still depends on
  system bus limits. The policy disallows attached descriptors for methods.
- A generation is a freshness hint, never a credential. Invalidate on observed
  panel changes and sleep transitions. Recheck the panel after authentication
  and just before dispatch. A concurrent external brightness manager can still
  race logind. Re-probe after resume without replaying the old setting.
- Read back the target. On transient readback failure, compensate only after
  re-establishing the exact same device and our target in the same sleep
  epoch. Restore only the captured baseline and verify it. A timeout,
  unexpected value or changed device can leave state uncertain. Report
  RecoveryFailed and do not overwrite a possible external change. These
  checks cannot provide atomicity against third-party writers.

## Nitro sensors and system power services

The optional kernel adapter runs with kernel authority. A malformed reply,
unexpected firmware side effect or driver defect could destabilize the host.
Limit binding to the audited identity and sensor mask. Serialize calls, check
status and reply sizes, expose only read attributes and never load from the
GUI or daemon. Out-of-tree loading taints the kernel until reboot. Require
separate review and approval for each experiment.

Power and peripheral requests go directly to system services using their
existing policy. Recheck the snapshot and target before setting, then read
back. These checks cannot make separate D-Bus calls atomic. After timeout or
unconfirmed readback, refresh state before another change. Never retry a
write automatically or fall back to raw firmware access.

## Service activation and probe

The [service package](../development/services.md) is local and unsigned.
Review the exact source and resulting package before privileged installation.
No root build or helper shell is needed. On this system desktop applications
can live inside user@UID.service. The additional session resolution described
in [services](../architecture/services.md) requires a verified manager unit,
an active seated display and a fresh authorization for the original sender.
Manager membership alone cannot establish physical user presence.
No inactive grant is permitted. The test method takes only a generation.
Service termination mid-probe can leave the panel brighter. Recovery uses
the desktop brightness keys. A stale panel, sleep or shutdown signal blocks
compensation. This logic must never be reused as a cooling watchdog.

## Desktop package authorization

The desktop DEB installs 40-tuxdeck-brightness.rules. Each Polkit check for
io.github.tuxdeck.set-panel-brightness can succeed without authentication for
an active local sudo-group user. Any process in that session can request this
action, including a compromised app. The service still enforces session,
panel enrollment and range checks. Other actions retain their system policies.
Removing the desktop package removes this rule. The GUI stays unprivileged.
After confirmation it runs pkexec with fixed arguments for dpkg to purge
only tuxdeck. No user-provided package name, path or shell command is accepted.

## Session worker and clipboard

The bundled integration runs inside GNOME Shell with session access.
Review it as trusted desktop code. Keep all history inside Shell while
active. Bus presence and the open-menu request convey no clipboard data
or authority. Untrusted local clients may trigger UI or disrupt routing.
The fallback desktop owns history through GTK and GDK. Capture defaults
off. A separate opt-in key prevents carrying over legacy extension consent.
Clipboard data stays out of logs, notifications and persistent storage.
The menu sends numbered sizes to the GNOME Shell name owner. Opt-in text
previews can expose short entries in full to that session peer. The name
is a routing check, not proof of process identity. A malicious session app
could claim it in the absence of the shell. Leave previews off on untrusted
sessions. Hide previews overrides the tray preference. Private mode hides
all entry rows. Only the picker and settings links go to other tray hosts.
 Untrusted data is size bounded and transfers time out.
Text is displayed as plain text. PNG payloads are offered back to the
clipboard without image decoding. Any local session client can invoke
tray actions and read the aggregate resource summary. No tray action
authorizes privileged work.

MIME sensitivity markers are advisory. Per-app exclusions are unavailable. A malicious
or unmarked source can evade them. History is visible to anyone with
access to the unlocked session and potentially in swap or crash dumps.
Use private mode before handling sensitive content. Hiding previews alone
does not protect stored text. Replace sensitive contents before resuming capture. Clearing history does
not clear the current selection, which can be offered again on focus.

Fallback cross-app recording requires an explicit user action and a successful
portal grant on a dedicated connection. Never omit the zero input device
mask. Reject any screen stream, device access or missing clipboard grant.
Treat SelectionOwnerChanged as untrusted data. Match the portal sender and
session path, bound formats and reads, and never log payloads. On private
mode, cancel pending reads and end the session. Do not restore permission
automatically. The resource worker does not receive clipboard descriptors.

### Cooling lease prototype

Treat owner death as possible after any command. The isolated guard attempts
automatic mode on both channels after timeout and retains recovery ownership
on failure. Its 250 ms checks and 1500 ms lease are provisional. A blocked
firmware call can delay restoration indefinitely. Before deployment verify
independent thermal protection, caller binding, exclusive ownership, bounded
firmware response and recovery across suspend and teardown on the exact device.

### Developer CLI 0.1.27

The desktop daemon accepts no developer commands. Local wrappers call fixed
tool paths with separate arguments. Git and Docker inherit the user's
configuration and trust boundary, including hooks and remote contexts.
Manager transactions and public certificate issuance use explicit sudo
commands. No new Polkit rule, daemon method or password storage is involved.
The Docker installer is a root-owned, argument-free package file. It
refuses pre-existing sources, checks the primary signing key and scopes it
to a repository. Never execute a checkout copy as root.

The package manifest is local install intent, not authorization for
background actions. SSH imports do not change login policy. Private
exports require a new path. The port helper uses isolated Python with
a fixed program, checks the caller and listening socket inode and signals
via pidfd. Closing a socket after inspection can still race signalling.
Changes to NetworkManager profiles can interrupt future connectivity.
Review the [operator guide](../development/cli.md) before privileged use.

### Keyboard recovery

Only the explicit recovery build enables RestoreKeyboardRed. A fixed,
argument-free system-bus method uses a separate auth_admin Polkit action.
Panel permissions never authorize lighting. The daemon checks the sender,
unlocked local Wayland session, sleep epoch, conflicts, driver and baseline.
The recovery unit permits one writable sysfs file. The driver rechecks the
board and exact dark snapshot under the WMI lock, permits one fixed target
and compares all affected fields. A failed write attempts to return to
the software-enabled dark baseline and latches a fault on failed recovery.
An acknowledgment cannot verify visible LEDs. The application does not
expose a command for enabling PSEE, clearing it, or writing raw registers.

### Keyboard effects

SetKeyboardEffect accepts only seven validated tuples across five animations. The daemon requires
explicit RGB enrollment, interactive Polkit authorization for changes, an
unlocked local session and unchanged hardware state. The optional module
compares all 19 bytes under its query lock and preserves the 12 zone bytes.
A failed write or mismatched readback triggers an attempt to restore the
previous preset. Failed restoration blocks further access. The default
sensor has no write endpoint. Never infer physical RGB support from DMI alone.

The RGB service variant grants only set-keyboard-effect to active local
sudo-group users without repeated prompts. This includes other processes
running as that user. The rule does not authorize loading drivers, red
recovery, panel tests or package installation. The service revalidates the
unlocked seat and the kernel checks the current preset before a write.
