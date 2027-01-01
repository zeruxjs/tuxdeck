//! Local zone editing cannot trigger firmware writes.
use super::*;

pub(super) fn build(panel:&gtk::Box,rows:&mut Vec<gtk::Box>)->gtk::Box {
    let zones=column(8,"fan-group");
    panel.append(&zones);
    zones.append(&label("Static preview only. The current animation continues on the keyboard.","copy"));
    let Some(settings)=tuxdeck_clipboard::settings() else{return zones};
    for (i,title) in ["Zone 1 · Left","Zone 2 · Center left","Zone 3 · Center right","Zone 4 · Number pad"].iter().enumerate(){
        let key=format!("lighting-zone-{}",i+1);
        let dialog=gtk::ColorDialog::new();
        dialog.set_with_alpha(false);
        dialog.set_title(tr(title));
        let color=gtk::ColorDialogButton::new(Some(dialog));
        color.set_size_request(80,44);
        settings.bind(&key,&color,"rgba")
            .mapping(|v,_|gtk::gdk::RGBA::parse(v.str()?).ok().map(|c|c.to_value()))
            .set_mapping(|v,_|{
                let c=v.get::<gtk::gdk::RGBA>().ok()?;
                let [r,g,b]=[c.red(),c.green(),c.blue()].map(|v|(255.*v).round() as u8);
                Some(format!("#{r:02x}{g:02x}{b:02x}").to_variant())
            }).build();
        let enabled=gtk::Switch::builder().valign(gtk::Align::Center).build();
        enabled.update_property(&[gtk::accessible::Property::Label(tr(title))]);
        settings.bind(&format!("{key}-on"),&enabled,"active").build();
        enabled.bind_property("active",&color,"sensitive").sync_create().build();
        let row=background::setting(&zones,title,"Preview color",&color);
        row.append(&enabled);
        rows.push(row);
    }
    zones
}
