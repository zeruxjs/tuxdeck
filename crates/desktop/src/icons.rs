//! Bundled 24-unit line icons for consistent navigation across desktop themes.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Dashboard,
    Fan,
    Keyboard,
    Sun,
    Settings,
    Customize,
    Clipboard,
    Create,
    Join,
    About,
}

impl Icon {
    fn path(self) -> &'static str {
        match self {
            Self::Dashboard => "M3 3h7v10H3z M14 3h7v6h-7z M3 17h7v4H3z M14 13h7v8h-7z",
            Self::Fan => {
                "M14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0 M10 10C1 1 20 0 14 8 M14 10C23 1 24 20 16 14 M14 14C23 23 4 24 10 16 M10 14C1 23 0 4 8 10"
            }
            Self::Keyboard => {
                "M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2z M6 9h.1 M10 9h.1 M14 9h.1 M18 9h.1 M6 12h.1 M10 12h.1 M14 12h.1 M18 12h.1 M8 15h8"
            }
            Self::Sun => {
                "M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0 M12 2v2 M12 20v2 M2 12h2 M20 12h2 M5 5l1.5 1.5 M17.5 17.5L19 19 M5 19l1.5-1.5 M17.5 6.5L19 5"
            }
            Self::Settings => {
                "M10 2h4l.6 2.5 2 .9 2.2-1.1 2 3.4-2 1.7.4 2.6-.4 2.6 2 1.7-2 3.4-2.2-1.1-2 .9L14 22h-4l-.6-2.5-2-.9-2.2 1.1-2-3.4 2-1.7L4.8 12l.4-2.6-2-1.7 2-3.4 2.2 1.1 2-.9z M15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0"
            }
            Self::Customize => {
                "M3 7h4 M13 7h8 M3 17h9 M18 17h3 M13 7a3 3 0 1 1-6 0 3 3 0 1 1 6 0 M18 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0"
            }
            Self::Clipboard => "M8 5H5v16h14V5h-3 M8 3h8v4H8z M9 12h6 M9 16h4",
            Self::Create => "M12 16H3V4h16v6 M6 20h6 M9 16v4 M18 13v8 M14 17h8",
            Self::Join => "M13 4h7v16h-7 M3 12h12 M10 7l5 5-5 5",
            Self::About => "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0 M12 7h.01 M11 11h1v6 M10 17h4",
        }
    }
    pub(super) fn image(self) -> gtk::Image {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24"><path d="{}" fill="none" stroke="#169c80" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
            self.path()
        );
        let stream = gtk::gio::MemoryInputStream::from_bytes(&gtk::glib::Bytes::from_owned(
            svg.into_bytes(),
        ));
        let image = gtk::Image::new();
        if let Ok(pix) = gtk::gdk_pixbuf::Pixbuf::from_stream(&stream, gtk::gio::Cancellable::NONE)
        {
            image.set_paintable(Some(&gtk::gdk::Texture::for_pixbuf(&pix)));
        } else {
            image.set_icon_name(Some("image-missing-symbolic"));
        }
        image.set_pixel_size(20);
        image
    }
}
