//! Optional hardware controls. Only an explicit Apply click can request a write.
use super::*;
use tuxdeck_core::controls;

pub(super) fn install(body: &gtk::Box) {
    let group = adw::PreferencesGroup::builder()
        .title("Panel brightness")
        .build();
    let status = adw::ActionRow::builder()
        .title("Checking hardware service…")
        .use_markup(false)
        .build();
    let refresh = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Refresh panel status")
        .valign(gtk::Align::Center)
        .build();
    status.add_suffix(&refresh);
    group.add(&status);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let percent = gtk::SpinButton::with_range(5., 100., 1.);
    percent.set_tooltip_text(Some("Panel brightness in percent"));
    let apply = gtk::Button::with_label("Apply");
    actions.append(&percent);
    actions.append(&apply);
    actions.set_visible(false);
    group.add(&actions);
    body.append(&group);
    let current = std::rc::Rc::new(std::cell::Cell::new(None));
    for (button, write) in [(&refresh, false), (&apply, true)] {
        let current = current.clone();
        let status = status.downgrade();
        let actions = actions.downgrade();
        let input = percent.downgrade();
        button.connect_clicked(move |_| {
            let (Some(status), Some(actions), Some(input)) =
                (status.upgrade(), actions.upgrade(), input.upgrade())
            else {
                return;
            };
            let request = current.take();
            let current = current.clone();
            let amount = input.value_as_int() as u32;
            status.set_sensitive(false);
            actions.set_visible(false);
            status.set_title(if write {
                "Requesting authorization…"
            } else {
                "Checking hardware service…"
            });
            status.set_subtitle("");
            gtk::glib::spawn_future_local(async move {
                let result = gtk::gio::spawn_blocking(move || {
                    if write {
                        controls::apply(
                            request.ok_or(controls::Error::Conflict)?,
                            controls::Percent::new(amount)?,
                        )?;
                    }
                    controls::panel()
                })
                .await
                .unwrap_or(Err(controls::Error::Failed));
                status.set_sensitive(true);
                match result {
                    Ok(panel) => {
                        status.set_title(&format!("Panel brightness · {}%", panel.percent));
                        if panel.enabled {
                            current.set(Some(panel));
                            input.set_value(f64::from(panel.percent.max(5)));
                            actions.set_visible(true);
                            status.set_subtitle("Administrator authorization required");
                        } else {
                            status.set_subtitle("Read-only · No verified panel enrolled");
                        }
                    }
                    Err(error) => {
                        status.set_title("Panel controls unavailable");
                        status.set_subtitle(&error.to_string());
                    }
                }
            });
        });
    }
    // Do not activate a system service until Hardware is opened.
    let weak = refresh.downgrade();
    group.connect_map(move |_| {
        if let Some(button) = weak.upgrade()
            && button.is_sensitive()
        {
            button.emit_clicked();
        }
    });
}
