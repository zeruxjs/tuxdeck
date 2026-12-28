# Trust boundaries and safety

Protect thermal management, session data, credentials and device integrity.
Treat local callers, firmware strings, profiles, automation and paired peers as
untrusted. Same-user malware can read user settings. Store no secrets there.

* System bus spoofing and confused deputy attacks — resolve the unique sender
  from the bus, authorize that system-bus-name with Polkit for every operation
  (e.g. io.github.tuxdeck.set-panel-brightness). Default deny, require active
  local session, cancel on disconnect. Never trust a supplied UID or proxy a
  remote request using ambient session authority.
* Races and denial of service — cap request size, queues, caller rates and
  deadlines. Lock per device, recheck generation, identity, driver, safe range
  and competing managers after authorization. Resolve only fixed kernel
  attributes under trusted descriptors, reject unexpected symlink traversal.
* Firmware damage — no raw EC, copied profiles, forced quirks or module loads.
  Preserve unrelated settings, read back changes and roll back on mismatch.
  Require a tested firmware-auto fallback and watchdog before manual cooling.
  Validate curve bounds and hysteresis. Restore auto on sensor loss, crash,
  suspend or shutdown, re-probe on resume and boot. Keep thermal protections.
* Clipboard and mobile — default off, redact content and identifiers, private
  retention limits, no listeners until opt-in. Use reviewed mutual authentication
  and encrypted transport libraries, explicit pairing confirmation, keyring
  storage, per-device grants and immediate revocation. Require local approval
  for remote controls and portal consent for input. Isolate received files,
  reject traversal, symlinks and overwrite. No remote privileged endpoint.
