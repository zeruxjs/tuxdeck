# Desktop and background lifecycle

The desktop DEB contains two unprivileged executables for the user session.
The CLI is a separate on-demand tool. Hardware services remain optional.

- In fallback mode the GTK application owns its StatusNotifierItem and DBusMenu. It checks
  the watcher's host registration before intercepting close. Losing the
  watcher restores the window. The tray uses a dedicated session connection.
  Closing that connection removes the icon when Show on Top is disabled.
  Keep App Running requires a visible tray and overrides the saved icon
  preference. Quit exits the application and its tray.
  A session without an indicator host uses normal close behavior.
- The Rust worker starts at XDG login or session bus activation. A unique
  name prevents duplicate workers. It reads aggregate CPU and memory at
  five-second intervals only when enabled. The first CPU delta requires
  two samples. It retains one summary. The worker watches for removal of
  its executable and exits on session bus disconnect.
- The worker owns io.github.tuxdeck.Background1 at /io/github/tuxdeck/Background1.
  Summary takes no input and returns one plain string. It carries no clipboard data.
- Without integration the desktop owns clipboard capture, storage and UI. GSettings stores
  preferences only. The background service receives no clipboard data.
  Optional tray previews are described below.

## Session privacy

The worker checks the background preference before claiming its name
and exits on revocation. Login activation can start it briefly to check.
With background access off, the GUI runs the aggregate sampler on a worker
thread when enabled.
The GUI requests the summary to activate the service on opt-in.
Tray Quit releases the GUI name. Closing to tray retains it. Turning off
background operation leaves the optional hardware services unchanged.
The reminder is local to a GUI instance. Its Enable button changes only
the background permission. Dismissal is never stored as consent.

## GNOME Shell 50

A fresh installation during a running Wayland session can be absent from
the Shell registry until the next normal login. Keep GTK available and
check again at startup. Never force logout, restart the compositor or
request a Remote Desktop session on GNOME. GNOME 50 [rejects ReloadExtension](https://github.com/GNOME/gnome-shell/blob/50.0/js/ui/shellDBus.js)
and [scans extension directories at initialization](https://github.com/GNOME/gnome-shell/blob/50.0/js/ui/extensionSystem.js).


One system extension ships inside the DEB. No maintainer script edits
accounts. GTK checks the installed path through GetExtensionInfo before
requesting EnableExtension. A per-user first attempt flag prevents repeated
activation after a user disables it. A missing discovery record allows
a retry at next launch. Customization disables both the hooks and extension.

Shell owns io.github.tuxdeck.Integration1 while active. GTK uses presence
for routing only, replacing both fallback icons and ending focused capture.
Shell watches the desktop and worker names. The app menu invokes fixed
GTK actions. History requires the desktop or an enabled live worker.
The clipboard panel uses Mutter selection changes and St.Clipboard.
Eight concurrent bounded reads time out after three seconds. Shell retains
the only integrated history, expiring even pins on a monotonic deadline.
Locking can unload the extension and clear memory. Re-login after upgrades
or removal to discard previously loaded code.

## Clipboard fallback

History opt-in registers a second StatusNotifierItem with its own connection.
The panel can open a compact GTK picker without presenting the main window.
Its controls share the same history and privacy settings as the main page.
The current org.gnome.Shell session bus owner can request up to eight rows,
with pins first. Other hosts receive picker and settings actions only.
Text previews require a separate opt-in and are limited to 38 characters.
Private mode hides entries and prevents copying. The menu sends revision
updates directly to the shell. Placement and activation depend on the host.

Focused mode uses GTK clipboard offers and cancels reads on focus loss.
On other desktops the cross-app button opens a dedicated XDG portal connection. It creates a
RemoteDesktop session, selects zero devices, requests Clipboard and starts
the session with an interactive prompt. It never requests a screen stream
or saves a restore token. It rejects unexpected device grants, streams
or missing clipboard permission. Closing the private connection also ends
pending requests and sessions. Portal loss, cancellation and denial return
to focused mode. No shell extension is involved.

SelectionOwnerChanged events trigger SelectionRead only for supported
non-sensitive formats. Up to eight transfers may run at once with a
three-second deadline each. Both providers share the same content limits.
Order follows offer time. Rapid changes can replace an offer before the
portal serves it. Missed offers cannot be reconstructed. GIO provides
D-Bus and descriptor handling. The already locked futures-channel 0.3.34
(MIT or Apache-2.0) one-shot channel bridges each portal response to the
async request without polling or adding a new runtime.

New text copies are preferred. Optional PNG copies use at most eight slots
and 1 MiB each. The text limit defaults to 16 KiB with a 64 KiB maximum.
The history defaults to 20 entries, up to 100. Entries expire after 30
minutes by default. A ten-second sweep removes expired items, and opening
the history also prunes them. Pins resist count eviction but still expire.
The timer uses monotonic session time. No history is loaded on startup.
Private mode stops capture and hides existing entries. Disable clears
entries and pending transfers. Clearing history leaves the current desktop
clipboard and any other clipboard managers untouched.

## Manual verification pending

Check install, upgrade while disabled, sign-in, lock, private mode, icon handoff and cross-app copies on GNOME 50. Check fallback tray registration, reopen and Quit, a missing or restarted host,
worker availability across GUI exits and updates, and a second login.
Check portal refusal, Stop, revocation, and multiple copies in another
application while minimized. Confirm denied grants leave focus-only mode.
Use disposable text and PNGs for capture, recopy, duplicate, search, pin,
clear, oversized transfer and cancellation checks. Confirm private mode,
sensitive MIME hints, expiry, focus transitions, tray closure and Quit.
Do not use actual passwords. No compositor compatibility claim follows
from building the DEB.

## References

- [XDG Clipboard](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Clipboard.html)
- [XDG RemoteDesktop](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html)
- [StatusNotifierItem](https://specifications.freedesktop.org/status-notifier-item/latest/status-notifier-item.html)
- [Wayland clipboard selection](https://wayland.freedesktop.org/docs/html/apa.html)
- [Dieg0Js clipboard indicator](https://github.com/Dieg0Js/gnome-clipboard-indicator) for the minimal history workflow
- [Tudmotu clipboard indicator](https://github.com/Tudmotu/gnome-shell-extension-clipboard-indicator) for pins, search and privacy controls
