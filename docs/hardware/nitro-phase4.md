# Nitro AN515-56 follow-up, 2026-12-28

## Interface selection

The prior NBFC experience is evidence that the fans can respond. The
[NBFC configuration set](https://github.com/nbfc-linux/nbfc-linux/tree/a9fe0dee5eb3eaabdc8290e37682e310ff6122f9/share/nbfc/configs)
does not establish an AN515-56 profile. The previously used AN515-57
configuration does not verify this EC layout or automatic recovery.
[Linuwu-Sense](https://github.com/0x7375646F/Linuwu-Sense/blob/4483b6c38b9bb963ac9ada9ca476578e0c63cc08/src/linuwu_sense.c)
has related model quirks. [Perfect Fan](https://github.com/Kaspral1/Acer-Nitro-Perfect-Fan/blob/238a0b4b030da00ed43679431be2ea0909ffcfcf/COMPATIBLE-MODELS.md)
lists this model but identifies another as fully tested.
[RGB reports](https://github.com/JafarAkhondali/acer-predator-turbo-and-rgb-keyboard-linux-module/blob/e97bb6354e4366c0d97121bedec19d536323108d/README.md)
include this model without establishing the board, keyboard and firmware match.

The [Linux acer-wmi driver](https://github.com/torvalds/linux/blob/v7.0/drivers/platform/x86/acer-wmi.c)
provides the sensor protocol reference. On Scala_TLM V1.10, BIOS V1.10
03/28/2024, EC 1.7, graphics 8086:9a49 and 10de:1f9d, the stock driver
exposed no RPM. Offline inspection of local ACPI tables found the following.

- SSDT12 maps GUID 7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56 to BH.
  WMBH method 5 dispatches to GGSI. The capability mask 0x0227 covers
  selectors 2 and 6. C1FR and G1FR are 16-bit fields in a SystemMemory
  region. This gives no proof of equivalent raw EC offsets.
- Method 0x15 returns global keyboard data with KBBP at byte 3. Exclude
  per-zone method 7 because it changes KBBA. No lighting writes.
- Methods 0x10 and 0x11 contain fan duty logic. Mode methods 0x0E and
  0x0F cross an opaque WSMI boundary. Their presence cannot prove
  ownership or safe recovery. Five ACPI fans lack _FST. ec_sys write
  support was enabled, a potential conflict. No raw EC access was used.
- Combined disassembly reported duplicate names and unresolved references.
  Only the tested sensor replies have runtime evidence. Raw tables were removed.

## Approved temporary test

The optional C adapter uses the kernel [WMI](https://docs.kernel.org/wmi/driver-development-guide.html)
and [hwmon](https://docs.kernel.org/hwmon/hwmon-kernel-api.html) APIs.
The Rust workspace needs no kernel headers. The adapter binds only on the
reference identity and rejects incomplete replies. It exposes read-only
attributes and has no module autoload alias.

On 7.0.0-56-generic, three consecutive samples each returned CPU 2040 RPM,
GPU 0 RPM and global keyboard level 100. The CLI independently read the same
values. Zero alone cannot distinguish a stopped fan from an invalid channel.
The keyboard value is a setting, with no visual confirmation of brightness.
The module was unloaded and absence verified. No installation or boot changes.

The system profile service advertised power-saver, balanced and performance.
Performance → Balanced → Performance passed with readback after each switch.
This exercises OS policy only. No turbo or fan command was sent.
UPower reported zero [keyboards](https://upower.freedesktop.org/docs/KbdBacklight.html)
and BAT1 lacked [charge threshold support](https://upower.freedesktop.org/docs/Device.html).
No verified USB power policy endpoint was identified.

Use the [physical acceptance procedure](an515-56.md) before further tests.
First compare both RPM channels with independent observations at idle and
under separate CPU and GPU loads. Require verified automatic recovery on
loss of control before attempting manual duty. Simulation percentages and
temperature cutoffs are synthetic and must never seed live calibration.

## Follow-up build and remaining verification

The [AN515-56 community utility](https://github.com/Phan-Trong-Hau/linux-nitrosense/blob/8d85958e9c54344821f8063b1bb50d23a20c5b06/fan.py)
provides model-specific evidence. Its fan commands also change a performance
setting. It treats unknown mode combinations as automatic. Neither behavior
is a reliable way to preserve settings or confirm recovery on this board.
No external utility was executed.

The updated adapter follows the [Linux 7.0 Acer driver](https://github.com/torvalds/linux/blob/v7.0/drivers/platform/x86/acer-wmi.c)
for separate behavior and duty queries. Method 15 takes a 32-bit fan bitmap.
Method 17 takes a 32-bit fan ID. Each must return eight bytes with zero status.
Unknown modes and out-of-range duty fail closed. Read-only pwm1_enable and
pwm2_enable follow hwmon numbering, with 2 automatic, 1 manual and 0 full
speed. pwm1 and pwm2 report the setting on a 0–255 scale. A setting is
neither a tachometer nor proof that a fan is spinning. The earlier test did
not exercise these four additional attributes.

Before any takeover, verify the [firmware interface metadata](https://docs.kernel.org/wmi/devices/wmi-bmof.html)
and sample both mode channels with the updated driver. Confirm the independent
fan responses, determine whether stored duty is meaningful in automatic mode,
and resolve the ec_sys conflict. A successful read does not establish the
write format, safety bounds or rollback. Do not run the community script to
perform these tests.

## Local firmware metadata and expanded read-only adapter

A later authenticated read provided SSDT12 and the Binary MOF on the same
PNP0C14:00 device as BH, AA and BE. The FOMB data decompressed to 95,174
bytes. Extracted strings name AcerGamingFunction and BatteryControl version
2.81. They include Get/SetGamingFanBehavior, Get/SetGamingFanSpeed,
Get/SetGamingFanTable, Get/SetGamingKBBacklight and battery health control.
These are method declarations. They do not prove implementation, rollback,
thermal safety or the installed keyboard type. No external code was run.

- BH method 5 reports mask 0x0227. The local GGSI cases for 1, 2, 6 and 10
  reference CTML, C1FR, G1FR and SKTC. Temperature readings of zero or
  over 125 °C are rejected. Compare the CPU channel to coretemp and the GPU
  channel to an independent driver reading before relying on either.
- BH method 17 selects CPUF or GPUF using 1 or 4. Method 16 writes these
  fields. Methods 14 and 15 delegate to WSMI. Neither a safe takeover
  sequence nor automatic rollback on loss of ownership is established.
- BH method 21 returns a global keyboard snapshot. Method 20 also mutates
  PSEE, effects, speed, direction, color and KLES. A brightness-only setter
  cannot safely be inferred from this read. Do not test zone selection by
  writing KBBA. Confirm the physical keyboard layout first.
- AA method 2 and BE method 20 also delegate to WSMI. The local tables
  return eight-byte buffers for these queries. The adapter uses only the
  fixed USB cutoff, keyboard timeout and battery status requests reviewed
  against Linuwu-Sense. It rejects unrecognized replies. AA shares a GUID
  with legacy acer-wmi operations. Check binding and rfkill before and after
  a temporary trial. Do not unbind the system driver or force a match.
- Each adapter revision requires a separate authorized temporary test.
  Stop on a mismatched driver, unexpected device, communication error or
  conflicting manager. Unload the temporary adapter and check its absence.
  No module autoload, EC access, firmware writes or fan takeover are part
  of the sensor test.

The first trial used an earlier binary. Keep the exact module build,
kernel and physical record
together. Never reuse a verified status across firmware changes.

## Physical follow-up on the expanded adapter, 2026-12-28

One temporary load on Ubuntu 26.04.1, kernel 7.0.0-56-generic, matched
the reference identity and bound the three previously unbound AA, BE and
BH objects. After sampling, the adapter was unloaded. The four rfkill
states remained enabled. No permanent driver installation or fan write.

| Reading | Result | Interpretation |
|---|---|---|
| CPU and GPU fan modes | Both automatic, pwm1_enable and pwm2_enable both 2 | Current reports only. No mode transitions tested |
| Duty | Both 128/255, about 50% | Stored setpoints. GPU RPM was zero, so duty cannot establish active speed |
| Tachometers | CPU 1570–1578 RPM and GPU 0 RPM | GPU needs a spinning sample, channel isolation and load checks |
| Temperature | CPU firmware 49–51 °C, coretemp 52–58 °C, GPU firmware and NVIDIA both 41 °C | Different CPU samples and sensors. NVIDIA reported 0% activity |
| Keyboard | Level 100. Timeout read failed | Unknown timeout remains unavailable. No fallback value |
| Charging | Charge limit reported off. USB cutoff reported 30% | No charging transition or shutdown USB measurement |

Firmware-auto readback is the baseline for further investigation. It does
not demonstrate that a change is safe or that automatic cooling can be
restored. The ec_sys write parameter remained enabled at the time of this
trial. No access to the raw controller was used.

## Controlled load trial, 2026-12-28

The owner identified a single-color red keyboard. No RGB effect support
is claimed for this machine. This does not identify other keyboards by DMI.

With explicit approval, ec_sys was unloaded at reference count zero. The
existing /etc/modprobe.d/ec_sys.conf still requests write_support=1 on a
future load. Check this conflict on every boot. No permanent change was made
to that configuration. The expanded adapter was loaded temporarily on AC.
All samples checked the AC connection and automatic mode on both channels.
The monitor checked coretemp, both WMI temperatures, both RPM inputs and
NVIDIA temperature. A missing input, mode change, conflict, loss of AC, CPU
reading of 80 °C or GPU reading of 72 °C ended the trial. These limits
apply to this experiment only.

| Phase | Observations |
|---|---|
| Idle | CPU around 1590 RPM, GPU 0 RPM, NVIDIA 44 °C |
| Single CPU worker, under ten seconds | CPU reached 2238 RPM and 79 °C firmware temperature. GPU channel stayed zero |
| NVIDIA OpenCL compute, limited to 26 seconds | Up to 97% utilization. GPU firmware and NVIDIA reached 57 °C. CPU fan reached 2678 RPM. GPU fan channel remained zero |
| Safety stop | CPU firmware reached 81 °C while coretemp was 76 °C. The supervisor stopped the GPU worker before its deadline. Adapter unloaded. Follow-up readings included coretemp 63 °C and NVIDIA 50 °C at 0% utilization |

The guard responded to the hotter CPU reading. Never substitute a cooler
sensor or extend the test to force fan spin. The second tachometer has no
verified nonzero sample. Zero may indicate firmware policy, an inactive
channel or a different physical layout. The CPU tachometer also rose under
GPU load. Do not infer independent actuator mapping. The timeout attribute
returned ENODATA, indicating no recognized timeout state. No test wrote fan
duty, mode, lighting, battery or USB settings. The workload supervisor is
not a production fan watchdog.

## Battery driver cross-check

The installed Ubuntu kernel has acer_wmi but no acer-wmi-battery module.
The [upstream battery driver](https://github.com/torvalds/linux/blob/47c288728a64eb14e1a8f739bcb6309dcb0173e7/drivers/platform/x86/acer-wmi-battery.c)
uses the same BE GUID, battery index, method 20 status query and health
feature bit. Its DMI health list includes AN515-44, AN515-57 and AN515-58,
but no AN515-56. It offers Standard and Long Life charge types, so Linux
threshold attributes alone would miss that interface. Do not force the
quirk, claim an 80% bound from a boolean or enable method 21 based only on
the status reply. Check the actual driver and charge type independently
when kernels change. A physical charge transition and restoration remain open.

## Installed sensor package

The owner approved installation of tuxdeck-nitro-sensors-7.0.0-56-generic
and a manual load for this boot. The installed root-owned module matched
the reviewed build. Both fan modes read automatic, CPU fan 2255 RPM,
GPU channel 0 RPM, temperatures 52 and 47 °C at the first sample. All four
rfkill states remained enabled. The module has no autoload alias. Kernel
taint flags OE reflect out-of-tree and unsigned code until reboot.
No Secure Boot changes were made. Do not load across a kernel mismatch.
After reboot, sensor rows may be unavailable until a separate authorized
load. Removal while monitoring should return unavailable status.

## Fan Monitor · 2026-12-31

The installed module for 7.0.0-56-generic matched the local reviewed
artifact byte for byte. After owner-approved loading for this boot,
tuxdeck_nitro exposed CPU and GPU labels. CPU reported 1764 and later
1935 RPM. GPU reported zero. Both mode files reported 2 (automatic).
Both mode and duty files are read-only. No load generator or fan write
was used. A zero report cannot confirm GPU rotation or channel identity.

The [community EC driver](https://github.com/OrnelasD-Rogers/acer-nitro-ec/blob/main/acer-nitro-ec.c)
includes AN515-56 in its product-name matching. This is insufficient for
Scala_TLM BIOS V1.10 EC 1.7. No verified per-fan minimum, crash watchdog
or automatic recovery contract was established. Do not load it alongside
the sensor adapter or import its registers into TuxDeck.

For further verification, observe the GPU channel during ordinary GPU use
and record whether a nonzero sample coincides with independently confirmed
fan activity. Before enabling any write, establish an exact firmware
contract, safe duty bounds, exclusive ownership and a fail-safe independent
of the GUI and daemon. Verify mode readback and firmware restoration on
fault, suspend and shutdown. Draft percentages and presets are never inputs
to a privileged service. Firmware auto does not claim CPU/GPU load tracking.

## GPU load and independent fan comparison · 2026-12-31

With owner approval on AC, a GTX 1650 OpenCL workload ran for about
55 seconds. Limits were 65 °C GPU and 80 °C CPU, with checks for lost AC,
mode changes, conflicts and unavailable sensors. NVIDIA utilization peaked
at 66%, GPU temperature at 53 °C and the hottest CPU reading at 74 °C.
The CPU fan went from 1562 to 2027 RPM. All 129 samples, including baseline
and follow-up, reported zero on the GPU tachometer. NVIDIA reported no
fan speed. A detected GPU does not establish a working second tachometer.

After the workload ended, the owner approved reading the two documented
tachometer pairs only. The stock ec_sys module was loaded directly with
writes disabled. The parameter was checked before access. The four bytes
from the [model-specific utility's fan status layout](https://github.com/Phan-Trong-Hau/linux-nitrosense/blob/main/fan.py)
decoded to 2013 and 0 RPM. WMI read 2027 and 0 immediately before the
comparison, then 2013 and 0 after it. The temporary module was unloaded.
No startup configuration changed. Both modes remained automatic. These
paths may share an underlying sensor. Agreement validates this sample's
decoding, not physical rotation, writable addresses or a safe takeover.

Next evidence needed is an independent observation of both fans rotating
and a corresponding nonzero second tachometer sample. Do not increase
thermal limits to force the condition. A supported firmware recovery path
and independent watchdog remain prerequisites for manual control.

## ACPI control path review · 2026-12-31

On Scala_TLM BIOS V1.10 EC 1.7, the running kernel exposes five ACPI
cooling devices with maximum state 1. All five reported state 0 while
the CPU tachometer was positive. The active ACPI zone exposed hot and
critical trip points only. With owner approval we inspected DSDT, SSDT12
and the matching SSDT14 offline. Temporary extracts were removed.

SSDT14 maps FAN0–FAN4 to FN00–FN04. Their power methods set CVF0–CVF4,
then FNCL copies flags to VFN0–VFN4. Its ECON branch is empty. This
does not establish a physical fan mapping or a proportional actuator.
Do not write cooling_device states to approximate speed percentages.
SSDT12 confirms that the gaming mode setter and getter hand off to WSMI.
The disassembly does not expose its recovery behavior. No firmware
method was invoked by the inspection. The prior audible NBFC response
does not establish independent control or automatic restoration.

The next missing evidence is a validated mode and recovery contract for
this board and firmware, including what happens on loss of ownership.
Separate fan control also needs independent channel feedback. Validate
these before hardware requests are made available. GSettings presets
are never applied on load, resume, or a future package upgrade.

## NBFC-Linux 0.4.0 comparison

The local package history records 0.4.0. The removal record identifies
AN515-57 as the selected profile. The original installed JSON is gone,
so this comparison uses the upstream release, not a claim that local
customizations were absent.

- [Model profile](https://github.com/nbfc-linux/nbfc-linux/blob/9b01f8b1594c287419c84cc3d6b60b17315c5d86/share/nbfc/configs/Acer%20Nitro%20AN515-57.json)
  specifies a three-second poll, two word-sized speed writes and byte-sized
  initialization and reset operations. It uses the same 0–100 range for
  feedback and commands. This laptop reports actual RPM at the corresponding
  feedback positions. A 1785 RPM reading cannot be compared directly with
  a 0–100 duty request.
- [Fan implementation](https://github.com/nbfc-linux/nbfc-linux/blob/9b01f8b1594c287419c84cc3d6b60b17315c5d86/src/fan.c)
  selects temperature thresholds in Auto. The
  [service loop](https://github.com/nbfc-linux/nbfc-linux/blob/9b01f8b1594c287419c84cc3d6b60b17315c5d86/src/service.c)
  can repeat initialization when feedback deviates from the target.
  Cleanup attempts reset writes, which do not demonstrate recovery after
  process loss or firmware rejection.
- The [ec_sys backend](https://github.com/nbfc-linux/nbfc-linux/blob/9b01f8b1594c287419c84cc3d6b60b17315c5d86/src/ec_sys_linux.c)
  uses little-endian two-byte transfers for word writes. The direct port
  backend also writes the next byte. The approved DSDT comparison found
  16-bit C1FR/G1FR readings but 8-bit CPUF/GPUF fields. CPUF is followed
  by unnamed space and GPUF by ALTO and HSAS bits. The profile's manual
  initialization byte also overlaps the numeric position of several PECM
  flags including RFEN, BTHE and BTCE.
- PECM is SystemMemory, not proof of identical raw EC addressing. The
  overlap is a reason to reject the cross-model profile, not evidence
  that NBFC damaged the machine. No write was performed. Temporary DSDT
  files were removed. Keep using separately typed firmware methods for
  investigation. A manual duty is reported only between two matching
  manual mode observations and is never converted to measured RPM.

## Fan command protocol · 0.1.23

The [Linux v7.0 Acer driver](https://kernel.googlesource.com/pub/scm/linux/kernel/git/torvalds/linux/+/refs/tags/v7.0/drivers/platform/x86/acer-wmi.c)
uses separate channel identifiers for behavior and speed. The Rust codec
in crates/hardware/src/acer/fan_protocol.rs encodes fixed-width requests
and checks the entire response length, firmware status, channel mode and
requested duty. It rejects a mode change across duty readback. Its wire
range is not a safe operating range. It does not choose the order of mode
and duty transitions or send requests to a device.

The local AN515-56 has no native writable acer hwmon channels. A model
match and successful getters cannot prove the setter sequence or recovery.
The [NBFC 0.4.0 server](https://github.com/nbfc-linux/nbfc-linux/blob/9b01f8b1594c287419c84cc3d6b60b17315c5d86/src/server.c)
persists targets and delegates control to the installed profile. Using
that socket would inherit the same incompatible write widths and would
not provide a firmware restoration deadline on process loss.

### 0.1.24 offline cooling work

The Rust fan session checks both channels and attempts automatic recovery on
partial failure or lost readback. Only a test controller implements the driver.
Run `cargo test --locked -p tuxdeck-hardware acer::fan` for the protocol and session.
The separate kernel guard builds with `./scripts/build-fan-guard.sh`.
Run `./scripts/test-fan-guard.sh` for simulated owner loss, sensor failure,
failed recovery, stale renewal, suspend refusal and deadline overrun.
This single-threaded harness cannot verify kernel scheduling or firmware.
The sensor module remains read-only. The guard is absent from the DEB.

### 0.1.25 native WMI transport

[Acer's AN515-56 downloads](https://www.acer.com/us-en/support/product-support/AN515-56/downloads)
include Nitro Sense 3.01.3056. Archive SHA-256
`f9185452fd6baf23ac33f417a35f98686e202e10f1bd1745908e5bfcab971622`.
Static inspection of `Plugs/Nitro AN515-56/HW_Support.ini` found CPU and GPU
enabled and System disabled under FanSupport. This establishes the intended
channel list only. The file gives no minimum duty, ordering or recovery contract.

The separate fan_wmi.o implements methods 14–17 using the
[upstream Linux protocol](https://github.com/torvalds/linux/blob/v7.0/drivers/platform/x86/acer-wmi.c).
The pair operation validates both targets before entry, checks each response
and reads the CPU setting again after changing the GPU. A failure invokes the
guard's recovery path. This object has no device registration or userspace
endpoint. It must remain separate until identity, exclusive ownership,
thermal checks, lifecycle handling and safe reset are established.
No Windows installation or NBFC dependency is required. Physical validation
remains outstanding. A firmware setting alone cannot prove fan rotation.

## Keyboard lighting on the reference unit · 0.1.29

This record supersedes the earlier visual classification as single red.
The owner recalls multiple colors. The built-in keyboard identifies as
PNP0303, DMI has an all-zero SKU, Linux lists no keyboard LED, and UPower
enumerated zero keyboard backlights. [Acer's AN515-56 package](https://www.acer.com/us-en/support/product-support/AN515-56/downloads)
lists four red defaults and PerKey=0. Those defaults cannot identify
the keyboard fitted at manufacture or a later replacement.

The approved DSDT and SSDT12 inspection confirmed four separate named
RGB triplets. BH method 6 uses zone bits 1, 2, 4 and 8. Method 7 also
writes the selector, so the diagnostic used ACPI field evaluation instead.
The global method 20 turns on PSEE and sets the effect, speed, brightness,
direction, color and KLES. Method 21 reports a stored level only. The
private table copies were deleted.

- Initial PSEE 0, selector 0, intensity 100, all colors and effects zero.
- The authorized zone-1 blue check matched the RGB registers but had no
  visible effect. The original triplet was restored. Selector stayed at 1.
- The authorized static test requested blue, green, red and yellow.
  All four triplets and PSEE 1 matched. The original zero values were
  replayed with PSEE still on. The owner saw red and then darkness.
  The original lighting **was not restored** despite matching stored bytes.
  No clear-PSEE operation was established. Future tests must never use
  zero color replay as recovery for a previously firmware-controlled keyboard.
- The temporary modules were unloaded and the original sensor reloaded.
  A further request to restore visible red was deferred by the owner.
  No visible four-color result, dimming, animation or timeout has been
  verified. Do not enable effect writes or infer either variant from DMI.

The Keyboard Backlit page reads on entry and refresh. A single editable
UPower keyboard can use the existing checked brightness transaction.
The layout reader looks for an explicit red keyboard LED or four RGB
keyboard LEDs under one internal platform parent. Otherwise the user
chooses a preview layout. The saved choice is neither enrollment nor
hardware detection. Effects are local drawings, using the terminology
from the [community lighting utility](https://github.com/JafarAkhondali/acer-predator-turbo-and-rgb-keyboard-linux-module/blob/e97bb6354e4366c0d97121bedec19d536323108d/facer_rgb.py).
The keys are illustrative. No key capture or firmware animation loop runs.

### Recovery boundary

The usual desktop and sensor packages cannot restore the lights alone.
The separate `make keyboard-recovery` target builds an alternate module
and a service DEB for this reference host's existing verified intel_backlight
enrollment. It does not install, load or write anything. Use only with
explicit host approval. The original module must be unloaded before
temporarily loading its replacement. Load the replacement before starting
the matching service. No autoload or boot changes. Keep the installed
sensor module on disk for rollback.

Only the exact observed software-enabled dark state offers Restore red
at 100%. It sets all zones and the global static color to red, retaining
the existing software flag, selector and KLES. It does not restore the
original firmware-controlled mode. Check visible light separately. If
the check fails, stop and record the observed result. Unloading the
alternate module and reloading the original sensor restores monitoring,
not the visible colors. Reinstall the previous service configuration
to remove the recovery endpoint. Do not guess EC flags or write raw bytes.

## 2026-12-31 · AN515-56 RGB follow-up

On Scala_TLM V1.10, BIOS V1.10, EC 1.7, kernel 7.0.0-56-generic,
a temporary TuxDeck driver used Acer WMI method 20. The owner saw purple
breathing followed by rainbow wave. Firmware readback matched both requests.
Wave was left active and the original read-only sensor was reloaded. This
supersedes the earlier dark baseline. The historical commands used
[facer_rgb.py](https://github.com/JafarAkhondali/acer-predator-turbo-and-rgb-keyboard-linux-module/blob/6eafee25668cf2ffb8a79fd376a638e9ca4dc6db/facer_rgb.py).
TuxDeck implements the requests directly.

| Effect | Speed | Brightness | Direction field | RGB field |
| --- | --- | --- | --- | --- |
| Purple breathing | 4 | 100% | 1 | FF00FF |
| Rainbow wave | 5 | 100% | 1 | 32FF32 |

The RGB build requires software lighting already active, selector 1, KLES 0
and a recognized current effect. It never replays settings on boot or resume.
If the firmware resets these fields, controls disappear. Refresh to read
current state. If rollback fails, stop applying changes and inspect the
controller before further use. Unloading the module does not undo lighting.
The single-red variant, individual zone colors, custom parameters, other
animations and persistence across power transitions remain unverified.

## Installed path verified on 0.1.31

The original desktop-only upgrade left a read-only module and a panel-only
service. After the approved temporary RGB module swap and service upgrade,
the installed CLI changed wave to breathing and back to wave via Hardware1.
Both commands succeeded without an authentication dialog. Independent sysfs
readback matched each effect and all twelve saved zone bytes stayed zero.
Refreshing the already running 0.1.30 window exposed both preset buttons,
with wave marked active and breathing enabled. No desktop write was issued.
The on-disk desktop was upgraded to 0.1.31. The module is temporary.

## Desktop and animation verification, 0.1.32 development

Invoking Rainbow wave via the installed GTK button changed the stored
setting from breathing to wave. A temporary module then applied five
bounded requests for five seconds each, checking all 19 fields before and
after each interval. Teal breathing at 35%, neon, blue shifting, green
zoom and slower reversed wave all matched stored values. The owner saw
the previous rainbow throughout. A matching register snapshot therefore
cannot certify the visible result. The module restored wave, was removed,
and the original RGB driver and service resumed. Keep these additional
settings preview-only pending an individually observed transition.

## 2027-01-01 · Longer animation check

A temporary restricted driver started its sequence three seconds after
probe using the running controller's compare-and-write path. Each step
lasted 15 seconds. Independent readings during the intervals showed
0204640132ff32 (Neon), 04046401001eff (blue Shifting), 0504640100ff00
(green Zoom) and finally 0305640132ff32 (restored Wave). All twelve
zone bytes remained zero. The previous driver was reloaded and the
system service was restarted. These observations establish stored state
only. Visual confirmation is a separate requirement.

### Individual holds

After the timed run the owner reported two transitions without being
able to identify both. The next restricted module held one effect at a
time, with a 120-second Wave fallback. The owner confirmed that Neon
cycled the colors together at 0204640132ff32.

The owner then confirmed moving blue Shifting (04046401001eff) and
animated green Zoom (0504640100ff00). The static hold returned
00006400000000ff000000ff000000ffffffff but the previous animation
continued. The temporary driver restored Wave, cleared the four test
colors, verified the original 19 bytes and was unloaded. Static remains
preview-only. Production code accepts only the five observed profiles
and never changes the twelve stored static bytes.

The installed 0.1.34 desktop buttons and CLI were each exercised for
Neon, Shifting and Zoom. All three returned the expected settings after
both sets of actions. Wave was restored before the next check.

### Purple breathing speed and brightness

With FF00FF purple and speed 4 the owner saw no difference between 100%
and 35% despite readback confirming both. At 100% the owner confirmed
speed 8 was noticeably faster than speed 2. Restored Wave and the 0.1.34
driver before deployment. 0.1.35 permits speeds 2, 4 and 8 exclusively
for purple breathing at full brightness. No interpolation or brightness
control is enabled for the Acer RGB path.

On the installed 0.1.35 desktop and service, both GTK speed buttons
and both CLI speed requests returned the correct values (2 and 8).
Wave at speed 5 was restored with the twelve static bytes still zero.
The RGB module is loaded for this boot only.

## 0.1.36 · Color and idle behavior

The reference machine returned 0x00001e6400000000 for selector 0x88401
on WMAA. Byte 5 is 30 and byte 4 is 100. Byte 2 lacks the previously
expected flag. The [acerctl firmware notes](https://github.com/FnnDK/acerctl/blob/main/docs/firmware-wmi.md)
document similar replies even on hardware lacking the corresponding
control. Leave the timeout unknown until the exact setter, readback and
physical idle behavior have been checked. No timeout write was attempted.

The temporary driver's cyan request returned 0104640100ffff. Its watchdog
restored 0305640132ff32 with all twelve static bytes unchanged. Do not
classify the visible color from this snapshot alone.
