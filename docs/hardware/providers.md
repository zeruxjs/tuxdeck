# Hardware provider guide

A profile is an evidence record. The application never executes a profile
or grants permissions from JSON. Validate records against
[profile.schema.json](profile.schema.json). See the
[reference record](profiles/an515-56.json).

1. Implement an unprivileged fixed-interface reader in crates/platform.
   Bound enumeration, reject malformed values and preserve missing, denied,
   invalid and conflict states. Leave generic readings available.
2. In crates/hardware, classify the brand, family, exact model, board,
   PCI IDs and firmware separately. Identify keyboard and battery variants
   before granting an individual feature. Unknown variants stay read-only.
3. Add typed features and access decisions. Compose them through core for
   both clients. Use existing providers when they have a documented API.
   Keep privileged work behind a specific system D-Bus method, per-request
   Polkit and independently rechecked inputs. Never accept a path, register,
   program or arbitrary firmware method from a client.
4. Use tuxdeck_hardware::Mock with a synthetic Snapshot for client tests.
   Exercise platform discovery against temporary files as in nitro.rs.
   Change one match field at a time. Include malformed replies, missing
   sensors, overlapping managers, denied credentials and stale generations.
5. Record a distinct physical result for each firmware and feature. Update
   the matrix and tests when a kernel changes behavior. Unverified equipment
   cannot inherit a positive result by model similarity.

## Model verification checklist

- [ ] Record sanitized board, BIOS, EC, driver, kernel, device IDs and keyboard type.
- [ ] Confirm units, owner, bounds and baseline against an independent observation.
- [ ] Obtain approval for the exact experiment. Define abort and recovery steps first.
- [ ] Check a bounded change, readback, physical effect and exact restoration.
- [ ] Test denied, concurrent, disconnected and timed-out requests on fixtures first.
- [ ] For fans, require independent temperatures, tachometers, firmware automatic
      recovery and a watchdog independent of the UI and daemon. Verify each fan
      separately, then both. Never disable thermal protection.
- [ ] Verify lock, suspend, resume, AC transition, service crash and shutdown as
      applicable. Never replay cached settings across an identity change.
- [ ] Record tested and untested conditions, known conflicts and the reviewer.
      Publish only sanitized evidence. Mark support only after recovery passes.
