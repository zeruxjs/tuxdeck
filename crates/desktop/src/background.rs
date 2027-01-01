//! User session controls and background resource status.
use super::*;
use gtk::{gio, glib};
use tuxdeck_clipboard::{BUS, PATH};

pub(super) fn setting(
    parent: &gtk::Box,
    title: &str,
    help: &str,
    control: &impl IsA<gtk::Widget>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.add_css_class("preference");
    let text = column(4, "setting-copy");
    text.set_hexpand(true);
    text.append(&label(title, "section"));
    text.append(&label(help, "copy"));
    row.append(&text);
    control.set_valign(gtk::Align::Center);
    control
        .as_ref()
        .update_property(&[gtk::accessible::Property::Label(tr(title))]);
    row.append(control);
    parent.append(&row);
    row
}
pub(super) fn switch(
    group: &gtk::Box,
    settings: &gio::Settings,
    key: &str,
    title: &str,
    hint: &str,
) -> gtk::Box {
    let toggle = gtk::Switch::new();
    toggle.set_halign(gtk::Align::Start);
    settings.bind(key, &toggle, "active").build();
    setting(group, title, hint, &toggle)
}
fn group(body: &gtk::Box) -> gtk::Box {
    let group = column(0, "settings-list");
    body.append(&group);
    group
}
pub(super) fn preferences(body: &gtk::Box) -> Option<gio::Settings> {
    let settings = tuxdeck_clipboard::settings();
    if settings.is_none() {
        body.append(&label("Install the current TuxDeck desktop package to load background settings, then reopen TuxDeck.","copy"));
    }
    settings
}

async fn summary() -> Option<String> {
    let bus = gio::bus_get_future(gio::BusType::Session).await.ok()?;
    let value = bus
        .call_future(
            Some(BUS),
            PATH,
            BUS,
            "Summary",
            None,
            None,
            gio::DBusCallFlags::NONE,
            2500,
        )
        .await
        .ok()?;
    value.get::<(String,)>().map(|v| v.0)
}

pub(super) fn dashboard(parent: &gtk::Box) {
    let body = column(14, "sheet");
    let Some(settings) = preferences(&body) else {
        parent.append(&scroll(&body));
        return;
    };
    let options = group(&body);
    let row = switch(
        &options,
        &settings,
        "monitor",
        "Resource monitoring",
        "Sample CPU and memory every five seconds. Only the latest sample is kept.",
    );
    let status = label("Loading…", "value");
    card(&body, "System resources").append(&status);
    let session = card(&body, "Desktop session");
    let description = label("", "copy");
    session.append(&description);
    sheet(parent, &body, &[&row]);
    let generation = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let refresh = move |prefs: &gio::Settings| {
        let service = prefs.boolean("background");
        let enabled = prefs.boolean("monitor");
        description.set_label(tr(if service {
            "Background Process is on. Monitoring can continue after Quit. GNOME history can also continue."
        } else {
            "Background Process is off. Monitoring and clipboard history stop when TuxDeck quits."
        }));
        let epoch = generation.get().wrapping_add(1);
        generation.set(epoch);
        let token = generation.clone();
        let status = status.clone();
        glib::spawn_future_local(async move {
            if service {
                // A freshly activated worker must observe the persisted opt-in.
                let _ = relm4::spawn_blocking(gio::Settings::sync).await;
            }
            let mut sampler = tuxdeck_monitoring::Aggregate::default();
            while token.get() == epoch {
                let text = if !service && !enabled {
                    "Resource monitoring is off".to_owned()
                } else if service {
                    summary().await.unwrap_or_else(|| {
                        "Background service unavailable. Reopen TuxDeck or sign in again."
                            .to_owned()
                    })
                } else {
                    let Ok((next, value)) = relm4::spawn_blocking(move || {
                        let value = sampler.summary();
                        (sampler, value)
                    })
                    .await
                    else {
                        break;
                    };
                    sampler = next;
                    value
                };
                if token.get() != epoch {
                    break;
                }
                status.set_label(&text);
                if !enabled {
                    break;
                }
                glib::timeout_future_seconds(5).await;
            }
        });
    };
    refresh(&settings);
    settings.connect_changed(None, move |s, key| {
        if matches!(key, "monitor" | "background") {
            refresh(s);
        }
    });
}

pub(super) fn clipboard(parent: &gtk::Box) -> Option<std::rc::Rc<history::Panel>> {
    let body = column(14, "sheet");
    let Some(settings) = preferences(&body) else {
        parent.append(&scroll(&body));
        return None;
    };
    let top = group(&body);
    let first = switch(
        &top,
        &settings,
        "history-enabled",
        "Enable clipboard history",
        "GNOME integration captures across apps, including after Quit with Background Process on. Otherwise capture requires focus or desktop permission. Turning this off clears history, including pins.",
    );
    let privacy = group(&body);
    let mut rows = vec![first];
    rows.push(switch(
        &privacy,
        &settings,
        "private-mode",
        "Private mode",
        "Pause capture and hide history. Saved entries still expire.",
    ));
    let panel = history::install(&body, &settings);
    let options = group(&body);
    rows.push(switch(
        &options,
        &settings,
        "hide-previews",
        "Hide text previews",
        "Show entry numbers and sizes instead of text in history.",
    ));
    rows.push(switch(
        &options,
        &settings,
        "images",
        "Include PNG images",
        "Up to eight images, 1 MiB each. Text is preferred when both are available.",
    ));
    rows.push(switch(
        &options,
        &settings,
        "show-clipboard-icon",
        "Show Clipboard Icon",
        "Keep a separate clipboard menu on the panel.",
    ));
    rows.push(switch(&options,&settings,"tray-previews","Tray text previews",
        "Allow previews over the fallback tray bus. Native GNOME history shows text locally. Hide text previews and private mode take priority."));
    let bounds = group(&body);
    for (key, title, help, lo, hi) in [
        (
            "limit",
            "History size",
            "Maximum entries, including pins.",
            5.,
            100.,
        ),
        (
            "minutes",
            "Keep for",
            "Minutes before removal. Pins also expire.",
            1.,
            1440.,
        ),
        (
            "size-kib",
            "Text size limit",
            "Skip larger copies. Size in KiB.",
            1.,
            64.,
        ),
    ] {
        let input = gtk::SpinButton::with_range(lo, hi, 1.);
        settings.bind(key, &input, "value").build();
        rows.push(setting(&bounds, title, help, &input));
    }
    for child in [privacy, bounds, options] {
        settings
            .bind("history-enabled", &child, "sensitive")
            .get_only()
            .build();
    }
    let refs = rows.iter().collect::<Vec<_>>();
    sheet(parent, &body, &refs);
    Some(panel)
}

/// Dismissal is deliberately local to this application instance.
pub(super) fn notice(layout: &gtk::Box, shell: bool) {
    let Some(settings) = tuxdeck_clipboard::settings() else {
        return;
    };
    let banner = column(6, "background-notice");
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let title = if shell {
        "Desktop integration required"
    } else {
        "Background Process is off"
    };
    let heading = label(title, "bar-title");
    if !shell {
        heading.set_lines(2);
    }
    if !shell {
        heading.set_ellipsize(gtk::pango::EllipsizeMode::End);
    }
    heading.set_tooltip_text(Some(tr(title)));
    heading.set_hexpand(true);
    row.append(&heading);
    let dismiss = gtk::Button::builder()
        .icon_name("window-close-symbolic")
        .tooltip_text(tr("Dismiss until next start"))
        .css_classes(["route"])
        .build();

    let more = gtk::ToggleButton::builder()
        .icon_name("pan-down-symbolic")
        .tooltip_text(tr("Show affected features"))
        .css_classes(["route"])
        .build();
    row.append(&more);
    let enable = gtk::Button::builder()
        .label(tr("Enable"))
        .tooltip_text(if shell {
            tr("Enable Desktop Integration")
        } else {
            tr("Enable Background Process")
        })
        .css_classes(["action-deck"])
        .build();
    if !shell {
        row.append(&enable);
    }
    row.append(&dismiss);
    banner.append(&row);
    if shell {
        enable.set_halign(gtk::Align::Start);
        banner.append(&enable);
    }
    let details = label("", "copy");
    let expanded = column(6, "notice-details");
    let instructions = label(
        "You can keep working. To finish sooner, save your work, open the top-right system menu, choose Power → Log Out, then sign back in to your Linux account.",
        "copy",
    );
    instructions.set_visible(false);
    if shell {
        expanded.append(&instructions);
    }
    expanded.append(&details);
    let reveal = gtk::Revealer::builder().child(&expanded).build();
    banner.append(&reveal);
    more.connect_toggled(move |b| {
        reveal.set_reveal_child(b.is_active());
        b.set_icon_name(if b.is_active() {
            "pan-up-symbolic"
        } else {
            "pan-down-symbolic"
        });
        b.set_tooltip_text(Some(if b.is_active() {
            tr("Hide affected features")
        } else {
            tr("Show affected features")
        }));
    });
    let closed = std::rc::Rc::new(std::cell::Cell::new(false));
    let hidden = closed.clone();
    let viewport = scroll(&banner);
    viewport.set_vexpand(false);
    viewport.set_propagate_natural_height(true);
    viewport.set_max_content_height(if shell { 220 } else { 136 });
    layout.append(&viewport);
    let weak = viewport.downgrade();
    dismiss.connect_clicked(move |_| {
        hidden.set(true);
        if let Some(view) = weak.upgrade() {
            view.set_visible(false);
        }
    });
    if shell {
        integration::bind(layout, &settings, &heading, &enable, Some(&instructions));
    } else {
        let prefs = settings.clone();
        enable.connect_clicked(move |_| {
            if prefs.set_boolean("background", true).is_err() {
                heading.set_label(tr("Could not enable Background Process"));
            }
        });
    }
    let weak = viewport.downgrade();
    let live = std::rc::Rc::new(std::cell::Cell::new(false));
    let active = live.clone();
    let update = move |s: &gio::Settings| {
        let Some(view) = weak.upgrade() else { return };
        let mut affected = Vec::new();
        if s.boolean("history-enabled") && integration::gnome() && (shell || active.get()) {
            affected.push(tr("Clipboard history across apps"));
        }
        if shell && (s.boolean("keep-running") || s.boolean("show-tray")) {
            affected.push(tr("Native TuxDeck panel menu"));
        }
        if !shell && s.boolean("monitor") {
            affected.push(tr("CPU and memory monitoring"));
        }
        view.set_visible(
            !closed.get()
                && if shell {
                    !active.get()
                        && s.boolean("integration-notice")
                        && s.boolean("integration-enabled")
                } else {
                    !s.boolean("background") && s.boolean("background-notice")
                }
                && !affected.is_empty(),
        );
        details.set_label(&format!(
            "{}\n• {}",
            if shell {
                tr("Unavailable until GNOME integration starts")
            } else {
                tr("These features stop when you quit TuxDeck")
            },
            affected.join("\n• ")
        ));
    };
    update(&settings);
    let refresh = update.clone();
    let prefs = settings.clone();
    integration::watch(layout, move |on| {
        live.set(on);
        refresh(&prefs);
    });
    settings.connect_changed(None, move |s, _| update(s));
}
