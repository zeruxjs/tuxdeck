# Architecture decisions

1. Keep the 19 bootstrap members and resolver 3. Desktop and CLI consume core,
   which composes platform (Linux reads) with hardware (pure classification and
   capability types). Platform depends on hardware for the provider contract.
   Desktop also uses storage for appearance. Keep dependency arrows one-way.
   No GUI, runtime, or optional service dependencies in the diagnostic CLI.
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
4. Planned IPC crate holds versioned signatures and errors only. Session agent
   owns io.github.tuxdeck.Session1 at /io/github/tuxdeck/Session1 on the user bus
   with GetFeatures() → as and FeaturesChanged(). System daemon owns
   io.github.tuxdeck.Hardware1 at /io/github/tuxdeck/Hardware1 on the system bus.
   Candidate SetPanelBrightness(u percent, t generation) → u applied rejects
   stale generations and out-of-range values. Return named Denied, Conflict,
   Unsupported, Busy or Failed errors. Prefer logind when sufficient. No raw
   paths or command strings. Use systemd activation where available, otherwise
   expose missing service status. Daemon links only IPC, security and required
   hardware/platform code. Neither service is implemented.
5. Wayland does not promise global clipboard history, source app identity,
   window enumeration, display modes or unrestricted input. Probe portal
   versions and grants per session. GNOME, Plasma and wlroots backends differ.
   Hide global actions on denial, disable history if required exclusions cannot
   be enforced. Use compositor-specific adapters only with documented APIs.
