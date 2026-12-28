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
