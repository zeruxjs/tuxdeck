//! Clipboard-only XDG portal session. No input, screen, restore token or persistence.
use gio::{
    glib::{
        Variant,
        variant::{Handle, ObjectPath},
    },
    prelude::*,
};
use std::{cell::RefCell, collections::BTreeMap};
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const REMOTE: &str = "org.freedesktop.portal.RemoteDesktop";
const CLIP: &str = "org.freedesktop.portal.Clipboard";
const FAILED: &str =
    "Clipboard portal unavailable or request rejected. Focus-only history is still available.";
type Options = BTreeMap<String, Variant>;
type Result<T> = std::result::Result<T, &'static str>;

/// Use a dedicated connection so cancellation also revokes pending requests.
struct Connection(gio::DBusConnection);
impl Drop for Connection {
    fn drop(&mut self) {
        self.0.close(gio::Cancellable::NONE, |_| {});
    }
}

pub struct Session {
    connection: Connection,
    path: ObjectPath,
    _subscriptions: Vec<gio::SignalSubscription>,
}

async fn request(
    bus: &gio::DBusConnection,
    method: &str,
    token: &str,
    params: Variant,
) -> Result<Options> {
    let unique = bus.unique_name().ok_or(FAILED)?;
    let sender = unique.trim_start_matches(':').replace('.', "_");
    let expected = format!("{PATH}/request/{sender}/{token}");
    let (tx, rx) = futures_channel::oneshot::channel();
    let pending = RefCell::new(Some(tx));
    // Subscribe before the method call. The portal may respond immediately.
    let _signal = bus.subscribe_to_signal(
        Some(PORTAL),
        Some("org.freedesktop.portal.Request"),
        Some("Response"),
        Some(&expected),
        None,
        gio::DBusSignalFlags::NONE,
        move |signal| {
            if let Some(tx) = pending.borrow_mut().take() {
                let _ = tx.send(signal.parameters.get::<(u32, Options)>());
            }
        },
    );
    let answer = bus
        .call_future(
            Some(PORTAL),
            PATH,
            REMOTE,
            method,
            Some(&params),
            None,
            gio::DBusCallFlags::NONE,
            5000,
        )
        .await
        .map_err(|_| FAILED)?;
    if !answer
        .get::<(ObjectPath,)>()
        .is_some_and(|(path,)| path.as_str() == expected)
    {
        return Err(FAILED);
    }
    let (status, results) = rx.await.map_err(|_| FAILED)?.ok_or(FAILED)?;
    match status {
        0 => Ok(results),
        1 => Err("Permission cancelled. Only focused copies are available."),
        _ => Err(FAILED),
    }
}

fn options(token: &str) -> Options {
    BTreeMap::from([("handle_token".into(), token.to_variant())])
}

impl Session {
    pub async fn open(
        offer: impl Fn(Vec<String>) + 'static,
        ended: impl Fn() + 'static,
    ) -> Result<Self> {
        let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").map_err(|_| FAILED)?;
        let connection = Connection(
            gio::DBusConnection::for_address_future(
                &address,
                gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                    | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
                None,
            )
            .await
            .map_err(|_| FAILED)?,
        );
        let bus = &connection.0;
        let mut create = options("td_create");
        create.insert("session_handle_token".into(), "td_clipboard".to_variant());
        let session = request(bus, "CreateSession", "td_create", (create,).to_variant()).await?;
        let path = ObjectPath::try_from(
            session
                .get("session_handle")
                .and_then(Variant::str)
                .ok_or(FAILED)?,
        )
        .map_err(|_| FAILED)?;
        let mut devices = options("td_devices");
        // Omitting types would request ALL devices. Never retry without this field.
        devices.insert("types".into(), 0u32.to_variant());
        request(
            bus,
            "SelectDevices",
            "td_devices",
            (&path, devices).to_variant(),
        )
        .await?;
        bus.call_future(
            Some(PORTAL),
            PATH,
            CLIP,
            "RequestClipboard",
            Some(&(&path, Options::new()).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            5000,
        )
        .await
        .map_err(|_| FAILED)?;
        let grant = request(
            bus,
            "Start",
            "td_start",
            (&path, "", options("td_start")).to_variant(),
        )
        .await?;
        if grant.get("devices").and_then(Variant::get::<u32>) != Some(0)
            || grant.contains_key("streams")
        {
            return Err("Unexpected screen or input permissions. Session closed.");
        }
        if grant
            .get("clipboard_enabled")
            .and_then(Variant::get::<bool>)
            != Some(true)
        {
            return Err(
                "Clipboard permission was not granted. Focus-only history is still available.",
            );
        }
        let handle = path.clone();
        let changes = bus.subscribe_to_signal(
            Some(PORTAL),
            Some(CLIP),
            Some("SelectionOwnerChanged"),
            Some(PATH),
            None,
            gio::DBusSignalFlags::NONE,
            move |event| {
                if event.parameters.size() > 65536 {
                    return;
                }
                let Some((session, params)) = event.parameters.get::<(ObjectPath, Options)>()
                else {
                    return;
                };
                if session != handle
                    || params
                        .get("session_is_owner")
                        .and_then(Variant::get::<bool>)
                        == Some(true)
                {
                    return;
                }
                if let Some(types) = params
                    .get("mime_types")
                    .and_then(Variant::get::<Vec<String>>)
                {
                    offer(types);
                }
            },
        );
        let ended = std::rc::Rc::new(ended);
        let closed = ended.clone();
        let revoked = bus.subscribe_to_signal(
            Some(PORTAL),
            Some("org.freedesktop.portal.Session"),
            Some("Closed"),
            Some(path.as_str()),
            None,
            gio::DBusSignalFlags::NONE,
            move |_| closed(),
        );
        let lost = bus.subscribe_to_signal(
            Some("org.freedesktop.DBus"),
            Some("org.freedesktop.DBus"),
            Some("NameOwnerChanged"),
            Some("/org/freedesktop/DBus"),
            Some(PORTAL),
            gio::DBusSignalFlags::NONE,
            move |_| ended(),
        );
        Ok(Self {
            connection,
            path,
            _subscriptions: vec![changes, revoked, lost],
        })
    }
    /// Open this offer immediately, before another copy changes the selection.
    pub fn read(&self, mime: &str) -> impl Future<Output = Result<gio::InputStream>> + use<> {
        let request = self.connection.0.call_with_unix_fd_list_future(
            Some(PORTAL),
            PATH,
            CLIP,
            "SelectionRead",
            Some(&(&self.path, mime).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            2000,
            None::<&gio::UnixFDList>,
        );
        async move {
            let failed = "Unable to read that clipboard offer.";
            let (response, fds) = request.await.map_err(|_| failed)?;
            let (Handle(index),) = response.get::<(Handle,)>().ok_or(failed)?;
            let fd = fds.ok_or(failed)?.get(index).map_err(|_| failed)?;
            Ok(gio::UnixInputStream::take_fd(fd).upcast())
        }
    }
}
