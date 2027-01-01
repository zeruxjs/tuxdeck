//! Native GTK clipboard access. Tray previews require separate opt-in.
use super::*;
use gtk::{gdk, gio, glib};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
use tuxdeck_clipboard::{Content, History, Limits};

#[path = "portal_capture.rs"]
mod portal_capture;

pub(super) struct Panel {
    integrated: Cell<bool>,
    portal: portal_capture::Capture,
    picker: Picker,
    pub(super) changed: RefCell<Option<Box<dyn Fn()>>>,
    settings: gio::Settings,
    data: RefCell<History>,
    list: gtk::Box,
    search: gtk::SearchEntry,
    status: gtk::Label,
    save: gtk::Button,
    clear: gtk::Button,
    clipboard: gdk::Clipboard,
    listener: RefCell<Option<glib::SignalHandlerId>>,
    read: RefCell<Option<glib::JoinHandle<()>>>,
    timer: Cell<bool>,
}

struct Picker {
    window: gtk::Window,
    list: gtk::Box,
    search: gtk::SearchEntry,

    clear: gtk::Button,
    pending: Cell<Option<u64>>,
}
impl Picker {
    fn new(settings: &gio::Settings) -> Self {
        let window = gtk::Window::builder()
            .title(tr("Clipboard"))
            .icon_name(CLIPBOARD_ICON)
            .default_width(410)
            .default_height(450)
            .hide_on_close(true)
            .css_classes(["deck"])
            .build();
        let body = column(10, "quick");
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let private = label("Private mode", "bar-title");
        let pause = gtk::Switch::builder()
            .valign(gtk::Align::Center)
            .tooltip_text(tr("Pause and hide history"))
            .build();
        settings.bind("private-mode", &pause, "active").build();
        let clear = gtk::Button::builder()
            .label(tr("Clear"))
            .css_classes(["remove-deck"])
            .halign(gtk::Align::End)
            .hexpand(true)
            .build();
        bar.append(&private);
        bar.append(&pause);
        bar.append(&clear);
        body.append(&bar);
        let search = gtk::SearchEntry::builder()
            .placeholder_text(tr("Search clipboard…"))
            .build();
        language::bind(&search, "placeholder-text", "Search clipboard…");
        body.append(&search);
        let list = column(5, "clip-list");
        body.append(&scroll(&list));
        window.set_child(Some(&body));
        window.connect_hide({
            let search = search.clone();
            move |_| search.set_text("")
        });
        let keys = gtk::EventControllerKey::new();
        let weak = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape
                && let Some(win) = weak.upgrade()
            {
                win.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);
        Self {
            window,
            list,
            search,
            clear,
            pending: Cell::new(None),
        }
    }
}

impl Panel {
    pub(super) fn quick(self: &Rc<Self>, id: Option<u64>) {
        if !self.settings.boolean("history-enabled") {
            return;
        }
        self.picker.pending.set(id);
        self.draw_list(&self.picker.list, &self.picker.search, true);
        self.picker.window.present();
        if self.picker.window.is_active() {
            self.on_focus();
        }
    }
    fn on_focus(self: &Rc<Self>) {
        if let Some(id) = self.picker.pending.take() {
            self.cancel();
            if self.restore(id) {
                self.picker.window.close();
            }
        } else if self.recording() {
            self.picker.search.grab_focus();
            if !self.portal.active() && !self.clipboard.is_local() {
                self.capture();
            }
        }
    }
    pub(super) fn preview_action(&self) -> Option<&'static str> {
        if self.settings.boolean("hide-previews") || !self.recording() {
            return None;
        }
        Some(if self.settings.boolean("tray-previews") {
            "Hide tray text"
        } else {
            "Show text previews…"
        })
    }
    pub(super) fn change_previews(self: &Rc<Self>) {
        if self.settings.boolean("tray-previews") {
            let _ = self.settings.set_boolean("tray-previews", false);
            return;
        }
        let dialog = adw::MessageDialog::new(
            None::<&gtk::Window>,
            Some(tr("Show text in the tray?")),
            Some(tr(
                "Share the first 38 characters of recent entries with your desktop shell. Short passwords and codes could be fully visible.",
            )),
        );
        dialog.add_response("cancel", tr("Cancel"));
        dialog.add_response("show", tr("Show previews"));
        dialog.set_close_response("cancel");
        dialog.set_default_response(Some("cancel"));
        let weak = Rc::downgrade(self);
        dialog.connect_response(Some("show"), move |_, _| {
            if let Some(panel) = weak.upgrade()
                && panel.recording()
            {
                let _ = panel.settings.set_boolean("tray-previews", true);
            }
        });
        dialog.present();
    }
    pub(super) fn confirm_clear(self: &Rc<Self>) {
        let dialog = adw::MessageDialog::new(
            None::<&gtk::Window>,
            Some(tr("Clear clipboard history?")),
            Some(tr(
                "All saved entries and pins will be removed. The current system clipboard stays unchanged.",
            )),
        );
        dialog.add_response("cancel", tr("Cancel"));
        dialog.add_response("clear", tr("Clear history"));
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
        let weak = Rc::downgrade(self);
        dialog.connect_response(Some("clear"), move |_, _| {
            if let Some(panel) = weak.upgrade() {
                panel.clear_entries();
            }
        });
        dialog.present();
    }
    pub(super) fn pause(&self, paused: bool) {
        let _ = self.settings.set_boolean("private-mode", paused);
    }
    pub(super) fn clear_entries(self: &Rc<Self>) {
        self.portal.cancel_reads();
        self.cancel();
        self.data.borrow_mut().clear();
        self.search.set_text("");
        self.picker.search.set_text("");
        self.draw();
        self.status.set_label(tr("History cleared."));
    }
    pub(super) fn menu_entries(&self) -> Vec<(u64, String)> {
        if !self.recording() {
            return Vec::new();
        }
        let hidden =
            self.settings.boolean("hide-previews") || !self.settings.boolean("tray-previews");
        let history = self.data.borrow();
        history
            .entries()
            .iter()
            .take(8)
            .enumerate()
            .map(|(i, e)| {
                let preview = e.preview(hidden);
                let short = preview.chars().take(38).collect::<String>();
                let prefix = if e.pinned { "★" } else { " " };
                let suffix = if short.len() < preview.len() {
                    "…"
                } else {
                    ""
                };
                (
                    e.id,
                    format!("{prefix} {}  {}{suffix}", i + 1, short.replace('_', "__")),
                )
            })
            .collect()
    }
    pub(super) fn paused(&self) -> bool {
        self.settings.boolean("private-mode")
    }
}

impl Panel {
    fn limits(&self) -> Limits {
        Limits {
            count: self.settings.int("limit") as usize,
            text_bytes: self.settings.int("size-kib") as usize * 1024,
            retention: Duration::from_secs(self.settings.int("minutes") as u64 * 60),
            images: self.settings.boolean("images"),
        }
    }
    fn recording(&self) -> bool {
        !self.integrated.get()
            && self.settings.boolean("history-enabled")
            && !self.settings.boolean("private-mode")
    }
    fn focused(&self) -> bool {
        self.picker.window.is_active()
            || self
                .list
                .root()
                .and_downcast::<gtk::Window>()
                .is_some_and(|w| w.is_active() && w.is_visible())
    }
    fn cancel(&self) {
        if let Some(task) = self.read.borrow_mut().take() {
            task.abort();
        }
    }
    fn sync(self: &Rc<Self>) {
        self.portal.sync(self.recording());
        self.cancel();
        if let Some(id) = self.listener.borrow_mut().take() {
            self.clipboard.disconnect(id);
        }
        let enabled = self.settings.boolean("history-enabled");
        if !enabled || self.integrated.get() {
            self.picker.window.close();
            self.data.borrow_mut().clear();
        }
        if self.recording() {
            let weak = Rc::downgrade(self);
            let id = self.clipboard.connect_changed(move |cb| {
                if let Some(panel) = weak.upgrade() {
                    panel.cancel();
                    if !panel.portal.active() && !cb.is_local() && panel.focused() {
                        panel.capture();
                    }
                }
            });
            self.listener.replace(Some(id));
        } else {
            self.picker.search.set_text("");
            self.search.set_text("");
        }
        self.status.set_label(tr(if !enabled {
            "History is off."
        } else if !self.recording() {
            "Private mode · capture paused and history hidden."
        } else {
            "Ready for text and supported clipboard offers."
        }));
        self.draw();
    }
    fn capture(self: &Rc<Self>) {
        if !self.recording() || !self.focused() {
            return;
        }
        self.cancel();
        let weak = Rc::downgrade(self);
        let cb = self.clipboard.clone();
        let limits = self.limits();
        let added = Instant::now();
        self.read.replace(Some(glib::spawn_future_local(async move {
            let result =
                glib::future_with_timeout(Duration::from_secs(3), read_offer(&cb, &limits)).await;
            let Some(panel) = weak.upgrade() else { return };
            if !panel.recording() || !panel.focused() {
                return;
            }
            panel.accept(added, result.unwrap_or(Err("Clipboard request timed out.")));
        })));
    }
    fn accept(self: &Rc<Self>, added: Instant, result: Result<Content, &'static str>) {
        let message = match result {
            Ok(content) => {
                let stored = self
                    .data
                    .borrow_mut()
                    .insert_at(content, &self.limits(), added);
                self.draw();
                self.expire();
                if stored {
                    "Saved to history."
                } else {
                    "History is full of pinned items. Unpin one to save more."
                }
            }
            Err(reason) => reason,
        };
        self.status.set_label(tr(message));
    }
    fn expire(self: &Rc<Self>) {
        if self.timer.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::timeout_add_seconds_local(10, move || {
            let Some(panel) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let changed = panel.data.borrow_mut().prune(&panel.limits());
            if changed {
                panel.draw();
            }
            let pending = !panel.data.borrow().entries().is_empty();
            panel.timer.set(pending);
            pending.into()
        });
    }
    fn restore(&self, id: u64) -> bool {
        if !self.recording() {
            return false;
        }
        let data = self.data.borrow();
        let Some(item) = data
            .entries()
            .iter()
            .find(|i| i.id == id && !i.expired(self.limits().retention))
        else {
            return false;
        };
        match &item.content {
            Content::Text(value) => self.clipboard.set_text(value),
            Content::Png(bytes) => {
                let provider = gdk::ContentProvider::for_bytes(
                    "image/png",
                    &glib::Bytes::from(bytes.as_slice()),
                );
                if self.clipboard.set_content(Some(&provider)).is_err() {
                    self.status.set_label(tr("Could not copy this image."));
                    return false;
                }
            }
        }
        self.status
            .set_label(tr("Copied. Paste in the destination app."));
        true
    }
    fn draw(self: &Rc<Self>) {
        self.data.borrow_mut().prune(&self.limits());
        self.draw_list(&self.list, &self.search, false);
        if self.picker.window.is_visible() {
            self.draw_list(&self.picker.list, &self.picker.search, true);
        }
        if let Some(changed) = self.changed.borrow().as_ref() {
            changed();
        }
    }
    fn draw_list(self: &Rc<Self>, list: &gtk::Box, search: &gtk::SearchEntry, quick: bool) {
        while let Some(child) = list.first_child() {
            list.remove(&child);
        }
        let data = self.data.borrow();
        self.save.set_sensitive(self.recording());
        self.picker.clear.set_sensitive(!data.entries().is_empty());
        self.clear.set_sensitive(!data.entries().is_empty());
        search.set_visible(self.recording());
        if !self.recording() {
            if quick {
                list.append(&label(
                    "Private mode · capture paused and history hidden.",
                    "copy",
                ));
            }
            return;
        }
        let hidden = self.settings.boolean("hide-previews");
        let query = search.text().trim().to_lowercase();
        for (index, item) in data
            .entries()
            .iter()
            .filter(|i| i.matches(&query))
            .enumerate()
        {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            row.add_css_class("clip-row");
            let mut text = item.preview(hidden);
            if hidden {
                text = format!("{} · {text}", index + 1);
            }
            if item.pinned {
                row.add_css_class("pinned");
            }
            let preview = plain_label(&text, "copy");
            preview.set_lines(2);
            preview.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let copy = gtk::Button::builder()
                .child(&preview)
                .hexpand(true)
                .tooltip_text(tr("Copy to clipboard"))
                .css_classes(["route"])
                .build();
            let pin = gtk::Button::builder()
                .icon_name(if item.pinned {
                    "starred-symbolic"
                } else {
                    "non-starred-symbolic"
                })
                .tooltip_text(tr(if item.pinned { "Unpin" } else { "Pin to top" }))
                .css_classes(["route"])
                .build();
            let delete = gtk::Button::builder()
                .icon_name("user-trash-symbolic")
                .tooltip_text(tr("Delete entry"))
                .css_classes(["route"])
                .build();
            let id = item.id;
            let weak = Rc::downgrade(self);
            copy.connect_clicked(move |_| {
                if let Some(panel) = weak.upgrade()
                    && panel.restore(id)
                    && quick
                {
                    panel.picker.window.close();
                }
            });
            let weak = Rc::downgrade(self);
            pin.connect_clicked(move |_| {
                if let Some(panel) = weak.upgrade() {
                    panel.data.borrow_mut().pin(id);
                    panel.draw();
                }
            });
            let weak = Rc::downgrade(self);
            delete.connect_clicked(move |_| {
                if let Some(panel) = weak.upgrade() {
                    panel.data.borrow_mut().remove(id);
                    panel.draw();
                }
            });
            row.append(&copy);
            row.append(&pin);
            row.append(&delete);
            list.append(&row);
        }
        if list.first_child().is_none() {
            list.append(&label(
                if query.is_empty() {
                    "No saved entries yet."
                } else {
                    "No matching entries."
                },
                "copy",
            ));
        }
    }
}

fn sensitive(name: &str) -> bool {
    let mime = name.to_ascii_lowercase();
    ["sensitive", "secret", "password", "keepass", "concealed"]
        .iter()
        .any(|hint| mime.contains(hint))
}

async fn read_offer(cb: &gdk::Clipboard, limits: &Limits) -> Result<Content, &'static str> {
    if cb.formats().mime_types().iter().any(|m| sensitive(m)) {
        return Err("Skipped a sensitive clipboard offer.");
    }
    let mut types = vec!["text/plain;charset=utf-8", "text/plain"];
    if limits.images {
        types.push("image/png");
    }
    let (stream, mime) = cb
        .read_future(&types, glib::Priority::DEFAULT)
        .await
        .map_err(|_| "No supported clipboard data available.")?;
    read_stream(stream, mime == "image/png", limits).await
}
async fn read_stream(
    stream: gio::InputStream,
    png: bool,
    limits: &Limits,
) -> Result<Content, &'static str> {
    let limit = if png { 1048576 } else { limits.text_bytes };
    let mut buf = Vec::new();
    loop {
        let chunk = stream
            .read_bytes_future((limit + 1 - buf.len()).min(32768), glib::Priority::DEFAULT)
            .await
            .map_err(|_| "Clipboard read failed.")?;
        if chunk.is_empty() {
            break;
        }
        buf.extend_from_slice(&chunk);
        if buf.len() > limit {
            return Err("Skipped a copy above the size limit.");
        }
    }
    if png {
        if !limits.images || !buf.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("Invalid PNG offer.");
        }
        Ok(Content::Png(buf))
    } else {
        let text = String::from_utf8(buf).map_err(|_| "Skipped non-UTF-8 text.")?;
        if text.trim().is_empty() || text.contains('\0') {
            return Err("No usable text available.");
        }
        Ok(Content::Text(text))
    }
}

pub(super) fn install(body: &gtk::Box, settings: &gio::Settings) -> Rc<Panel> {
    let access = card(body, "Capture across apps");
    access.append(&label("Allow TuxDeck to collect copies while another app has focus, including while minimized. GNOME may call this Remote Desktop. TuxDeck requests clipboard access only, without input devices or screen sharing. Permission lasts for this session.","copy"));
    let block = card(body, "Clipboard history");
    block.append(&label("History stays in memory until Quit. Use private mode for passwords and replace sensitive contents before resuming.","copy"));
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let save = gtk::Button::builder()
        .label(tr("Save current"))
        .css_classes(["action-deck"])
        .build();
    let clear = gtk::Button::builder()
        .label(tr("Clear"))
        .tooltip_text(tr("Clear history, including pins"))
        .css_classes(["remove-deck"])
        .build();
    controls.append(&save);
    controls.append(&clear);
    block.append(&controls);
    let status = label("", "copy");
    block.append(&status);
    let search = gtk::SearchEntry::builder()
        .placeholder_text(tr("Search history"))
        .build();
    language::bind(&search, "placeholder-text", "Search history");
    block.append(&search);
    let list = column(4, "clip-list");
    let viewport = scroll(&list);
    viewport.set_vexpand(false);
    viewport.set_propagate_natural_height(true);
    viewport.set_max_content_height(300);
    block.append(&viewport);
    let panel = Rc::new(Panel {
        picker: Picker::new(settings),
        integrated: Cell::new(false),
        portal: Default::default(),
        changed: RefCell::default(),
        settings: settings.clone(),
        data: RefCell::default(),
        list,
        search,
        status,
        save,
        clear,
        clipboard: body.clipboard(),
        listener: RefCell::default(),
        read: RefCell::default(),
        timer: Cell::new(false),
    });
    let weak = Rc::downgrade(&panel);
    panel.search.connect_search_changed(move |_| {
        if let Some(p) = weak.upgrade() {
            p.draw_list(&p.list, &p.search, false);
        }
    });
    let weak = Rc::downgrade(&panel);
    panel.save.connect_clicked(move |_| {
        if let Some(p) = weak.upgrade() {
            p.capture();
        }
    });
    let weak = Rc::downgrade(&panel);
    panel.clear.connect_clicked(move |_| {
        if let Some(p) = weak.upgrade() {
            p.clear_entries();
        }
    });
    let weak = Rc::downgrade(&panel);
    panel.picker.clear.connect_clicked(move |_| {
        if let Some(p) = weak.upgrade() {
            p.clear_entries();
        }
    });
    let weak = Rc::downgrade(&panel);
    panel.picker.search.connect_search_changed(move |_| {
        if let Some(p) = weak.upgrade()
            && p.picker.window.is_visible()
        {
            p.draw_list(&p.picker.list, &p.picker.search, true);
        }
    });
    let weak = Rc::downgrade(&panel);
    panel.picker.window.connect_hide(move |_| {
        if let Some(p) = weak.upgrade() {
            p.picker.pending.set(None);
            while let Some(child) = p.picker.list.first_child() {
                p.picker.list.remove(&child);
            }
        }
    });
    let weak = Rc::downgrade(&panel);
    panel.picker.search.connect_activate(move |search| {
        if let Some(p) = weak.upgrade() {
            let query = search.text().trim().to_lowercase();
            let first = p
                .data
                .borrow()
                .entries()
                .iter()
                .find(|item| item.matches(&query))
                .map(|item| item.id);
            if let Some(id) = first
                && p.restore(id)
            {
                p.picker.window.close();
            }
        }
    });
    let weak = Rc::downgrade(&panel);
    panel.picker.window.connect_is_active_notify(move |w| {
        if let Some(p) = weak.upgrade() {
            if w.is_active() {
                p.on_focus();
            } else {
                p.picker.pending.set(None);
                p.cancel();
            }
        }
    });
    let weak = Rc::downgrade(&panel);
    settings.connect_changed(None, move |_, key| {
        if matches!(
            key,
            "history-enabled"
                | "private-mode"
                | "hide-previews"
                | "tray-previews"
                | "images"
                | "limit"
                | "minutes"
                | "size-kib"
        ) && let Some(p) = weak.upgrade()
        {
            p.sync();
        }
    });
    if integration::gnome() {
        access.set_visible(false);
        let native = card(body, "GNOME clipboard history");
        native.append(&label("Use the panel menu to search, pin, copy or delete entries. History stays in Shell memory. Switching capture methods clears history.","copy"));
        let open = gtk::Button::with_label(tr("Open panel history"));
        native.append(&open);
        settings
            .bind("history-enabled", &open, "sensitive")
            .get()
            .build();
        let prefs = panel.settings.clone();
        open.connect_clicked(move |_| {
            let _ = prefs.set_uint("open-history", prefs.uint("open-history").wrapping_add(1));
        });
        native.set_visible(false);
        let weak = Rc::downgrade(&panel);
        integration::watch(body, move |active| {
            native.set_visible(active);
            block.set_visible(!active);
            if let Some(p) = weak.upgrade()
                && p.integrated.replace(active) != active
            {
                p.sync();
            }
        });
    } else {
        panel.portal.install(&access, &panel);
    }
    panel.sync();
    let installed = panel.clone();
    body.connect_root_notify(move |b| {
        if let Some(window) = b.root().and_downcast::<gtk::Window>() {
            let weak = Rc::downgrade(&panel);
            window.connect_is_active_notify(move |w| {
                if let Some(p) = weak.upgrade() {
                    if !p.portal.active() && w.is_active() && !p.clipboard.is_local() {
                        p.capture();
                    } else {
                        p.cancel();
                    }
                }
            });
        }
    });
    installed
}
