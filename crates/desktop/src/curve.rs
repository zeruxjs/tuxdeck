//! Offline draft editor. The only destination is a local preferences file.
use super::*;
use tuxdeck_core::cooling::Plan;
const INITIAL: [u8; 3] = [40, 65, 85];

pub(super) fn install(panel: &gtk::Box) {
    let group=adw::PreferencesGroup::builder()
        .description("Offline draft only. No fan commands are sent. Duty must increase or stay level. The final point is 100% at 85 °C.")
        .sensitive(false).build();
    let section = gtk::Expander::builder()
        .label("Fan curve editor · Offline")
        .child(&group)
        .build();
    panel.append(&section);
    let inputs = [35, 55, 70].map(|temp| {
        let input = gtk::SpinButton::with_range(40., 100., 1.);
        input.set_valign(gtk::Align::Center);
        let label = format!("Duty at {temp} °C (%)");
        input.set_tooltip_text(Some(&label));
        let row = adw::ActionRow::builder()
            .title(label)
            .activatable_widget(&input)
            .build();
        row.add_suffix(&input);
        group.add(&row);
        input
    });
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let save = gtk::Button::with_label("Save draft");
    let reset = gtk::Button::with_label("Reset draft");
    bar.append(&reset);
    bar.append(&save);
    group.add(&bar);
    let status = gtk::Label::builder().wrap(true).xalign(0.).build();
    group.add(&status);
    let rows = inputs.clone();
    let set = move |values: [u8; 3]| {
        for (input, value) in inputs.iter().zip(values) {
            input.set_value(f64::from(value));
        }
    };
    let restore = set.clone();
    let message = status.clone();
    reset.connect_clicked(move |_| {
        restore(INITIAL);
        message.set_label("Draft reset. Save to keep these values.");
    });

    let message = status.clone();
    let weak = group.downgrade();
    save.connect_clicked(move |_| {
        let Some(group) = weak.upgrade() else { return };
        let values = rows.each_ref().map(|i| i.value_as_int() as u8);
        if Plan::draft(values).is_err() {
            message.set_label("Duty cannot decrease as temperature rises.");
            return;
        }
        let message = message.clone();
        group.set_sensitive(false);
        gtk::glib::spawn_future_local(async move {
            let result =
                gtk::gio::spawn_blocking(move || tuxdeck_storage::save_curve(values)).await;
            message.set_label(if matches!(result, Ok(Ok(()))) {
                "Saved locally. Cooling is unchanged."
            } else {
                "Could not save the draft. Check configuration permissions."
            });
            group.set_sensitive(true);
        });
    });
    gtk::glib::spawn_future_local(async move {
        let loaded = gtk::gio::spawn_blocking(tuxdeck_storage::load_curve).await;
        match loaded {
            Ok(Ok(Some(values))) if Plan::draft(values).is_ok() => set(values),
            Ok(Ok(None)) => set(INITIAL),
            _ => {
                set(INITIAL);
                status.set_label("Draft unavailable or invalid. Showing example values.");
            }
        }
        group.set_sensitive(true);
    });
}
