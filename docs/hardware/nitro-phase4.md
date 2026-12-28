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
