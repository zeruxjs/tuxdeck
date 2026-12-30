//! Unprivileged, on-demand Linux monitoring. Call sample on a worker thread.
mod counters;
pub use counters::Aggregate;
mod devices;
pub use devices::cooling_frame;
mod tasks;
use counters::Counters;
use std::{
    collections::VecDeque,
    fs::File,
    io::Read,
    path::Path,
    time::{Duration, Instant},
};

fn read(path: impl AsRef<Path>) -> Option<String> {
    let mut data = String::new();
    File::open(path)
        .ok()?
        .take(262145)
        .read_to_string(&mut data)
        .ok()?;
    (data.len() <= 262144).then_some(data)
}

/// One series or text row, shared by the desktop and CLI.
#[derive(Debug, Clone)]
pub struct Reading {
    pub group: &'static str,
    pub title: String,
    pub text: String,
    pub value: Option<f64>,
    pub percent: bool,
}
#[derive(Debug, Default)]
pub struct Frame {
    pub rows: Vec<Reading>,
    pub on_battery: bool,
}
impl Frame {
    fn push(
        &mut self,
        group: &'static str,
        title: &str,
        text: String,
        value: Option<f64>,
        percent: bool,
    ) {
        if self.rows.len() < 1024 {
            self.rows.push(Reading {
                group,
                title: title.into(),
                text,
                value,
                percent,
            });
        }
    }
    fn note(&mut self, title: &str, text: &str) {
        self.push("System", title, text.into(), None, false);
    }
    fn metric(
        &mut self,
        group: &'static str,
        title: &str,
        value: Option<f64>,
        unit: &str,
        extra: String,
    ) {
        let text = match value {
            Some(v) => format!("{v:.1} {unit}{extra}"),
            None if matches!(group, "Processor" | "Storage" | "Network") => {
                format!("Waiting for two valid samples{extra}")
            }
            None => format!("Unavailable{extra}"),
        };
        self.push(group, title, text, value, unit == "%");
    }
    fn memory(&mut self, info: &str) {
        let field = |key: &str| {
            info.lines().find_map(|l| {
                l.strip_prefix(key)?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
        };
        for (name, total, free) in [
            ("Memory", "MemTotal:", "MemAvailable:"),
            ("Swap", "SwapTotal:", "SwapFree:"),
        ] {
            match field(total).zip(field(free)) {
                Some((0, 0)) if name == "Swap" => self.note(name, "No swap configured"),
                Some((total, free)) if total > 0 && free <= total => {
                    let used = total - free;
                    self.metric(
                        "Memory",
                        name,
                        Some(100. * used as f64 / total as f64),
                        "%",
                        format!(" · {} / {} MiB", used / 1024, total / 1024),
                    );
                }
                _ => self.note(name, "Unavailable"),
            }
        }
    }
}

/// Own one session per observer. Drop it on hide to discard stale baselines.
#[derive(Default)]
pub struct Sampler {
    previous: Option<(Instant, Counters)>,
    tasks: Vec<Reading>,
    last_tasks: Option<Instant>,
}
impl Sampler {
    pub fn sample(&mut self) -> Frame {
        let mut frame = Frame::default();
        let now = Instant::now();
        let next = Counters::collect();
        let (at, prev) = self
            .previous
            .take()
            .unwrap_or_else(|| (now, Counters::default()));
        let elapsed = now.duration_since(at);
        if elapsed > Duration::from_secs(30) {
            next.render(&Counters::default(), elapsed, &mut frame)
        } else {
            next.render(&prev, elapsed, &mut frame)
        }
        self.previous = Some((now, next));
        frame.memory(&read("/proc/meminfo").unwrap_or_default());
        if let Some(secs) =
            read("/proc/uptime").and_then(|s| s.split('.').next()?.parse::<u64>().ok())
        {
            frame.note(
                "Uptime",
                &format!(
                    "{}d {}h {}m",
                    secs / 86400,
                    secs / 3600 % 24,
                    secs / 60 % 60
                ),
            );
        } else {
            frame.note("Uptime", "Unavailable");
        }
        devices::collect(&mut frame);
        if self
            .last_tasks
            .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(10))
        {
            self.tasks = tasks::collect();
            self.last_tasks = Some(now);
        }
        frame.rows.extend_from_slice(&self.tasks);
        frame
    }
}

/// Graph gaps stay empty when a source disappears or a counter resets.
#[derive(Default)]
pub struct History(VecDeque<Option<f64>>);
impl History {
    pub const LIMIT: usize = 60;
    pub fn append(&mut self, value: Option<f64>) {
        if self.0.len() == Self::LIMIT {
            self.0.pop_front();
        }
        self.0.push_back(value);
    }
    pub fn points(&self) -> impl ExactSizeIterator<Item = Option<f64>> + '_ {
        self.0.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_history() {
        let mut h = History::default();
        for i in 0..100 {
            h.append(Some(i as f64));
        }
        h.append(None);
        assert_eq!(h.points().len(), 60);
        assert_eq!(h.points().next(), Some(Some(41.)));
        assert_eq!(h.points().last(), Some(None));
    }
    #[test]
    fn available_memory_and_disabled_swap() {
        let mut f = Frame::default();
        f.memory("MemTotal: 4096 kB\nMemAvailable: 1024 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB");
        assert_eq!(f.rows[0].value, Some(75.));
        assert_eq!(f.rows[1].value, None);
    }
}
