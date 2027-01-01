//! Sparse, sorted, read-only catalogs. Never translate clipboard contents or routing IDs.
use super::*;
use gtk::gio;

type Strings = &'static [(&'static str, &'static str)];
const LANGUAGES: &[(&str, &str, Strings)] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));
thread_local! {
    static PREFS: Option<gio::Settings> = tuxdeck_clipboard::settings();
}

fn translate<'a>(source: &'a str, code: &str) -> &'a str {
    let Some((_, _, catalog)) = LANGUAGES.iter().find(|v| v.0 == code) else {
        return source;
    };
    catalog
        .binary_search_by(|pair| pair.0.cmp(source))
        .map_or(source, |i| catalog[i].1)
}

pub(super) fn tr(source: &str) -> &str {
    PREFS.with(|prefs| {
        prefs
            .as_ref()
            .map_or(source, |s| translate(source, &s.string("language")))
    })
}

/// Bind presentation only. The widget owns its binding and releases it on destruction.
pub(super) fn bind(widget: &impl IsA<gtk::glib::Object>, property: &str, source: &str) {
    if !LANGUAGES
        .iter()
        .any(|v| v.2.binary_search_by(|pair| pair.0.cmp(source)).is_ok())
    {
        return;
    }
    PREFS.with(|prefs| {
        if let Some(s) = prefs {
            let key = source.to_owned();
            s.bind("language", widget, property)
                .get_only()
                .no_sensitivity()
                .mapping(move |v, _| Some(translate(&key, v.str()?).to_value()))
                .build();
        }
    });
}

// Keep option identities stable. Translating the model itself would reset selection.
pub(super) fn dropdown(names: &[&str]) -> gtk::DropDown {
    let dropdown = gtk::DropDown::from_strings(names);
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_bind(|_, object| {
        if let Some(item) = object.downcast_ref::<gtk::ListItem>()
            && let Some(name) = item.item().and_downcast::<gtk::StringObject>()
        {
            let text = gtk::Label::new(Some(tr(&name.string())));
            bind(&text, "label", &name.string());
            item.set_child(Some(&text));
        }
    });
    dropdown.set_factory(Some(&factory));
    dropdown.set_list_factory(Some(&factory));
    dropdown
}

pub(super) fn on_change(widget: &impl IsA<gtk::Widget>, f: impl Fn() + 'static) {
    PREFS.with(|prefs| {
        if let Some(s) = prefs {
            let id =
                std::cell::Cell::new(Some(s.connect_changed(Some("language"), move |_, _| f())));
            let settings = s.clone();
            widget.connect_destroy(move |_| {
                if let Some(id) = id.take() {
                    settings.disconnect(id)
                }
            });
        }
    });
}

pub(super) fn selector(parent: &gtk::Box, s: &gio::Settings) -> gtk::Box {
    let names = LANGUAGES.iter().map(|v| v.1).collect::<Vec<_>>();
    let choice = gtk::DropDown::from_strings(&names);
    choice.set_enable_search(names.len() > 6);
    choice.add_css_class("choice");
    choice.update_property(&[gtk::accessible::Property::Label(tr("Language"))]);
    let current = s.string("language");
    let index = LANGUAGES
        .iter()
        .position(|v| v.0 == current.as_str())
        .unwrap_or_default();
    choice.set_selected(index as u32);
    choice.set_sensitive(s.is_writable("language"));
    let prefs = s.clone();
    choice.connect_selected_notify(move |widget| {
        let Some(&(code, _, _)) = LANGUAGES.get(widget.selected() as usize) else {
            return;
        };
        if prefs.set_string("language", code).is_err() {
            widget.set_sensitive(false);
            widget.set_tooltip_text(Some(tr("Could not save language.")));
        }
    });
    background::setting(
        parent,
        "Language",
        "Changes apply immediately. Missing translations use English.",
        &choice,
    )
}
