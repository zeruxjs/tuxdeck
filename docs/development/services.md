# Local Ubuntu service deployment

Build from a reviewed checkout as the desktop user. Use a private working
directory and trusted Rust toolchain. The local package contains executable
code and administrator maintenance hooks. Review and authenticate only a
trusted build on the host that produced it. It is unsigned and unsuitable
for distribution. Never run Cargo, the scripts or the GUI as root.

## Non-installing checks

```sh
cargo build --workspace --locked
./scripts/check.sh
./scripts/check-services.sh
./scripts/check-headless.sh
```

The service check extracts all three modes, checks hooks, XML, Polkit,
permissions, binary identity and systemd units, then activates the session
agent on a private bus. It does not install, restart or remove host services.
The driver is a separate package. No service invokes a module loader.

## Administrator-approved operations

Run only the selected operation after authorization. The local package
manager owns all installed service files. Default installations are read-only.

| Operation | Command |
|---|---|
| Build only | `./scripts/services.sh build` |
| Install for discovery | `./scripts/services.sh install read-only` |
| Update and revoke panel changes | `./scripts/services.sh update read-only` |
| Install for one bounded test workflow | `./scripts/services.sh install test-panel` |
| Enroll after successful physical verification | `./scripts/services.sh update verified-panel` |
| Remove the services | `./scripts/services.sh remove` |

D-Bus activates services on demand. The agent runs under the desktop user,
the hardware service under systemd. The package never starts a GUI.
An update replaces the unit mode. Recheck identity after every kernel,
panel or firmware change. No settings are applied at boot. Removal preserves
private user preferences. Log out other active users before removal so no
other user agent survives the package transaction.

## Physical sequence

1. Verify `tuxdeck-cli discover` and `tuxdeck-cli session`. Inspect
   `systemctl --user status tuxdeck-agent` and, after `tuxdeck-cli brightness`,
   `systemctl status tuxdeck-daemon`. An inactive service before the first
   request is expected. Check `pkaction --action-id io.github.tuxdeck.set-panel-brightness`.
2. On the unlocked local Wayland seat, confirm both panel readings agree
   and remain stable. Postpone testing during automatic dimming. Record
   brightness, actual_brightness and max_brightness from intel_backlight.
3. In test-panel mode, invoke `target/debug/tuxdeck-cli test-panel`.
   Authenticate the TuxDeck action. Observe the brief increase and return.
   Compare both raw readings to the baseline. The test uses no percentage
   round-trip for restoration. Do not touch the hotkeys during the trial.
   If a crash leaves the display brighter, restore using desktop settings
   or brightness keys. Never overwrite an intervening change.
4. Before enrollment test denial, session lock, failure recovery, activation
   after restart and suspend/resume separately. Obtain approval for each
   disruptive test. A denied attempt must leave the baseline unchanged.
   Verify a pre-sleep request is refused after wake. Verify an idle reboot
   rechecks identity and never reapplies a cached value.
5. Only after physical acceptance install verified-panel mode. Check the
   Hardware slider and CLI separately. Use read-only mode to revoke access.
   If installation fails, inspect dpkg status, unit logs and the package
   version before an administrator-approved recovery. Do not replay writes.

The test remains available while the test package is installed. Each
invocation requires a fresh Polkit decision. A timeout is an unknown outcome.

## Installed test-mode trial on Ubuntu 26.04.1

On 2026-12-28 the local test-panel package installed via dpkg and Polkit.
The desktop user and system units activated through D-Bus. Both restarted
with new process IDs. An explicit stop of the agent followed by a session
query activated it again. The session agent reported hardware-service,
logind, portal, power-profiles and upower. The daemon continued to report
ordinary slider access disabled. dpkg verification reported no mismatches.

A separately authenticated TestPanel call changed requested and actual
raw readings from 5894 to 6470 and restored both to 5894, independently
sampled at 60 ms intervals. The CLI reported 31% after restoration. This
exercises the hardware transaction, not general enrollment. Verify visual
confirmation, denial, lifecycle behavior and package revocation separately.

## Enrolled panel trial

The owner confirmed the visible change and return. With approval, the
verified-panel package replaced the test-panel package through dpkg.
Both raw values remained 5894. GetPanel returned 31 percent and enabled.
The native GTK test checked that the Hardware slider was mapped, sensitive
and matched the service reading without clicking Apply. The optional
`TUXDECK_CHECK_ENROLLED_PANEL=1 ./scripts/check-wayland.sh` assertion
requires an unlocked session and a matching enrolled panel. The one-shot
test method is unavailable in this package mode. Explicit slider changes
still use per-request authorization. Negative and sleep tests are separate.

### Rounding regression

The initial attempt to test denial returned success. Both requested and
actual brightness changed from 5894 to 5952. The CLI displayed 31% both
times. This was not a successful denial test. The fix preserves values
when the requested percentage equals the rounded display and omits the
hardware write after successful authorization. Tests cover 5894/19200,
all representable raw steps of this panel and a private-bus write counter.
