# Architecture decisions

1. Keep the 19 bootstrap members and resolver 3. Desktop and CLI consume core,
   which composes platform (Linux reads) with hardware (pure classification and
   capability types). Platform depends on hardware for the provider contract.
   Desktop also uses storage for appearance. Keep dependency arrows one-way.
   The CLI shares GIO for D-Bus but has no GTK or async runtime dependency.
   Discovery and monitoring work without either TuxDeck service.
2. Generic evidence survives failed OEM matching. Classify brand, series, model,
   board variant evidence and firmware separately. A board is not a retail SKU.
   Acer discovery may report WMI presence. Future control admission also requires
   PCI/USB and driver evidence, verified firmware, current permissions and no
   conflict. Never interpret a profile file as authorization.
3. Relm4 owns the window and receives worker results on GLib. Bind pages to
   snapshots, use native adaptive navigation and system appearance. Load future
   feature components on demand. Monitoring and power own subscriptions.
   Clipboard and productivity use session portals. Networking, audio and
   maintenance adapt existing services. Automation consumes typed events.
   Connect is an optional client of the same restricted use cases. Keep feature
   crates independent via core orchestration and narrow domain interfaces.
4. The [versioned IPC contracts](services.md) use GIO. The session agent
   observes service presence. Clients contact the system service directly
   so Polkit sees the real caller. The daemon links only GIO, IPC and
   security. It delegates the one generic control to logind. No root
   filesystem write, GTK dependency, OEM module or generic execution API.
5. Wayland does not promise global clipboard history, source app identity,
   window enumeration, display modes or unrestricted input. Probe portal
   versions and grants per session. GNOME, Plasma and wlroots backends differ.
   Hide global actions on denial, disable history if required exclusions cannot
   be enforced. Use compositor-specific adapters only with documented APIs.

## Acer discovery

The exact DMI pair selects an extra read-only probe. It cannot select a
writer. Linux gathers independent thermal, hwmon, LED, power supply and
CPU policy evidence in the existing discovery worker. The hardware crate
classifies reference matches separately from per-feature access. The core
report feeds both the CLI and the conditional Nitro page. The daemon and
its D-Bus schema are unchanged. Unknown models retain the generic provider.
