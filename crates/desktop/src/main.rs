mod language;
use language::tr;
mod background;
mod fans;
mod history;
mod icons;
mod integration;
mod lighting;
mod tray;
use icons::Icon;
mod about;
mod customization;
mod package;
use relm4::{ComponentParts, ComponentSender, RelmApp, SimpleComponent, adw, adw::prelude::*, gtk};
use std::{env, fs, process::ExitCode};

const APP_ID: &str = "io.github.tuxdeck.TuxDeck";
const APP_ICON: &str = "tuxdeck";
const CLIPBOARD_ICON: &str = "tuxdeck-clipboard";
const CUSTOM: &str = "Customization";
const ABOUT: &str = "About TuxDeck";
const SETTINGS: &[(&str, Icon, &str)] = &[
    (
        CUSTOM,
        Icon::Customize,
        "Appearance, animations, tray, background process and privacy",
    ),
    (
        "Clipboard",
        Icon::Clipboard,
        "History, privacy, images and retention",
    ),
    ("Create a device group", Icon::Create, "In development"),
    ("Join a device group", Icon::Join, "In development"),
    (
        ABOUT,
        Icon::About,
        "Version, license, source code, contributions, privacy and uninstall",
    ),
];

fn directory(parent: &gtk::Box, stack: &gtk::Stack) {
    let body = column(12, "sheet");
    let search = gtk::SearchEntry::builder()
        .placeholder_text(tr("Search settings"))
        .build();
    language::bind(&search, "placeholder-text", "Search settings");
    let weak = search.downgrade();
    language::on_change(&search, move || {
        if let Some(field) = weak.upgrade() {
            field.emit_by_name::<()>("search-changed", &[]);
        }
    });
    body.append(&search);
    let mut entries = Vec::new();
    for &(name, icon, description) in SETTINGS {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.append(&icon.image());
        let text = column(4, "directory-text");
        text.set_hexpand(true);
        text.append(&label(name, "section"));
        text.append(&label(description, "copy"));
        row.append(&text);
        row.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        let button = gtk::Button::builder()
            .child(&row)
            .css_classes(["directory-item"])
            .build();
        let weak = stack.downgrade();
        button.connect_clicked(move |_| {
            if let Some(stack) = weak.upgrade() {
                stack.set_visible_child_name(name);
            }
        });
        body.append(&button);
        entries.push((name, description, button));
    }
    let empty = label("No matching settings. Try another search.", "copy");
    empty.set_visible(false);
    body.append(&empty);
    search.connect_search_changed(move |field| {
        let query = field.text().trim().to_lowercase();
        let mut found = false;
        for (name, description, button) in &entries {
            let terms =
                format!("{name} {description} {} {}", tr(name), tr(description)).to_lowercase();
            let show = query.split_whitespace().all(|part| terms.contains(part));
            found |= show;
            button.set_visible(show);
        }
        empty.set_visible(!found);
    });
    parent.append(&scroll(&body));
}

struct App;
impl SimpleComponent for App {
    type Init = ();
    type Input = ();
    type Output = ();
    type Root = adw::ApplicationWindow;
    type Widgets = ();
    fn init_root() -> Self::Root {
        adw::ApplicationWindow::builder()
            .title(tr("TuxDeck"))
            .icon_name(APP_ICON)
            .default_width(1030)
            .default_height(740)
            .width_request(240)
            .height_request(180)
            .build()
    }
    fn init(_: (), root: Self::Root, _: ComponentSender<Self>) -> ComponentParts<Self> {
        shell(&root);
        ComponentParts {
            model: App,
            widgets: (),
        }
    }
}

fn column(gap: i32, class: &str) -> gtk::Box {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, gap);
    widget.add_css_class(class);
    widget
}
fn label(text: &str, class: &str) -> gtk::Label {
    let result = plain_label(tr(text), class);
    language::bind(&result, "label", text);
    result
}
fn plain_label(text: &str, class: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .xalign(0.)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .css_classes([class])
        .build()
}
fn scroll(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .child(child)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build()
}
fn logo(size: i32) -> gtk::Picture {
    let data = gtk::glib::Bytes::from_static(include_bytes!("../../../assets/icons/tuxdeck.svg"));
    let stream = gtk::gio::MemoryInputStream::from_bytes(&data);
    let image = gtk::Picture::new();
    if let Ok(pix) = gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(
        &stream,
        size,
        size,
        true,
        gtk::gio::Cancellable::NONE,
    ) {
        image.set_paintable(Some(&gtk::gdk::Texture::for_pixbuf(&pix)));
    }
    image.set_size_request(size, size);
    image
}
fn expanded_only(compact: &gtk::ToggleButton, widget: &impl IsA<gtk::Widget>) {
    compact
        .bind_property("active", widget, "visible")
        .invert_boolean()
        .sync_create()
        .build();
}
fn nav_button(title: &str, icon: Icon, compact: &gtk::ToggleButton) -> gtk::Button {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let glyph = icon.image();
    row.append(&glyph);
    let text = label(title, "nav-text");
    expanded_only(compact, &text);
    row.append(&text);
    compact
        .bind_property("active", &glyph, "hexpand")
        .sync_create()
        .build();
    let button = gtk::Button::builder()
        .tooltip_text(tr(title))
        .child(&row)
        .hexpand(true)
        .css_classes(["route"])
        .build();
    language::bind(&button, "tooltip-text", title);
    button.update_property(&[gtk::accessible::Property::Label(tr(title))]);
    button.connect_tooltip_text_notify(|b| {
        if let Some(name) = b.tooltip_text() {
            b.update_property(&[gtk::accessible::Property::Label(&name)]);
        }
    });
    button
}
struct Navigation<'a> {
    history: std::cell::RefCell<Option<std::rc::Rc<history::Panel>>>,
    compact: &'a gtk::ToggleButton,
    stack: &'a gtk::Stack,
    split: &'a adw::OverlaySplitView,
}
impl Navigation<'_> {
    fn page(&self, parent: &gtk::Box, title: &'static str, icon: Icon) -> gtk::Button {
        let button = nav_button(title, icon, self.compact);
        parent.append(&button);
        let content = column(0, "canvas");
        if title == fans::TITLE {
            fans::install(&button, &content);
        } else if title == "Keyboard Backlit" {
            lighting::install(&content);
        } else if title == "Clipboard" {
            self.history.replace(background::clipboard(&content));
        } else if title == "Dashboard" {
            background::dashboard(&content);
        } else if title == "Settings" {
            directory(&content, self.stack);
        } else if title == ABOUT {
            about::render(&content);
        } else if title == CUSTOM {
            customization::render(&content);
        }
        self.stack.add_named(&content, Some(title));
        let stack = self.stack.clone();
        let split = self.split.downgrade();
        button.connect_clicked(move |_| {
            stack.set_visible_child_name(title);
            if let Some(view) = split.upgrade()
                && view.is_collapsed()
            {
                view.set_show_sidebar(false);
            }
        });
        if self.stack.visible_child_name().as_deref() == Some(title) {
            button.add_css_class("current");
        }
        let weak = button.downgrade();
        self.stack.connect_visible_child_name_notify(move |stack| {
            if let Some(button) = weak.upgrade() {
                if stack.visible_child_name().as_deref() == Some(title) {
                    button.add_css_class("current");
                } else {
                    button.remove_css_class("current");
                }
            }
        });
        button
    }
    fn group(
        &self,
        footer: &gtk::Box,
        menu: &gtk::ScrolledWindow,
        list: &gtk::Box,
        title: &'static str,
        icon: Icon,
        has_page: bool,
    ) -> gtk::Box {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        footer.append(&row);
        self.compact.connect_active_notify({
            let row = row.downgrade();
            move |button| {
                if let Some(row) = row.upgrade() {
                    row.set_orientation(if button.is_active() {
                        gtk::Orientation::Vertical
                    } else {
                        gtk::Orientation::Horizontal
                    });
                }
            }
        });
        let children = column(3, "branches");
        let reveal = gtk::Revealer::builder()
            .child(&children)
            .transition_duration(140)
            .build();
        list.append(&reveal);
        let adjustment = menu.vadjustment();
        reveal.connect_child_revealed_notify(move |panel| {
            if panel.is_child_revealed() {
                let first = adjustment.upper() - f64::from(panel.height());
                adjustment.set_value(first.max(0.));
            }
        });
        let toggle = gtk::ToggleButton::builder()
            .icon_name("pan-up-symbolic")
            .tooltip_text(tr("Show or hide settings pages"))
            .css_classes(["route"])
            .build();
        let main = if has_page {
            self.page(&row, title, icon)
        } else {
            let button = nav_button(title, icon, self.compact);
            row.append(&button);
            button
        };
        if !has_page {
            let control = toggle.clone();
            main.connect_clicked(move |_| control.set_active(!control.is_active()));
        }
        toggle.connect_toggled(move |b| {
            reveal.set_reveal_child(b.is_active());
            b.set_icon_name(if b.is_active() {
                "pan-down-symbolic"
            } else {
                "pan-up-symbolic"
            });
        });
        row.prepend(&toggle);
        let weak_main = main.downgrade();
        let weak_toggle = toggle.downgrade();
        self.compact.connect_active_notify(move |button| {
            if let (Some(main), Some(toggle)) = (weak_main.upgrade(), weak_toggle.upgrade())
                && let Some(row) = main.parent().and_downcast::<gtk::Box>()
            {
                row.reorder_child_after(
                    &toggle,
                    if button.is_active() {
                        None
                    } else {
                        Some(&main)
                    },
                );
            }
        });
        row.reorder_child_after(&toggle, Some(&main));
        children
    }
}
// Respond to the space left after navigation, including a manually hidden sidebar.
fn sheet(parent: &gtk::Box, body: &gtk::Box, rows: &[&gtk::Box]) {
    responsive_sheet(parent, body, rows);
}
fn responsive_sheet(parent: &gtk::Box, body: &gtk::Box, rows: &[&gtk::Box]) -> adw::Breakpoint {
    let bin = adw::BreakpointBin::builder()
        .child(&scroll(body))
        .vexpand(true)
        .build();
    let compact = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        520.,
        adw::LengthUnit::Sp,
    ));
    for row in rows {
        compact.add_setter(
            *row,
            "orientation",
            Some(&gtk::Orientation::Vertical.to_value()),
        );
    }
    bin.add_breakpoint(compact.clone());
    parent.append(&bin);
    compact
}
fn card(parent: &gtk::Box, heading: &str) -> gtk::Box {
    let block = column(12, "panel");
    block.append(&label(heading, "section"));
    parent.append(&block);
    block
}
fn app_menu(
    root: &adw::ApplicationWindow,
    stack: &gtk::Stack,
    split: &adw::OverlaySplitView,
) -> gtk::MenuButton {
    let actions = gtk::gio::SimpleActionGroup::new();
    let about = gtk::gio::SimpleAction::new("about", None);
    let pages = stack.downgrade();
    let view = split.downgrade();
    about.connect_activate(move |_, _| {
        if let Some(stack) = pages.upgrade() {
            stack.set_visible_child_name(ABOUT);
        }
        if let Some(split) = view.upgrade()
            && split.is_collapsed()
        {
            split.set_show_sidebar(false);
        }
    });
    actions.add_action(&about);
    let quit = gtk::gio::SimpleAction::new("quit", None);
    let window = root.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = window.upgrade().and_then(|w| w.application()) {
            app.quit();
        }
    });
    actions.add_action(&quit);
    root.insert_action_group("deck", Some(&actions));
    if let Some(app) = gtk::gio::Application::default().and_downcast::<gtk::Application>() {
        app.set_accels_for_action("deck.quit", &["<Control>q"]);
    }
    let model = gtk::gio::Menu::new();
    let populate = |model: &gtk::gio::Menu| {
        model.remove_all();
        model.append(Some(tr(ABOUT)), Some("deck.about"));
        model.append(Some(tr("Quit TuxDeck")), Some("deck.quit"));
    };
    populate(&model);
    let menu = model.downgrade();
    language::on_change(root, move || {
        if let Some(m) = menu.upgrade() {
            populate(&m)
        }
    });
    let child = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    child.append(&logo(25));
    child.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
    gtk::MenuButton::builder()
        .child(&child)
        .menu_model(&model)
        .tooltip_text(tr("TuxDeck menu · About and Quit"))
        .css_classes(["app-menu"])
        .build()
}
fn shell(root: &adw::ApplicationWindow) -> gtk::Stack {
    let css = gtk::CssProvider::new();
    let style = adw::StyleManager::default();
    let palette = css.clone();
    let refresh = move |style: &adw::StyleManager| {
        let colors = if style.is_dark() {
            include_str!("dark.css")
        } else {
            include_str!("light.css")
        };
        palette.load_from_string(&format!("{colors}\n{}", include_str!("deck.css")));
    };
    refresh(&style);
    style.connect_dark_notify(refresh);
    gtk::style_context_add_provider_for_display(
        &gtk::prelude::WidgetExt::display(root),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    root.add_css_class("deck");
    let stack = gtk::Stack::builder().vexpand(true).build();
    let compact = gtk::ToggleButton::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text(tr("Collapse sidebar"))
        .css_classes(["route"])
        .build();
    let sidebar = column(0, "rail");
    let rail = column(5, "routes");
    let brand = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    brand.append(&logo(36));
    let name = label("TuxDeck", "brand");
    expanded_only(&compact, &name);
    brand.append(&name);
    brand.set_halign(gtk::Align::Center);
    rail.append(&brand);
    let menu = scroll(&rail);
    sidebar.append(&menu);
    let footer = column(0, "rail-footer");
    sidebar.append(&footer);
    let split = adw::OverlaySplitView::builder()
        .sidebar(&sidebar)
        .content(&stack)
        .min_sidebar_width(208.)
        .sidebar_width_fraction(0.32)
        .max_sidebar_width(265.)
        .vexpand(true)
        .build();
    let weak_split = split.downgrade();
    compact.connect_active_notify(move |button| {
        let Some(split) = weak_split.upgrade() else {
            return;
        };
        if button.is_active() {
            sidebar.add_css_class("mini");
            split.set_min_sidebar_width(68.);
            split.set_max_sidebar_width(68.);
            button.set_tooltip_text(Some(tr("Expand sidebar")));
        } else {
            sidebar.remove_css_class("mini");
            split.set_max_sidebar_width(265.);
            split.set_min_sidebar_width(208.);
            button.set_tooltip_text(Some(tr("Collapse sidebar")));
        }
    });
    let nav = Navigation {
        history: Default::default(),
        compact: &compact,
        stack: &stack,
        split: &split,
    };
    for (section, pages) in [
        ("OVERVIEW", &[("Dashboard", Icon::Dashboard)][..]),
        (
            "HARDWARE",
            &[
                (fans::TITLE, Icon::Fan),
                ("Keyboard Backlit", Icon::Keyboard),
                ("Brightness", Icon::Sun),
            ][..],
        ),
    ] {
        let heading = label(section, "eyebrow");
        expanded_only(&compact, &heading);
        rail.append(&heading);
        for &(title, icon) in pages {
            nav.page(&rail, title, icon);
        }
    }
    let spacer = column(0, "rail-gap");
    spacer.set_vexpand(true);
    rail.append(&spacer);
    let sub = nav.group(&footer, &menu, &rail, "Settings", Icon::Settings, true);
    for &(name, icon, _) in SETTINGS {
        nav.page(&sub, name, icon);
    }
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    bar.add_css_class("topline");
    bar.append(&gtk::WindowControls::new(gtk::PackType::Start));
    let toggle = gtk::ToggleButton::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text(tr("Show navigation"))
        .css_classes(["route"])
        .build();
    split
        .bind_property("show-sidebar", &toggle, "active")
        .bidirectional()
        .sync_create()
        .build();
    toggle.set_visible(false);
    bar.append(&toggle);
    bar.append(&compact);
    bar.append(&app_menu(root, &stack, &split));
    let title = plain_label(tr("Dashboard"), "bar-title");
    title.set_hexpand(true);
    title.set_lines(1);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let caption = title.clone();
    stack.connect_visible_child_name_notify(move |stack| {
        if let Some(page) = stack.visible_child_name() {
            gtk::gio::Settings::unbind(&caption, "label");
            caption.set_label(tr(&page));
            language::bind(&caption, "label", &page);
        }
    });
    bar.append(&title);
    bar.append(&gtk::WindowControls::new(gtk::PackType::End));
    let handle = gtk::WindowHandle::new();
    handle.set_child(Some(&bar));
    let layout = column(0, "frame-deck");
    layout.append(&handle);
    background::notice(&layout, false);
    if integration::gnome() {
        background::notice(&layout, true);
    }
    layout.append(&split);
    root.set_content(Some(&layout));
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        720.,
        adw::LengthUnit::Sp,
    ));
    narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
    narrow.add_setter(&split, "show-sidebar", Some(&false.to_value()));
    narrow.add_setter(&compact, "active", Some(&false.to_value()));
    narrow.add_setter(&compact, "visible", Some(&false.to_value()));
    narrow.add_setter(&toggle, "visible", Some(&true.to_value()));
    root.add_breakpoint(narrow);
    tray::install(root, &stack, nav.history.into_inner());
    stack
}
fn main() -> ExitCode {
    // Check real, effective, saved and filesystem UID before initializing GTK.
    let allowed = fs::read_to_string("/proc/self/status").is_ok_and(|s| non_root(&s));
    if !allowed
        || env::var("XDG_SESSION_TYPE").as_deref() != Ok("wayland")
        || env::var_os("WAYLAND_DISPLAY").is_none_or(|s| s.is_empty())
    {
        eprintln!("TuxDeck requires a non-root Wayland session.");
        return ExitCode::FAILURE;
    }
    gtk::gdk::set_allowed_backends("wayland");
    RelmApp::new(APP_ID).run::<App>(());
    gtk::gio::Settings::sync();
    ExitCode::SUCCESS
}

fn non_root(status: &str) -> bool {
    let Some(ids) = status.lines().find_map(|l| l.strip_prefix("Uid:")) else {
        return false;
    };
    let mut ids = ids.split_whitespace();
    (0..4).all(|_| {
        ids.next()
            .is_some_and(|s| s.parse::<u32>().is_ok_and(|id| id > 0))
    }) && ids.next().is_none()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fail_closed() {
        assert!(non_root("Uid: 1000 1000 1000 1000"));
        for line in ["", "Uid: 1", "Uid: 1000 0 0 1000", "Uid: x 1 1 1"] {
            assert!(!non_root(line));
        }
    }
}

#[cfg(test)]
mod wayland;
