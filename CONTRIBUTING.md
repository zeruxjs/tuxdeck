# Contributing to TuxDeck

Read AGENTS.md, docs/PRODUCT.md and the [roadmap](docs/ROADMAP.md).
This cycle focuses on deployable services and the Acer Nitro 5 AN515-56.
Future OEM support should come from contributors with the target computer.

Use stable Rust and the checked-in lockfile. Keep changes small, document
new dependencies, and run `./scripts/check.sh`. For UI changes also run
`./scripts/check-headless.sh` as an unprivileged user. On Ubuntu, build the
CLI and run `./scripts/check-services.sh` for service packaging changes.
These tests do not install a package. Never run the desktop as root.

For hardware changes, follow the [provider guide](docs/hardware/providers.md)
and update the [matrix](docs/hardware/compatibility.md). Include sanitized
fixtures, failure cases, scope of authorization and a rollback report.
Do not upload raw firmware dumps, serial numbers, machine IDs, private
logs or credentials. Report security issues privately to the maintainer
before publishing reproductions.

## Licensing

Contribute only material you have the right to share under the applicable
license. The default is [MIT](LICENSE). Preserve existing file-specific
licenses, including GPL-2.0-only for the Nitro kernel driver and CC0-1.0
for the AppStream metadata. Document the origin and terms of third-party
material separately.

## Translate TuxDeck

See [the translation guide](locales/README.md). Even one translated
message is enough to add a language to the desktop.
