//! A visual preview only. It never submits animation frames to firmware.
use super::*;
use std::{cell::Cell, f64::consts::TAU, rc::Rc};

const KEYS: [&str; 6] = [
    "Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Ins Del N / * −",
    "` 1 2 3 4 5 6 7 8 9 0 - = Back 7 8 9 +",
    "Tab Q W E R T Y U I O P [ ] \\ 4 5 6",
    "Caps A S D F G H J K L : ' Enter 1 2 3",
    "Shift Z X C V B N M , . / Shift ↑ 0 . Ent",
    "Ctrl Fn Win Alt Space Alt Ctrl ← ↓ →",
];

fn color(s: &gio::Settings, key: &str) -> [f64; 3] {
    let Ok(value) = gtk::gdk::RGBA::parse(s.string(key)) else {
        return [0.; 3];
    };
    [
        value.red().into(),
        value.green().into(),
        value.blue().into(),
    ]
}

fn spectrum(h: f64) -> [f64; 3] {
    [0., 2., 1.].map(|offset| {
        ((h * 3. + offset).rem_euclid(3.) - 1.5)
            .abs()
            .mul_add(2., -1.)
            .clamp(0., 1.)
    })
}

fn draw(ctx: &gtk::cairo::Context, w: i32, h: i32, s: &gio::Settings, phase: f64) {
    let unit = (f64::from(w) / 19.).min(f64::from(h) / 6.);
    if unit < 2. {
        return;
    }
    ctx.translate(
        (f64::from(w) - unit * 19.) / 2.,
        (f64::from(h) - unit * 6.) / 2.,
    );
    let intensity = f64::from(s.int("lighting-level")) / 100.;
    let effect = s.uint("lighting-effect");
    let accent = color(s, "lighting-accent");
    let zones = [1, 2, 3, 4].map(|n| {
        if s.boolean(&format!("lighting-zone-{n}-on")) {
            color(s, &format!("lighting-zone-{n}"))
        } else {
            [0.; 3]
        }
    });
    let dir = if s.uint("lighting-direction") == 0 {
        1.
    } else {
        -1.
    };
    ctx.select_font_face(
        "Sans",
        gtk::cairo::FontSlant::Normal,
        gtk::cairo::FontWeight::Bold,
    );
    for (row, line) in KEYS.iter().enumerate() {
        let mut left = 0.;
        for key in line.split_whitespace() {
            let span = match key {
                "Space" => 5.5,
                "Back" | "Caps" | "Enter" => 2.,
                "Tab" | "Shift" => 1.5,
                "0" if row == 4 => 2.,
                "Alt" | "Ctrl" => 1.25,
                _ => 1.,
            };
            let pos = left + span * 0.5;
            let zone = if pos < 5. {
                0
            } else if pos < 10. {
                1
            } else if pos < 15. {
                2
            } else {
                3
            };
            let x = pos / 19.;
            let pulse = |t: f64| 0.12 + 0.88 * (0.5 + 0.5 * (TAU * t).cos());
            let (rgb, k) = match effect {
                1 => (accent, pulse(phase)),
                2 => (spectrum(phase), 1.),
                3 => (spectrum(x * dir - phase), 1.),
                4 => (accent, pulse(x * dir - phase).powi(2)),
                5 => (accent, pulse((x - 0.5).abs() * 2. * dir - phase).powi(2)),
                _ => (zones[zone], 1.),
            };
            let [r, g, b] = rgb.map(|channel| channel * intensity * k);
            let l = left * unit + unit * 0.06;
            let top = row as f64 * unit + unit * 0.06;
            let width = unit * (span - 0.12);
            let height = unit * 0.88;
            let radius = unit * 0.12;
            ctx.new_sub_path();
            for (n, (xx, yy)) in [
                (l + width - radius, top + radius),
                (l + width - radius, top + height - radius),
                (l + radius, top + height - radius),
                (l + radius, top + radius),
            ]
            .into_iter()
            .enumerate()
            {
                ctx.arc(
                    xx,
                    yy,
                    radius,
                    (n as f64 - 1.) * TAU / 4.,
                    n as f64 * TAU / 4.,
                );
            }
            ctx.close_path();
            ctx.set_source_rgb(0.07 + r * 0.24, 0.07 + g * 0.24, 0.08 + b * 0.24);
            let _ = ctx.fill_preserve();
            ctx.set_line_width((unit * 0.047).max(0.7));
            ctx.set_source_rgb(0.18 + r * 0.82, 0.18 + g * 0.82, 0.18 + b * 0.82);
            let _ = ctx.stroke();
            if unit >= 15. {
                ctx.set_font_size((unit * 0.32).min(15.));
                if let Ok(ext) = ctx.text_extents(key) {
                    ctx.move_to(
                        l + (width - ext.width()) / 2. - ext.x_bearing(),
                        top + (height - ext.height()) / 2. - ext.y_bearing(),
                    );
                    ctx.set_source_rgb(0.62 + 0.38 * r, 0.62 + 0.38 * g, 0.62 + 0.38 * b);
                    let _ = ctx.show_text(key);
                }
            }
            left += span;
        }
    }
}

pub(super) fn attach(panel: &gtk::Box, prefs: &gio::Settings) {
    let area = gtk::DrawingArea::builder()
        .content_height(110)
        .hexpand(true)
        .build();
    area.update_property(&[gtk::accessible::Property::Label(tr(
        "Keyboard lighting preview",
    ))]);
    let frame = gtk::AspectFrame::builder()
        .ratio(19. / 6.)
        .obey_child(false)
        .child(&area)
        .build();
    panel.append(&frame);
    let phase = Rc::new(Cell::new(0.));
    let current = phase.clone();
    let s = prefs.clone();
    area.set_draw_func(move |_, ctx, w, h| draw(ctx, w, h, &s, current.get()));
    let active = Rc::new(Cell::new(false));
    let settings = prefs.downgrade();
    let refresh = Rc::new(move |area: &gtk::DrawingArea| {
        let Some(settings) = settings.upgrade() else {
            return;
        };
        area.queue_draw();
        if !area.is_mapped()
            || settings.uint("lighting-effect") == 0
            || !area.settings().is_gtk_enable_animations()
            || active.replace(true)
        {
            return;
        }
        let phase = phase.clone();
        let active = active.clone();
        let prefs = settings.clone();
        let last = Cell::new(0);
        area.add_tick_callback(move |area, clock| {
            if prefs.uint("lighting-effect") == 0 || !area.settings().is_gtk_enable_animations() {
                active.set(false);
                return glib::ControlFlow::Break;
            }
            let now = clock.frame_time();
            let dt = now - last.get();
            if dt >= 40_000 {
                last.set(now);
                phase.set(
                    (phase.get()
                        + dt.min(100_000) as f64 * (1. + f64::from(prefs.int("lighting-speed")))
                            / 9_000_000.)
                        % 1.,
                );
                area.queue_draw();
            }
            glib::ControlFlow::Continue
        });
    });
    let f = refresh.clone();
    area.connect_map(move |area| f(area));
    let weak = area.downgrade();
    let f = refresh.clone();
    prefs.connect_changed(None, move |_, key| {
        if key.starts_with("lighting-")
            && let Some(area) = weak.upgrade()
        {
            f(&area)
        }
    });
    let weak = area.downgrade();
    let id = area
        .settings()
        .connect_gtk_enable_animations_notify(move |_| {
            if let Some(area) = weak.upgrade() {
                refresh(&area)
            }
        });
    let id = Cell::new(Some(id));
    area.connect_destroy(move |widget| {
        if let Some(id) = id.take() {
            widget.settings().disconnect(id)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hue_cycles_through_distinct_primary_colors() {
        assert_eq!(spectrum(0.), [1., 0., 0.]);
        assert_eq!(spectrum(1. / 3.), [0., 1., 0.]);
        assert_eq!(spectrum(2. / 3.), [0., 0., 1.]);
        assert_eq!(spectrum(1.), spectrum(0.));
    }
}
