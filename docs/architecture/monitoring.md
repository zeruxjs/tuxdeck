# Phase 2 monitoring

Desktop and CLI use core's re-export of tuxdeck-monitoring. The sampler owns
the previous counters, a task cache and timestamps. tuxdeck-power reads
Linux power supplies. Neither library depends on GTK or a daemon. No new
third-party packages, shell commands, writes, persistent history or telemetry.

## Scheduling

Mapping Monitor creates a session. One GIO worker returns its sampler with
each frame. UI changes run on GLib. The next read starts after about two
seconds, four when discharging. UPower PropertiesChanged signals can wake
the reader early with a one-second minimum delay. No signal payload is
trusted. A missing system bus leaves timed sampling intact. Tasks refresh
after at least ten seconds. Unmapping aborts the future, drops subscriptions
and clears graphs. A dispatched read can finish without publishing a result.

Each series retains at most 60 samples. The horizontal axis counts samples,
not fixed time. Percentages use a 0–100 scale. Other plots scale to the
observed range including zero. Hover for extrema. Missing counter pairs
produce gaps. Only the selected group has widgets. Frames cap ordinary rows
at 1024 plus task summaries. Truncation is possible on very large hosts.

## Sources and limits

- [procfs](https://docs.kernel.org/filesystems/proc.html) supplies the first
  eight CPU tick counters. Subtract idle and iowait, exclude duplicate guest
  fields. CPU frequency comes from scaling_cur_freq where available. Use
  MemTotal minus MemAvailable and SwapTotal minus SwapFree. Uptime is elapsed
  boot time including suspend.
- [Block statistics](https://docs.kernel.org/admin-guide/iostats.html) use
  whole devices with a sysfs device link and 512-byte sector deltas.
  [Network counters](https://docs.kernel.org/networking/statistics.html)
  are per interface, excluding loopback and idle virtual interfaces. Never
  sum overlapping links. Rates use monotonic elapsed time. Counter decreases,
  newly seen names and gaps over 30 seconds require fresh baselines.
- [hwmon](https://docs.kernel.org/hwmon/sysfs-interface.html) supplies
  millidegree temperature inputs and RPM. DRM device attributes
  gpu_busy_percent and mem_info_vram_used/total are optional. Skip suspended
  cards. No vendor commands or privileged performance counters.
- [Power supply class](https://docs.kernel.org/power/power_supply_class.html)
  reports charge, AC state, status and full/design capacity health using
  matched energy or charge units. Battery power is absolute power_now or
  current times voltage. This is battery flow, not wall consumption.
- Show up to eight largest readable processes by RSS and eight direct
  system.slice service cgroups by memory.current. Scan up to 8192 PIDs and
  2048 services. This is a memory ranking, not systemd lifecycle status.
  No argv, environment or clipboard data. Process names can be sensitive.
- Filesystem capacity, SMART diagnostics and user-defined dashboard layouts
  remain future work. The Phase 2 storage view covers throughput.
