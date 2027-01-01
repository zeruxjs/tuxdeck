use super::*;

type Lines = &'static [(&'static str, &'static str)];
const PACKAGES: Lines = include!(concat!(env!("OUT_DIR"), "/packages.rs"));
const TERMS: Lines = include!(concat!(env!("OUT_DIR"), "/terms.rs"));
const PRIVACY: Lines = include!(concat!(env!("OUT_DIR"), "/privacy.rs"));

fn document(parent: &gtk::Window, title: &str, blocks: Lines) {
    let popup = gtk::Window::builder()
        .title(tr(title))
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .default_width(parent.width().clamp(220, 510))
        .default_height(parent.height().clamp(160, 540))
        .css_classes(["deck"])
        .build();
    let body = column(12, "paper");
    for &(class, text) in blocks {
        let line = label(text, class);
        line.set_selectable(true);
        body.append(&line);
    }
    let close = gtk::Button::builder()
        .label(tr("Done"))
        .css_classes(["action-deck"])
        .build();
    let weak = popup.downgrade();
    close.connect_clicked(move |_| {
        if let Some(window) = weak.upgrade() {
            window.close();
        }
    });
    let layout = column(12, "document");
    layout.append(&scroll(&body));
    layout.append(&close);
    popup.set_child(Some(&layout));
    popup.present();
}

fn detail(parent: &gtk::Box, name: &str, value: &str) {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let key = label(name, "copy");
    key.set_hexpand(true);
    line.append(&key);
    let value = label(value, "value");
    value.set_selectable(true);
    line.append(&value);
    parent.append(&line);
}
pub(super) fn render(parent: &gtk::Box) {
    let body = column(14, "sheet");
    let hero = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    hero.add_css_class("hero");
    hero.append(&logo(64));
    let text = column(4, "identity");
    text.append(&label("TuxDeck", "headline"));
    text.append(&label(
        concat!("Linux desktop  /  v", env!("CARGO_PKG_VERSION")),
        "value",
    ));
    hero.append(&text);
    body.append(&hero);
    let build = card(&body, "Build details");
    detail(&build, "Language", "Rust · Edition 2024");
    detail(
        &build,
        "Compiler",
        env!("RUST_VERSION")
            .split_whitespace()
            .nth(1)
            .unwrap_or("Unknown"),
    );
    detail(&build, "Architecture", env::consts::ARCH);
    let packages = gtk::Expander::builder().label(tr("Rust packages")).build();
    let list = column(8, "versions");
    for &(name, version) in PACKAGES {
        detail(&list, name, version);
    }
    packages.set_child(Some(&list));
    build.append(&packages);
    let project = card(&body, "Project & community");
    project.append(&label(
        "The desktop, CLI and services are open source under the MIT License. You can build, rename and share your own edition. The separate Nitro kernel driver uses GPL-2.0-only.",
        "copy",
    ));
    let license = gtk::Button::builder()
        .label(tr("Read MIT License"))
        .halign(gtk::Align::Start)
        .css_classes(["action-deck"])
        .build();
    license.connect_clicked(|button| {
        if let Some(parent) = button.root().and_downcast::<gtk::Window>() {
            document(
                &parent,
                "MIT License",
                &[("copy", include_str!("../../../LICENSE"))],
            );
        }
    });
    project.append(&license);
    for (title, path) in [
        ("Source code", ""),
        ("Contribution guide", "/blob/master/CONTRIBUTING.md"),
        ("Report an issue", "/issues"),
        ("Documentation", "/blob/master/README.md"),
        ("Development roadmap", "/blob/master/docs/ROADMAP.md"),
    ] {
        let url = format!("https://github.com/zeruxjs/tuxdeck{path}");
        let link = gtk::LinkButton::with_label(&url, tr(title));
        link.set_halign(gtk::Align::Start);
        link.set_tooltip_text(Some(&url));
        project.append(&link);
    }
    let access = card(&body, "Permissions");
    access.append(&label("TuxDeck runs as your user in a Wayland session. The package registers the desktop and a separate user worker at login. CPU and memory monitoring and clipboard history are opt-in. The bundled GNOME integration can capture across apps and keep history in Shell memory after Quit with Background Process on. Control both under Customization.","copy"));
    access.append(&label("Its Polkit rule allows any app run by an active local sudo-group user to request enrolled panel brightness changes without a password. Other actions follow system policy.","copy"));
    let legal = card(&body, "Terms & privacy");
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    actions.set_halign(gtk::Align::Start);
    for (title, blocks) in [("Terms", TERMS), ("Privacy", PRIVACY)] {
        let button = gtk::Button::builder()
            .label(tr(title))
            .css_classes(["action-deck"])
            .build();
        button.connect_clicked(move |button| {
            if let Some(parent) = button.root().and_downcast::<gtk::Window>() {
                document(&parent, title, blocks);
            }
        });
        actions.append(&button);
    }
    legal.append(&actions);
    package::removal(&card(&body, "Uninstall TuxDeck"));
    parent.append(&scroll(&body));
}
