//! A visible monitor owns one sampling loop. No timer runs on other pages.
use super::*;
use gtk::{gio, glib};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Duration};
use tuxdeck_core::monitoring::{Frame, History, Sampler};

const GROUPS: [&str; 11] = [
    "Overview",
    "Processor",
    "Memory",
    "Storage",
    "Network",
    "Graphics",
    "Sensors",
    "Power",
    "Processes",
    "System services",
    "System",
];

struct Series {
    position: usize,
    history: History,
    text: String,
    percent: bool,
}

fn graph(series: Rc<RefCell<Series>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_height(56)
        .hexpand(true)
        .build();
    area.set_draw_func(move |area, ctx, width, height| {
        let s = series.borrow();
        let color = area.color();
        let rgb = |alpha| {
            ctx.set_source_rgba(
                color.red().into(),
                color.green().into(),
                color.blue().into(),
                alpha,
            )
        };
        let w = f64::from(width);
        let h = f64::from(height) - 6.;
        rgb(0.12);
        ctx.set_line_width(1.);
        for ratio in [0., 0.5, 1.] {
            ctx.move_to(0., 3. + ratio * h);
            ctx.line_to(w, 3. + ratio * h);
        }
        let _ = ctx.stroke();
        let max = if s.percent {
            100.
        } else {
            s.history.points().flatten().fold(1., f64::max)
        };
        let min = s.history.points().flatten().fold(0., f64::min);
        let mut pen = false;
        let points = s.history.points();
        let step = w / (History::LIMIT - 1) as f64;
        let offset = History::LIMIT - points.len();
        ctx.set_line_width(2.);
        rgb(0.92);
        for (i, value) in points.enumerate() {
            let Some(v) = value else {
                pen = false;
                continue;
            };
            let x = (offset + i) as f64 * step;
            let y = 3. + h * (1. - ((v - min) / (max - min)).clamp(0., 1.));
            if !pen {
                ctx.move_to(x, y);
                pen = true;
            }
            ctx.line_to(x, y);
        }
        let _ = ctx.stroke();
    });
    area
}

type Key = (&'static str, String);
#[derive(Default)]
struct Dashboard {
    series: BTreeMap<Key, Rc<RefCell<Series>>>,
    visible: Vec<(Key, gtk::Label, gtk::DrawingArea)>,
}

impl Dashboard {
    fn update(&mut self, frame: Frame) {
        let mut previous = std::mem::take(&mut self.series);
        for (position, row) in frame.rows.into_iter().enumerate() {
            let key = (row.group, row.title);
            let series = previous.remove(&key).unwrap_or_else(|| {
                Rc::new(RefCell::new(Series {
                    position,
                    history: History::default(),
                    text: String::new(),
                    percent: row.percent,
                }))
            });
            {
                let mut value = series.borrow_mut();
                value.position = position;
                value.history.append(row.value);
                value.text = row.text;
            }
            self.series.insert(key, series);
        }
    }
    fn show(&mut self, body: &gtk::Box, group: &str) {
        let mut selected: Vec<_> = self
            .series
            .keys()
            .filter(|(category, title)| {
                if group == "Overview" {
                    matches!(
                        title.as_str(),
                        "CPU" | "Memory" | "Swap" | "Uptime" | "AC adapter"
                    ) || (*category == "Power" && title.ends_with("Charge"))
                } else {
                    *category == group
                }
            })
            .cloned()
            .collect();
        // Keep the top memory consumers in descending order as reported.
        if matches!(group, "Processes" | "System services") {
            selected.sort_by_key(|key| self.series.get(key).map(|s| s.borrow().position));
        }
        if selected.is_empty() || !self.visible.iter().map(|(k, _, _)| k).eq(selected.iter()) {
            while let Some(child) = body.first_child() {
                body.remove(&child);
            }
            self.visible.clear();
            if selected.is_empty() {
                body.append(&gtk::Label::new(Some(
                    "No readings available in this category.",
                )));
            }
            for key in selected {
                let Some(series) = self.series.get(&key) else {
                    continue;
                };
                let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
                card.add_css_class("card");
                let inner = gtk::Box::new(gtk::Orientation::Vertical, 4);
                for margin in ["margin-start", "margin-end", "margin-top", "margin-bottom"] {
                    inner.set_property(margin, 14i32);
                }
                let title = gtk::Label::builder()
                    .label(&key.1)
                    .xalign(0.)
                    .wrap(true)
                    .css_classes(["heading"])
                    .build();
                let value = gtk::Label::builder().xalign(0.).wrap(true).build();
                let area = graph(series.clone());
                inner.append(&title);
                inner.append(&value);
                inner.append(&area);
                card.append(&inner);
                body.append(&card);
                self.visible.push((key, value, area));
            }
        }
        for (key, label, area) in &self.visible {
            if let Some(series) = self.series.get(key) {
                let s = series.borrow();
                if label.text().as_str() != s.text {
                    label.set_label(&s.text);
                }
                let draw = s.history.points().flatten().count() >= 2;
                area.set_visible(draw);
                if draw {
                    let (min, max) = s
                        .history
                        .points()
                        .flatten()
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), v| {
                            (min.min(v), max.max(v))
                        });
                    area.set_tooltip_text(Some(&format!("Minimum {min:.1} · Maximum {max:.1}")));
                }
                if draw {
                    area.queue_draw();
                }
            }
        }
    }
}

pub(super) fn install(stack: &gtk::Stack) {
    let body = page(stack, "Monitor");
    let picker = gtk::DropDown::from_strings(&GROUPS);
    picker.set_tooltip_text(Some("Select monitoring category"));
    let status = gtk::Label::builder()
        .xalign(0.)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();
    let cards = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.append(&picker);
    body.append(&status);
    body.append(&cards);
    let dashboard = Rc::new(RefCell::new(Dashboard::default()));
    let view = dashboard.clone();
    let container = cards.clone();
    picker.connect_selected_notify(move |picker| {
        view.borrow_mut()
            .show(&container, GROUPS[picker.selected() as usize]);
    });
    let task = Rc::new(RefCell::new(None::<glib::JoinHandle<()>>));
    let running = task.clone();
    let weak = picker.downgrade();
    let reset = dashboard.clone();
    let clear = cards.clone();
    body.connect_map(move |_| {
        let Some(picker) = weak.upgrade() else { return };
        status.set_label("Reading system counters…");
        let dashboard = dashboard.clone();
        let status = status.clone();
        let cards = cards.clone();
        let handle = glib::spawn_future_local(async move {
            // Use UPower only to wake the reader. Sysfs remains the data source.
            // Coalesce signal bursts and keep working without a system bus.
            let wake = Rc::new(RefCell::new(gio::Cancellable::new()));
            let pending = wake.clone();
            let _subscription = glib::future_with_timeout(
                Duration::from_millis(500),
                gio::bus_get_future(gio::BusType::System),
            )
            .await
            .ok()
            .and_then(Result::ok)
            .map(|bus| {
                bus.subscribe_to_signal(
                    Some("org.freedesktop.UPower"),
                    Some("org.freedesktop.DBus.Properties"),
                    Some("PropertiesChanged"),
                    None,
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |_| pending.borrow().cancel(),
                )
            });
            let mut sampler = Sampler::default();
            loop {
                let Ok((next, frame)) = gtk::gio::spawn_blocking(move || {
                    let frame = sampler.sample();
                    (sampler, frame)
                })
                .await
                else {
                    status.set_label("Monitoring stopped. Reopen Monitor to retry.");
                    break;
                };
                sampler = next;
                let seconds = if frame.on_battery { 4 } else { 2 };
                status.set_label(&format!(
                    "Every ~{seconds} s · Last 60 samples · Tasks every 10–12 s"
                ));
                {
                    let mut view = dashboard.borrow_mut();
                    view.update(frame);
                    view.show(&cards, GROUPS[picker.selected() as usize]);
                }
                glib::timeout_future(Duration::from_secs(1)).await;
                let changed = wake.borrow().future();
                let _ = glib::future_with_timeout(Duration::from_secs(seconds - 1), changed).await;
                wake.replace(gio::Cancellable::new());
            }
        });
        running.replace(Some(handle));
    });
    body.connect_unmap(move |_| {
        if let Some(handle) = task.take() {
            handle.abort();
        }
        *reset.borrow_mut() = Dashboard::default();
        while let Some(child) = clear.first_child() {
            clear.remove(&child);
        }
    });
}

/// Only an expanded, mapped chart polls the four adapter channels and coretemp.
pub(super) fn cooling(body: &gtk::Box) {
    let charts = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let section = gtk::Expander::builder()
        .label("Live cooling graphs")
        .child(&charts)
        .build();
    body.append(&section);
    let task = Rc::new(RefCell::new(None::<glib::JoinHandle<()>>));
    let active = task.clone();
    charts.connect_map(move |charts| {
        let weak = charts.downgrade();
        let handle = glib::spawn_future_local(async move {
            let mut view = Dashboard::default();
            loop {
                let Ok(frame) = gio::spawn_blocking(tuxdeck_core::monitoring::cooling_frame).await
                else {
                    break;
                };
                {
                    let Some(container) = weak.upgrade() else {
                        break;
                    };
                    view.update(frame);
                    view.show(&container, "Sensors");
                }
                glib::timeout_future(Duration::from_secs(3)).await;
            }
        });
        active.replace(Some(handle));
    });
    charts.connect_unmap(move |charts| {
        if let Some(handle) = task.take() {
            handle.abort();
        }
        while let Some(child) = charts.first_child() {
            charts.remove(&child);
        }
    });
}
