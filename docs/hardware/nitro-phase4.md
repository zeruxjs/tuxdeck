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
