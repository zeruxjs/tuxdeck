//! Real GIO method signatures on a private bus, with no route to system UPower.
use super::*;
use std::{
    cell::Cell,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    rc::Rc,
};

struct Private(Child);
impl Drop for Private {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn keyboard_and_charge_transactions() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut daemon = Private(
        Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut address = String::new();
    BufReader::new(daemon.0.stdout.take().ok_or("missing address")?).read_line(&mut address)?;
    let connect = || {
        DBusConnection::for_address_sync(
            address.trim(),
            gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
            None,
            gio::Cancellable::NONE,
        )
    };
    let service = connect()?;
    let client = connect()?;
    tuxdeck_ipc::claim(&service, POWER)?;
    let xml = gio::DBusNodeInfo::for_xml(
        r#"<node>
      <interface name="org.freedesktop.UPower">
        <method name="EnumerateKbdBacklights"><arg type="ao" direction="out"/></method>
        <method name="EnumerateDevices"><arg type="ao" direction="out"/></method>
      </interface>
      <interface name="org.freedesktop.UPower.KbdBacklight">
        <method name="GetBrightness"><arg type="i" direction="out"/></method>
        <method name="GetMaxBrightness"><arg type="i" direction="out"/></method>
        <method name="SetBrightness"><arg type="i" direction="in"/></method>
      </interface>
      <interface name="org.freedesktop.UPower.Device">
        <property name="PowerSupply" type="b" access="read"/>
        <property name="ChargeThresholdSupported" type="b" access="read"/>
        <property name="ChargeThresholdEnabled" type="b" access="read"/>
        <method name="EnableChargeThreshold"><arg type="b" direction="in"/></method>
      </interface>
    </node>"#,
    )?;
    let keyboard = ObjectPath::try_from("/org/freedesktop/UPower/KbdBacklight")?;
    let battery = ObjectPath::try_from("/org/freedesktop/UPower/devices/battery_BAT1")?;
    let level = Cell::new(1_i32);
    service
        .register_object(
            &keyboard,
            &xml.lookup_interface(KEYBOARD).ok_or("keyboard")?,
        )
        .method_call(move |_, _, _, _, method, args, call| {
            let reply = match method {
                "GetBrightness" => (level.get(),).to_variant(),
                "GetMaxBrightness" => (3_i32,).to_variant(),
                _ => {
                    // Level 3 deliberately acknowledges without changing to test readback.
                    if let Some((n,)) = args.get::<(i32,)>()
                        && n != 3
                    {
                        level.set(n);
                    }
                    ().to_variant()
                }
            };
            call.return_value(Some(&reply));
        })
        .build()?;
    let enabled = Rc::new(Cell::new(false));
    let flag = enabled.clone();
    service
        .register_object(&battery, &xml.lookup_interface(DEVICE).ok_or("device")?)
        .property(move |_, _, _, _, key| {
            (key != "ChargeThresholdEnabled" || flag.get()).to_variant()
        })
        .method_call(move |_, _, _, _, _, args, call| {
            if let Some((value,)) = args.get::<(bool,)>() {
                enabled.set(value);
            }
            call.return_value(None);
        })
        .build()?;
    service
        .register_object(ROOT, &xml.lookup_interface(POWER).ok_or("power")?)
        .method_call(move |_, _, _, _, method, _, call| {
            let path = if method == "EnumerateDevices" {
                battery.clone()
            } else {
                keyboard.clone()
            };
            call.return_value(Some(&(vec![path],).to_variant()));
        })
        .build()?;
    gio::glib::MainContext::default()
        .block_on(async move {
            gio::spawn_blocking(move || -> Result<()> {
                let first = read(&client, Control::Keyboard)?;
                assert_eq!(first.current, 1);
                assert_eq!(change(&client, &first, 4), Err(Error::Invalid));
                let updated = change(&client, &first, 2)?;
                assert_eq!(change(&client, &first, 0), Err(Error::Changed));
                assert_eq!(change(&client, &updated, 3), Err(Error::Unconfirmed));
                let off = read(&client, Control::ChargeLimit)?;
                assert_eq!(off.current, 0);
                let on = change(&client, &off, 1)?;
                assert_eq!(change(&client, &on, 0)?, off);
                Ok(())
            })
            .await
        })
        .map_err(|_| "client failed")??;
    Ok(())
}
