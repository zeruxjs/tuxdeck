# Hardware compatibility

Only Acer Nitro 5 AN515-56, Scala_TLM V1.10, BIOS V1.10, EC 1.7 on
Ubuntu 26.04.1 with 7.0.0-56-generic has physical evidence here.
See the [baseline](an515-56.md) and [temporary trial](nitro-phase4.md).
No other variant is certified. Firmware reports and successful simulations
are separate from verified controls.

| Feature | Evidence | Recovery or outstanding gate |
|---|---|---|
| Identity and battery health | DMI and PCI observed. BAT1 reports 2288000 / 3000000 µAh, about 76.3% | Read-only estimate |
| CPU temperature | coretemp package input observed | Graph stops when hidden |
| CPU and GPU RPM | CPU 1587–2678 RPM during load trial, GPU 0 RPM even at 97% utilization | GPU rotation and independent mapping unverified |
| WMI temperatures, mode and duty | Both automatic, stored 50%. GPU 41 °C matched NVIDIA, CPU 49–51 °C | GPU reached 57 °C. Stopped when CPU firmware reached 81 °C |
| Automatic, maximum, manual and curves | Mode SMI semantics and independent failover remain open. ec_sys unloaded for this boot only | Keep firmware in charge. No live fan command permitted |
| Keyboard level, power, RGB | Owner confirmed red only. Global 100 on both trials. No UPower keyboard. Setter changes multiple fields including effect and RGB | RGB inapplicable on this unit. Verify brightness and state preservation |
| Timeout and USB cutoff | Timeout failed. USB reported 30% | Need verified replies, timed observation and external USB meter during shutdown |
| Charge limit | BAT1 exposes no generic threshold. BE reported off | Need charge behavior on AC and restored baseline |
| Panel | Raw i915 eDP, 19200 steps. Installed test verified 5894 → 6470 → 5894 | Probe restores the raw baseline. Authenticated, visually confirmed, enrolled and GTK slider checked. Lifecycle tests pending |
| System power profile | Performance to Balanced and back with service readback | Prior value restored. AC and resume behavior open |
| CPU and GPU power | intel_pstate and NVIDIA present. No verified independent OEM power limits | No vendor overclock, turbo or direct power-limit changes |

For inaccessible features, no reliable write path has yet been verified.
This is not a claim that the hardware lacks the feature.
