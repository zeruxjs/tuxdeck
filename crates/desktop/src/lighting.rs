//! Keep hardware readback separate from local lighting preferences.
use super::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;
use tuxdeck_core::peripherals::{self, Control, Setting};
mod effects;
mod preview;
mod zones;

fn action(title: &str) -> gtk::Button {
    let b = gtk::Button::with_label(tr(title));
    b.add_css_class("action-deck");
    language::bind(&b, "label", title);
    b
}

fn live(body: &gtk::Box, page: &gtk::Box, rows: &mut Vec<gtk::Box>) {
    let panel = card(body, "Keyboard backlight");
    let status = plain_label(tr("Reading keyboard settings…"), "value");
    let refresh = action("Refresh");
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    status.set_hexpand(true);
    row.append(&status);
    row.append(&refresh);
    panel.append(&row);
    rows.push(row);
    let controls = column(6, "fan-group");
    controls.set_visible(false);
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0., 1., 1.);
    scale.set_draw_value(true);
    scale.set_digits(0);
    scale.update_property(&[gtk::accessible::Property::Label(tr("Keyboard brightness"))]);
    controls.append(&scale);
    scale.set_round_digits(0);
    panel.append(&controls);
    let current: Rc<RefCell<Option<Setting>>> = Rc::default();
    let message = plain_label("", "copy");
    panel.append(&message);
    let weak = refresh.downgrade();
    page.connect_map(move |_| {
        if let Some(button) = weak.upgrade()
            && button.is_sensitive()
        {
            button.emit_clicked()
        }
    });
    // A CLI change while the window is in the background invalidates the selection.
    let once = std::cell::Cell::new(false);
    let weak = refresh.downgrade();
    page.connect_map(move |page| {
        if let Some(window) = page.root().and_downcast::<gtk::Window>()
            && !once.replace(true)
        {
            let weak = weak.clone();
            window.connect_is_active_notify(move |w| {
                if w.is_active()
                    && let Some(button) = weak.upgrade()
                    && button.is_mapped()
                    && button.is_sensitive()
                {
                    button.emit_clicked();
                }
            });
        }
    });
    let recovery = action("Restore red at 100%");
    recovery.set_visible(false);
    panel.append(&recovery);
    let recover = recovery.clone();
    let effects = effects::controls(body, &refresh, rows);

    let timeout = language::dropdown(&["Keep on", "Turn off after 30 seconds", "Unavailable"]);
    timeout.add_css_class("choice");
    timeout.set_selected(gtk::INVALID_LIST_POSITION);
    timeout.set_sensitive(false);
    let timer = background::setting(
        &panel,
        "Backlight timeout",
        "Read-only. The firmware has no verified timeout control.",
        &timeout,
    );
    timer.set_visible(false);
    rows.push(timer.clone());
    let input = scale.clone();
    let state = current.clone();
    let msg = message.clone();
    refresh.connect_clicked(move |button| {
        button.set_sensitive(false);
        controls.set_visible(false);
        recover.set_visible(false);
        state.replace(None);
        let button=button.clone();
        let controls=controls.clone();
        let status=status.clone();
        let input=input.clone();
        let state=state.clone();
        let msg=msg.clone();
        let recover=recover.clone();
        let effects=effects.clone();
        let timer=timer.clone();
        let timeout=timeout.clone();
        glib::spawn_future_local(async move {
            let result = relm4::spawn_blocking(|| {
                (peripherals::status(Control::Keyboard), tuxdeck_platform::lighting::level(),tuxdeck_platform::lighting::recovery_available())
            }).await;
            let (active,idle)=relm4::spawn_blocking(||(tuxdeck_platform::lighting::rgb_status(),tuxdeck_platform::lighting::keyboard_timeout())).await.unwrap_or_default();
            timer.set_visible(active.is_some() || idle.is_some());
            timeout.set_selected(match idle {Some(0)=>0,Some(30)=>1,_=>2});
            let has_effects=active.is_some(); effects.show(active);
            match result {
                Ok((Ok(setting),_,_)) => {
                    input.set_range(0.,f64::from(setting.maximum));
                    input.set_value(f64::from(setting.current));
                    status.set_label(&format!("{} / {} · UPower",setting.current,setting.maximum));
                    state.replace(Some(setting));
                    controls.set_visible(true);
                    msg.set_label(tr("Keyboard brightness changes automatically when the slider settles."));
                }
                Ok((Err(_),Some(level),available)) => {
                    status.set_label(&format!("{} · {level}%", tr("Firmware setting")));
                    recover.set_visible(available);
                    if has_effects{
                        msg.set_label(tr("Changes take effect immediately."));
                    }else if available{
                        msg.set_label(tr("The controller reports black in all four zones. Restore red requests administrator approval and leaves software lighting on."));
                    }else{
                        msg.set_label(tr("Read-only keyboard. Effects require the matching Nitro RGB driver, RGB service and a verified current effect. Refresh after setup."));
                    }
                }
                _ => {
                    status.set_label(tr("No keyboard brightness interface available"));
                    msg.set_label(tr("Check the keyboard driver and UPower service, then refresh."));
                }
            }
            button.set_sensitive(true);
        });
    });
    let refresh_key = refresh.downgrade();
    let result = message.clone();
    recovery.connect_clicked(move|button|{
        let Some(refresh)=refresh_key.upgrade() else{return};
        refresh.set_sensitive(false);
        button.set_sensitive(false);
        let result=result.clone();
        let button=button.clone();
        glib::spawn_future_local(async move{
            use tuxdeck_core::controls::Error;
            let msg=match relm4::spawn_blocking(tuxdeck_core::restore_keyboard_red).await{
                Ok(Ok(()))=>"The controller returned red at full brightness. Check the keys visually.",
                Ok(Err(Error::Denied))=>"Authorization was denied. Check your local session and Polkit agent.",
                Ok(Err(Error::Unavailable))=>"Install the matching TuxDeck services and restart the service after loading the keyboard driver.",
                _=>"Recovery could not be confirmed. Refresh and check the keyboard before retrying."
            };
            result.set_label(tr(msg));
            button.set_visible(false);
            button.set_sensitive(true);
            refresh.set_sensitive(true);
        });
    });
    brightness(&scale, &refresh, &message, current);
}

// Only user edits schedule a write. Refresh clears the old setting before
// setting the range/value, and invalidates pending work before a new read.
fn brightness(
    scale: &gtk::Scale,
    refresh: &gtk::Button,
    message: &gtk::Label,
    current: Rc<RefCell<Option<Setting>>>,
) {
    let pending = Rc::new(RefCell::new(None::<glib::SourceId>));
    let task = pending.clone();
    let input = scale.clone();
    let state = current.clone();
    refresh.connect_sensitive_notify(move |b| {
        if let Some(id) = task.borrow_mut().take() {
            id.remove();
        }
        input.set_sensitive(b.is_sensitive() && state.borrow().is_some());
    });
    let weak = refresh.downgrade();
    let message = message.clone();
    scale.connect_value_changed(move |input| {
        if let Some(id) = pending.borrow_mut().take() {
            id.remove();
        }
        let Some(before) = current.borrow().clone() else {
            return;
        };
        let value = input.value().round() as u32;
        if before.current == value || !input.is_mapped() || !input.is_sensitive() {
            return;
        }
        let (weak, message, current, task) = (
            weak.clone(),
            message.clone(),
            current.clone(),
            pending.clone(),
        );
        let input = input.downgrade();
        *pending.borrow_mut() = Some(glib::timeout_add_local_once(
            std::time::Duration::from_millis(220),
            move || {
                task.borrow_mut().take();
                let Some((refresh, input)) = weak.upgrade().zip(input.upgrade()) else {
                    return;
                };
                if !input.is_mapped()
                    || !refresh.is_sensitive()
                    || current.borrow().as_ref() != Some(&before)
                {
                    return;
                }
                refresh.set_sensitive(false);
                glib::spawn_future_local(async move {
                    let reply =
                        relm4::spawn_blocking(move || peripherals::apply(&before, value)).await;
                    match reply {
                        Ok(Ok(setting)) => {
                            current.replace(Some(setting));
                            refresh.set_sensitive(true);
                            refresh.emit_clicked();
                        }
                        failure => {
                            current.replace(None);
                            message.set_label(&match failure {
                                Ok(Err(e)) => e.to_string(),
                                _ => tr("Refresh before trying again.").to_owned(),
                            });
                            refresh.set_sensitive(true);
                        }
                    }
                });
            },
        ));
    });
}

pub(super) fn install(page: &gtk::Box) {
    let body = column(14, "sheet");
    let mut rows = Vec::new();
    live(&body, page, &mut rows);
    responsive_sheet(page, &body, &rows.iter().collect::<Vec<_>>());
}
