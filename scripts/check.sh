#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

echo "===== FORMATTING ====="
cargo fmt --all -- --check

echo "===== COMPILATION ====="
cargo check --workspace --locked

echo "===== CLIPPY ====="
cargo clippy --workspace --all-targets --locked -- -D warnings

echo "===== TESTS ====="
cargo test --workspace --locked
./scripts/check-ipc.sh

echo "===== DEPENDENCY SECURITY ====="
cargo deny check advisories sources
cargo deny check licenses

echo "===== GIT DIFF ====="
git diff --check

echo "===== ALL CHECKS PASSED ====="
