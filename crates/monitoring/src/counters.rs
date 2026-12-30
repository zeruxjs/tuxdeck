//! Monotonic deltas are valid only for the same device and sampling interval.
use super::{Frame, read};
use std::{collections::BTreeMap, path::Path, time::Duration};

#[derive(Debug, Default)]
pub(super) struct Counters {
    cpu: BTreeMap<String, [u64; 8]>,
    disk: BTreeMap<String, [u64; 2]>,
    net: BTreeMap<String, [u64; 2]>,
}

fn cpu(line: &str) -> Option<(String, [u64; 8])> {
    let mut fields = line.split_whitespace();
    let key = fields.next()?;
    let suffix = key.strip_prefix("cpu")?;
    if !suffix.is_empty() {
        suffix.parse::<u32>().ok()?;
    }
    let mut ticks = [0; 8];
    // Guest and guest_nice are already included in user and nice.
    for tick in &mut ticks {
        *tick = fields.next()?.parse().ok()?;
    }
    Some((key.into(), ticks))
}
fn utilization(now: &[u64; 8], old: &[u64; 8]) -> Option<f64> {
    let mut total = 0u64;
    let mut idle = 0;
    for (i, (&a, &b)) in now.iter().zip(old).enumerate() {
        let delta = a.checked_sub(b)?;
        total = total.checked_add(delta)?;
        if i == 3 || i == 4 {
            idle += delta;
        }
    }
    (total != 0).then(|| 100. * (total - idle) as f64 / total as f64)
}
fn pair(line: &str, a: usize, b: usize) -> Option<[u64; 2]> {
    let mut fields = line.split_whitespace();
    Some([
        fields.nth(a)?.parse().ok()?,
        fields.nth(b - a - 1)?.parse().ok()?,
    ])
}
fn rate(now: [u64; 2], old: [u64; 2], elapsed: Duration, scale: f64) -> Option<[f64; 2]> {
    if elapsed.is_zero() || elapsed > Duration::from_secs(30) {
        return None;
    }
    let factor = scale / elapsed.as_secs_f64();
    Some([
        now[0].checked_sub(old[0])? as f64 * factor,
        now[1].checked_sub(old[1])? as f64 * factor,
    ])
}

impl Counters {
    pub(super) fn collect() -> Self {
        let mut result = Self::default();
        if let Some(stat) = read("/proc/stat") {
            result.cpu = stat.lines().map_while(cpu).take(257).collect();
        }
        if let Some(stats) = read("/proc/diskstats") {
            for line in stats.lines().take(2048) {
                let Some(dev) = line.split_whitespace().nth(2) else {
                    continue;
                };
                // Whole physical devices only. Skip partitions, loop and stacked devices.
                if Path::new("/sys/block").join(dev).join("device").exists()
                    && let Some(n) = pair(line, 5, 9)
                {
                    result.disk.insert(dev.into(), n);
                }
            }
        }
        if let Some(net) = read("/proc/net/dev") {
            for line in net.lines().skip(2).take(512) {
                if let Some((name, data)) = line.rsplit_once(':')
                    && name.trim() != "lo"
                    && let Some(n) = pair(data, 0, 8)
                {
                    result.net.insert(name.trim().into(), n);
                }
            }
        }
        result
    }
    pub(super) fn render(&self, old: &Self, elapsed: Duration, out: &mut Frame) {
        if self.cpu.is_empty() {
            out.note("CPU", "Counters unavailable");
        }
        for (key, current) in &self.cpu {
            let load = old.cpu.get(key).and_then(|prev| utilization(current, prev));
            let title = if key == "cpu" {
                "CPU".into()
            } else {
                format!("CPU {}", &key[3..])
            };
            let freq = if key != "cpu" {
                read(format!(
                    "/sys/devices/system/cpu/{key}/cpufreq/scaling_cur_freq"
                ))
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(|n| format!(" · {} MHz", n / 1000))
                .unwrap_or_default()
            } else {
                String::new()
            };
            out.metric("Processor", &title, load, "%", freq);
        }
        for (group, entries, previous, scale, labels) in [
            ("Storage", &self.disk, &old.disk, 512., ["Read", "Write"]),
            ("Network", &self.net, &old.net, 1., ["Receive", "Send"]),
        ] {
            if entries.is_empty() {
                out.note(group, "No readable counters");
            }
            for (key, current) in entries {
                let values = previous
                    .get(key)
                    .and_then(|prev| rate(*current, *prev, elapsed, scale));
                // Avoid dozens of idle container bridges but keep physical links visible.
                if group == "Network"
                    && !Path::new("/sys/class/net")
                        .join(key)
                        .join("device")
                        .exists()
                    && (values.is_none() || values == Some([0., 0.]))
                {
                    continue;
                }
                for (i, label) in labels.iter().enumerate() {
                    out.metric(
                        group,
                        &format!("{key} · {label}"),
                        values.map(|v| v[i] / 1024.),
                        "KiB/s",
                        String::new(),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guest_idle_and_reset() {
        let a = cpu("cpu 10 0 0 20 0 0 0 0 5 0");
        let b = cpu("cpu 20 0 0 40 10 0 0 0 10 0");
        assert_eq!(
            a.zip(b).and_then(|((_, a), (_, b))| utilization(&b, &a)),
            Some(25.)
        );
        assert_eq!(utilization(&[0; 8], &[1; 8]), None);
        assert_eq!(utilization(&[1; 8], &[1; 8]), None);
        assert!(cpu("cpu0 1 bad").is_none());
    }
    #[test]
    fn disk_hotplug_requires_a_new_baseline() {
        let mut start = Counters::default();
        start.disk.insert("old".into(), [1, 2]);
        let mut next = Counters::default();
        next.disk.insert("new".into(), [100, 200]);
        let mut frame = Frame::default();
        next.render(&start, Duration::from_secs(1), &mut frame);
        assert!(frame.rows.iter().all(|row| row.value.is_none()));
        let mut later = Counters::default();
        later.disk.insert("new".into(), [104, 208]);
        let mut frame = Frame::default();
        later.render(&next, Duration::from_secs(2), &mut frame);
        assert_eq!(
            frame
                .rows
                .iter()
                .filter_map(|row| row.value)
                .collect::<Vec<_>>(),
            vec![1., 2.]
        );
    }

    #[test]
    fn rates_and_discontinuities() {
        assert_eq!(pair("8 0 sda 1 2 3 4 5 6 7 8", 5, 9), Some([3, 7]));
        assert_eq!(
            rate([3, 7], [1, 3], Duration::from_secs(2), 512.),
            Some([512., 1024.])
        );
        assert_eq!(rate([3, 7], [4, 3], Duration::from_secs(1), 1.), None);
        assert_eq!(rate([3, 7], [1, 3], Duration::ZERO, 1.), None);
    }
}

/// Aggregate CPU only. Background sampling never scans tasks, devices or networks.
#[derive(Default)]
pub struct Aggregate(Option<[u64; 8]>);
impl Aggregate {
    pub fn summary(&mut self) -> String {
        let next = read("/proc/stat").and_then(|s| cpu(s.lines().next()?).map(|(_, v)| v));
        let usage = next
            .zip(self.0)
            .and_then(|(now, old)| utilization(&now, &old));
        self.0 = next;
        let cpu = usage.map_or_else(|| "—".to_owned(), |v| format!("{v:.0}%"));
        let mut frame = Frame::default();
        frame.memory(&read("/proc/meminfo").unwrap_or_default());
        let memory = frame
            .rows
            .first()
            .map_or("Unavailable", |r| r.text.as_str());
        format!("CPU {cpu}   ·   Memory {memory}")
    }
}
