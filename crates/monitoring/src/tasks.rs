//! Bounded, slow-cadence process and cgroup summaries. Never collect argv.
use super::{Frame, Reading, read};
use std::fs;

fn name(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(64).collect()
}
pub(super) fn collect() -> Vec<Reading> {
    let mut frame = Frame::default();
    for (group, dir, limit) in [
        ("Processes", "/proc", 8192),
        ("System services", "/sys/fs/cgroup/system.slice", 2048),
    ] {
        let Ok(entries) = fs::read_dir(dir) else {
            frame.note(group, "Unavailable");
            continue;
        };
        let mut rows = Vec::new();
        let mut count = 0;
        let mut capped = false;
        for entry in entries.flatten() {
            let id = entry.file_name();
            let Some(id) = id.to_str() else { continue };
            let process = group == "Processes";
            if !(if process {
                id.parse::<u32>().is_ok()
            } else {
                id.ends_with(".service")
            }) {
                continue;
            }
            if count == limit {
                capped = true;
                break;
            }
            count += 1;
            let path = entry.path();
            if process {
                let Some(status) = read(path.join("status")) else {
                    continue;
                };
                let Some(label) = status
                    .lines()
                    .next()
                    .and_then(|line| line.strip_prefix("Name:"))
                else {
                    continue;
                };
                if let Some(kib) = status.lines().find_map(|l| {
                    l.strip_prefix("VmRSS:")?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                }) {
                    rows.push((kib, format!("{} · PID {id}", name(label.trim()))));
                }
            } else if let Some(bytes) =
                read(path.join("memory.current")).and_then(|s| s.trim().parse::<u64>().ok())
            {
                rows.push((bytes / 1024, name(id)));
            }
        }
        let measure = if group == "Processes" {
            "RSS"
        } else {
            "cgroup memory"
        };
        frame.push(
            group,
            "Visible entries",
            format!(
                "{count}{} · {} with readable {measure}",
                if capped { "+" } else { "" },
                rows.len()
            ),
            None,
            false,
        );
        rows.sort_unstable_by(|a, b| b.cmp(a));
        for (kib, label) in rows.into_iter().take(8) {
            frame.push(
                group,
                &label,
                format!("{:.1} MiB · {measure}", kib as f64 / 1024.),
                None,
                false,
            );
        }
    }
    frame.rows
}
