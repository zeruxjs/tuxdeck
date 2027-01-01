//! The installed desktop can request removal of its own fixed Debian package.
use super::*;
use gtk::gio;
use std::ffi::OsStr;

pub(super) fn removal(body: &gtk::Box) {
    let installed = env::current_exe()
        .is_ok_and(|path| path == std::path::Path::new("/usr/libexec/tuxdeck-desktop"));
    let row = label(
        if installed {
            "Remove the desktop, CLI, GNOME integration, session worker and login entries. Sign out to unload Shell code. Personal settings, services and drivers stay on this device."
        } else {
            "You are running a development build. Open the installed application to remove its desktop package."
        },
        "copy",
    );
    body.append(&row);
    if !installed {
        return;
    }
    let button = gtk::Button::builder()
        .label(tr("Uninstall TuxDeck…"))
        .halign(gtk::Align::Start)
        .css_classes(["remove-deck"])
        .build();
    body.append(&button);
    let weak = row.downgrade();
    let action = button.downgrade();
    button.connect_clicked(move |button| {
        let Some(window) = button.root().and_downcast::<gtk::Window>() else { return };
        let dialog = adw::MessageDialog::new(
            Some(&window),
            Some(tr("Uninstall TuxDeck?")),
            Some(tr("This removes the desktop app, CLI, background worker, login startup and password-free brightness rule. Your preferences, services and sensor driver will remain. Administrator approval is required.")),
        );
        dialog.add_response("cancel", tr("Cancel"));
        dialog.add_response("remove", tr("Uninstall"));
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
        let weak = weak.clone();
        let action = action.clone();
        dialog.connect_response(Some("remove"), move |_, _| {
            let Some(row) = weak.upgrade() else { return };
            let Some(window) = row.root().and_downcast::<gtk::Window>() else { return };
            let Some(action) = action.upgrade() else { return };
            action.set_sensitive(false);
            row.set_label(tr("Waiting for administrator approval…"));
            gtk::glib::spawn_future_local(async move {
                match uninstall().await {
                    Ok(()) => {if let Some(app) = window.application() {app.quit();}},
                    Err(error) => {
                        eprintln!("event=uninstall_failed error={error}");
                        row.set_label(tr("Removal was cancelled or failed. Check the package manager and try again."));
                        action.set_sensitive(true);
                    }
                }
            });
        });
        dialog.present();
    });
}

async fn uninstall() -> Result<(), gtk::glib::Error> {
    let args = [
        "/usr/bin/pkexec",
        "--disable-internal-agent",
        "/usr/bin/dpkg",
        "--purge",
        "tuxdeck",
    ];
    let child = gio::Subprocess::newv(&args.map(OsStr::new), gio::SubprocessFlags::NONE)?;
    child.wait_check_future().await
}
