//! Consent and transfer lifetime for the native clipboard panel.
use super::*;
use tuxdeck_clipboard::portal::Session;

#[derive(Default)]
pub(super) struct Capture {
    pub(super) button: gtk::Button,
    pub(super) status: gtk::Label,
    session: RefCell<Option<Session>>,
    pending: RefCell<Option<glib::JoinHandle<()>>>,
    reads: RefCell<Vec<glib::JoinHandle<()>>>,
}
impl Capture {
    pub(super) fn active(&self) -> bool {
        self.session.borrow().is_some()
    }
    pub(super) fn cancel_reads(&self) {
        for task in self.reads.borrow_mut().drain(..) {
            task.abort();
        }
    }
    fn stop(&self, message: &str) {
        if let Some(task) = self.pending.borrow_mut().take() {
            task.abort();
        }
        self.session.borrow_mut().take();
        self.cancel_reads();
        self.status.set_label(tr(message));
        self.button.set_label(tr("Allow background capture"));
    }
    pub(super) fn sync(&self, recording: bool) {
        self.button.set_sensitive(recording);
        if !recording {
            self.stop("Background capture is off.");
        } else if !self.active() && self.pending.borrow().is_none() {
            self.status
                .set_label(tr("Focus only · copies between visits may be missed."));
        }
    }
    pub(super) fn install(&self, block: &gtk::Box, panel: &Rc<Panel>) {
        self.status.set_wrap(true);
        self.status.set_xalign(0.);
        self.status.add_css_class("value");
        self.button.set_label(tr("Allow background capture"));
        self.button.add_css_class("action-deck");
        self.button.set_halign(gtk::Align::Start);
        block.append(&self.status);
        block.append(&self.button);
        let weak = Rc::downgrade(panel);
        self.button.connect_clicked(move |_| {
            if let Some(p) = weak.upgrade() {
                p.toggle_portal();
            }
        });
    }
}
impl Panel {
    fn toggle_portal(self: &Rc<Self>) {
        if self.portal.active() || self.portal.pending.borrow().is_some() {
            self.portal.stop("Focus only · background capture stopped.");
            return;
        }
        if !self.recording() {
            return;
        }
        self.portal
            .status
            .set_label(tr("Waiting for desktop permission…"));
        self.portal.button.set_label(tr("Cancel request"));
        let weak = Rc::downgrade(self);
        let offers = weak.clone();
        let closed = weak.clone();
        let task = glib::spawn_future_local(async move {
            let request = Session::open(
                move |types| {
                    if let Some(panel) = offers.upgrade() {
                        panel.external_offer(&types);
                    }
                },
                move || {
                    if let Some(panel) = closed.upgrade() {
                        panel
                            .portal
                            .stop("Desktop permission ended. Capture is focus only.");
                    }
                },
            );
            let result = glib::future_with_timeout(Duration::from_secs(120), request).await;
            let Some(panel) = weak.upgrade() else { return };
            panel.portal.pending.borrow_mut().take();
            if !panel.recording() {
                return;
            }
            match result {
                Ok(Ok(session)) => {
                    panel.cancel();
                    panel.portal.session.replace(Some(session));
                    panel.portal.status.set_label(tr(
                        "Background capture active · until Stop, Private mode or Quit",
                    ));
                    panel.portal.button.set_label(tr("Stop background capture"));
                }
                Ok(Err(message)) => panel.portal.stop(message),
                Err(_) => panel
                    .portal
                    .stop("Permission request timed out. Capture is focus only."),
            }
        });
        self.portal.pending.replace(Some(task));
    }

    fn external_offer(self: &Rc<Self>, types: &[String]) {
        if !self.recording() || types.iter().any(|s| sensitive(s)) {
            return;
        }
        let limits = self.limits();
        let Some(mime) = [
            "text/plain;charset=utf-8",
            "UTF8_STRING",
            "text/plain",
            "image/png",
        ]
        .into_iter()
        .filter(|t| *t != "image/png" || limits.images)
        .find_map(|wanted| types.iter().find(|name| name.eq_ignore_ascii_case(wanted))) else {
            return;
        };
        let mut tasks = self.portal.reads.borrow_mut();
        tasks.retain(|t| !t.source().is_destroyed());
        if tasks.len() >= 8 {
            self.status
                .set_label(tr("Clipboard busy. A copy was skipped."));
            return;
        }
        let session = self.portal.session.borrow();
        let Some(session) = session.as_ref() else {
            return;
        };
        let added = Instant::now();
        let request = session.read(mime);
        let png = mime.eq_ignore_ascii_case("image/png");
        let weak = Rc::downgrade(self);
        // A new owner must not cancel transfers already opened for older copies.
        tasks.push(glib::spawn_future_local(async move {
            let transfer = async {
                let stream = request.await?;
                read_stream(stream, png, &limits).await
            };
            let result = glib::future_with_timeout(Duration::from_secs(3), transfer).await;
            let Some(panel) = weak.upgrade() else { return };
            if !panel.recording() || !panel.portal.active() {
                return;
            }
            panel.accept(added, result.unwrap_or(Err("Clipboard request timed out.")));
        }));
    }
}
