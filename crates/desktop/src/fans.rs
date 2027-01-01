//! Profile-scoped monitoring. Only display live firmware data.
use super::*;
use gtk::glib;
use std::{cell::Cell, f64::consts::TAU, rc::Rc, time::Duration};
use tuxdeck_platform::fans::{Mode, Monitor, Reading};

pub(super) const TITLE: &str = "Fan Control";

pub(super) fn install(button: &gtk::Button, page: &gtk::Box) {
    button.set_visible(false);
    let button = button.downgrade();
    let page = page.downgrade();
    glib::spawn_future_local(async move {
        let Ok(Some(monitor)) = relm4::spawn_blocking(Monitor::discover).await else {
            return;
        };
        if let Some((button, page)) = button.upgrade().zip(page.upgrade()) {
            render(&page, monitor);
            button.set_visible(true);
        }
    });
}

struct Dial {
    area: gtk::DrawingArea,
    rpm: gtk::Label,
    detail: gtk::Label,
    peak: Cell<u16>,
    peak_label: gtk::Label,
    speed: Rc<Cell<u16>>,
    phase: Rc<Cell<f64>>,
    ticking: Rc<Cell<bool>>,
}

impl Dial {
    fn new(parent: &gtk::Box, title: &str) -> Self {
        let panel = card(parent, title);
        panel.set_hexpand(true);
        let area = gtk::DrawingArea::builder()
            .content_height(142)
            .css_classes(["fan-rotor"])
            .build();
        let phase = Rc::new(Cell::new(0.0));
        let angle = phase.clone();
        let speed = Rc::new(Cell::new(0));
        let current = speed.clone();
        area.set_draw_func(move |widget, ctx, w, h| {
            let c = widget.color();
            let ink = |alpha| {
                ctx.set_source_rgba(c.red().into(), c.green().into(), c.blue().into(), alpha)
            };
            ctx.translate(f64::from(w) / 2., f64::from(h) / 2.);
            let r = f64::from(w.min(h)) * 0.47;
            if r < 1. {
                return;
            }
            ctx.scale(r, r);
            ctx.set_line_width(0.028);
            ink(0.22);
            ctx.arc(0., 0., 0.98, 0., TAU);
            let _ = ctx.stroke();
            ctx.rotate(angle.get());
            ink(if current.get() == 0 { 0.34 } else { 0.9 });
            for _ in 0..9 {
                ctx.move_to(0.17, -0.05);
                ctx.curve_to(0.42, -0.25, 0.67, -0.28, 0.84, -0.13);
                ctx.curve_to(0.96, 0.03, 0.79, 0.19, 0.61, 0.11);
                ctx.curve_to(0.43, 0.03, 0.31, 0.02, 0.17, 0.06);
                ctx.close_path();
                let _ = ctx.fill();
                ctx.rotate(TAU / 9.);
            }
            ctx.arc(0., 0., 0.15, 0., TAU);
            let _ = ctx.fill();
        });
        let rpm = plain_label("— RPM", "headline");
        let detail = plain_label("", "copy");
        rpm.set_xalign(0.5);
        detail.set_xalign(0.5);
        panel.append(&area);
        panel.append(&rpm);
        panel.append(&detail);
        let peak_label = plain_label("", "value");
        peak_label.set_xalign(0.5);
        panel.append(&peak_label);
        Self {
            area,
            rpm,
            detail,
            peak: Cell::new(0),
            peak_label,
            speed,
            phase,
            ticking: Default::default(),
        }
    }

    fn show(&self, reading: Reading) {
        let rpm = reading.rpm.unwrap_or_default();
        let peak = self.peak.get().max(rpm);
        self.peak.set(peak);
        self.peak_label.set_label(&if peak > 0 {
            format!("{}  {peak} RPM", tr("Peak"))
        } else {
            tr("No positive reading yet").to_owned()
        });
        self.rpm.set_label(
            &reading
                .rpm
                .filter(|n| *n > 0)
                .map_or_else(|| "— RPM".into(), |n| format!("{n} RPM")),
        );
        let mode = tr(match reading.mode {
            Some(Mode::Firmware) => "Firmware auto",
            Some(Mode::Manual) => "Manual",
            Some(Mode::Maximum) => "Maximum",
            None => "Mode unknown",
        });
        let mut text = reading
            .temperature
            .map_or_else(|| mode.to_owned(), |t| format!("{t} °C  ·  {mode}"));
        if let Some(target) = reading.manual_target {
            text.push_str(&format!("\n{} · {target}%", tr("Manual target")));
        }
        if reading.rpm == Some(0) {
            text.push('\n');
            text.push_str(tr("Sensor reports zero · Rotation unknown"));
        }
        if reading.rpm.is_none() {
            text.push('\n');
            text.push_str(tr("RPM unavailable"));
        }
        self.detail.set_label(&text);
        self.speed.set(rpm);
        self.area.queue_draw();
        if rpm == 0
            || !self.area.settings().is_gtk_enable_animations()
            || self.ticking.replace(true)
        {
            return;
        }
        let speed = self.speed.clone();
        let phase = self.phase.clone();
        let ticking = self.ticking.clone();
        let last = Cell::new(0i64);
        self.area.add_tick_callback(move |area, clock| {
            if speed.get() == 0 || !area.settings().is_gtk_enable_animations() {
                ticking.set(false);
                return glib::ControlFlow::Break;
            }
            let time = clock.frame_time();
            let delta = time - last.get();
            if delta >= 32_000 {
                last.set(time);
                // Slow the display by 100x so individual blades remain legible.
                let turns = f64::from(speed.get()) * (delta.min(100_000) as f64) / 6_000_000_000.;
                phase.set((phase.get() + turns * TAU) % TAU);
                area.queue_draw();
            }
            glib::ControlFlow::Continue
        });
    }
}

fn render(page: &gtk::Box, monitor: Monitor) {
    let body = column(14, "sheet");
    let pair = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    pair.set_homogeneous(true);
    body.append(&pair);
    let dials = Rc::new([Dial::new(&pair, "CPU fan"), Dial::new(&pair, "GPU fan")]);
    let gpu = plain_label(
        &format!("{} · {}", tr("Detected GPU"), monitor.gpu_name()),
        "section",
    );
    body.append(&gpu);
    let status = plain_label(tr("Reading fan sensors…"), "copy");
    body.append(&status);
    if monitor.conflict() {
        body.append(&label("Another cooling tool or raw controller access was detected. Do not run multiple fan controllers.","copy"));
    }
    let mut rows = vec![pair];
    let live = fan_settings(&body, &mut rows);
    let panel = card(&body, "Monitoring");
    panel.append(&label(
        "Peaks track each fan while this page is open. Animation is slowed 100×.",
        "copy",
    ));
    let reset = gtk::Button::with_label(tr("Reset peaks"));
    reset.add_css_class("action-deck");
    reset.set_halign(gtk::Align::Start);
    let gauges = dials.clone();
    reset.connect_clicked(move |_| {
        for dial in gauges.iter() {
            dial.peak.set(0);
            dial.peak_label.set_label(tr("Waiting for next sample…"));
        }
    });
    panel.append(&reset);
    sheet(page, &body, &rows.iter().collect::<Vec<_>>());
    let generation = Rc::new(Cell::new(0u64));
    let token = generation.clone();
    let clear = dials.clone();
    page.connect_unmap(move |_| {
        token.set(token.get().wrapping_add(1));
        for dial in clear.iter() {
            dial.peak.set(0);
            dial.show(Reading::default());
        }
    });
    page.connect_map(move |_| {
        let epoch = generation.get();
        let token = generation.clone();
        let status = status.clone();
        let live = live.clone();
        let dials = dials.clone();
        glib::spawn_future_local(async move {
            while token.get() == epoch {
                let sample = relm4::spawn_blocking(move || monitor.sample())
                    .await
                    .ok()
                    .flatten();
                if token.get() != epoch {
                    return;
                }
                status.set_label(tr(sample_message(sample)));
                live.set_label(tr(mode_message(sample)));
                for (dial, value) in dials.iter().zip(sample.unwrap_or_default()) {
                    dial.show(value);
                }
                let seconds = if sample.is_some() { 2 } else { 8 };
                glib::timeout_future(Duration::from_secs(seconds)).await;
            }
        });
    });
}

fn sample_message(sample: Option<[Reading; 2]>) -> &'static str {
    match sample {
        None => "Nitro sensors unavailable. The read-only driver must be loaded for this kernel.",
        Some(values) if values.iter().any(|v| v.rpm.is_none()) => {
            "Some fan readings are unavailable. Missing values are never treated as zero."
        }
        Some([_, gpu]) if gpu.rpm == Some(0) => {
            "The GPU is detected. Its fan sensor reports zero, which cannot confirm whether the blades are moving."
        }
        Some(_) => "Acer firmware reports both fan channels. GPU fan mapping remains unverified.",
    }
}

fn mode_message(sample: Option<[Reading; 2]>) -> &'static str {
    match sample.map(|v| v.map(|r| r.mode)) {
        Some([Some(Mode::Firmware), Some(Mode::Firmware)]) => {
            "Live · Both fans are in firmware auto mode"
        }
        Some([Some(_), Some(_)]) => "Live · At least one fan is outside automatic mode",
        _ => "Live · Fan modes unavailable",
    }
}

fn fan_settings(body: &gtk::Box, rows: &mut Vec<gtk::Box>) -> gtk::Label {
    let panel = card(body, "Fan speed");
    let live = plain_label(tr("Reading fan sensors…"), "value");
    panel.append(&live);
    panel.append(&label("Preview only. Changes are saved automatically on this device. The sensor driver cannot change fan speeds.","copy"));
    let Some(settings) = tuxdeck_clipboard::settings().filter(|s| {
        s.settings_schema()
            .is_some_and(|v| v.has_key("fan-draft-layout"))
    }) else {
        panel.append(&label(
            "Install the current desktop package to change fan preferences.",
            "copy",
        ));
        return live;
    };
    let layout = language::dropdown(&["Both", "Separate"]);
    layout.add_css_class("choice");
    settings
        .bind("fan-draft-layout", &layout, "selected")
        .build();
    rows.push(background::setting(
        &panel,
        "Control",
        "Choose a shared preference or one per fan.",
        &layout,
    ));
    for (key, title) in [
        ("both", "Both fans"),
        ("cpu", "CPU fan"),
        ("gpu", "GPU fan"),
    ] {
        let group = column(8, "fan-group");
        panel.append(&group);
        settings
            .bind("fan-draft-layout", &group, "visible")
            .get_only()
            .mapping(move |v, _| Some(((v.get::<u32>()? == 0) == (key == "both")).to_value()))
            .build();
        let mode = language::dropdown(&["Auto", "Low", "Medium", "Fast", "Custom"]);
        mode.add_css_class("choice");
        let id = format!("fan-draft-{key}");
        settings.bind(&id, &mode, "selected").build();
        rows.push(background::setting(
            &group,
            title,
            "Auto leaves cooling decisions to the firmware.",
            &mode,
        ));
        let slider = gtk::Scale::with_range(gtk::Orientation::Horizontal, 1., 100., 1.);
        slider.set_draw_value(true);
        slider.set_format_value_func(|_, v| format!("{v:.0}%"));
        slider.update_property(&[gtk::accessible::Property::Label(tr(title))]);
        settings
            .bind(&format!("{id}-percent"), &slider.adjustment(), "value")
            .build();
        settings
            .bind(&id, &slider, "visible")
            .get_only()
            .mapping(|v, _| Some((v.get::<u32>()? == 4).to_value()))
            .build();
        group.append(&slider);
    }
    live
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_requires_two_live_mode_readings() {
        let auto = Reading {
            mode: Some(Mode::Firmware),
            ..Reading::default()
        };
        assert_eq!(
            mode_message(Some([auto, Reading::default()])),
            mode_message(None)
        );
        assert_ne!(mode_message(Some([auto, auto])), mode_message(None));
        let manual = Reading {
            mode: Some(Mode::Manual),
            ..auto
        };
        assert_ne!(
            mode_message(Some([auto, manual])),
            mode_message(Some([auto, auto]))
        );
    }
}
