//! Shared per-user settings. Clipboard payloads never cross this interface.

pub const BUS: &str = "io.github.tuxdeck.Background1";
pub const PATH: &str = "/io/github/tuxdeck/Background1";
pub const XML: &str = r#"<node><interface name="io.github.tuxdeck.Background1">
<method name="Summary"><arg type="s" direction="out"/></method>
</interface></node>"#;
pub fn settings() -> Option<gio::Settings> {
    let source = gio::SettingsSchemaSource::default()?;
    let schema = source.lookup(BUS, true)?;
    if !schema.has_key("integration-status") {
        return None;
    }
    Some(gio::Settings::new_full(
        &schema,
        gio::SettingsBackend::NONE,
        None,
    ))
}

mod history;
pub use history::{Content, History, Limits};

pub mod portal;
