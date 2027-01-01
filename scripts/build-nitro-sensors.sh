#!/usr/bin/env bash
# Build only. Do not install, load, sign or change boot configuration.
set -euo pipefail
cd "$(dirname "$0")/.."
build="$PWD/target/nitro-sensors"
mkdir -p "$build"
cp packaging/kernel/an515-56/{Kbuild,tuxdeck_nitro.c,reference.h} "$build/"
make -C "/lib/modules/$(uname -r)/build" M="$build" CC=x86_64-linux-gnu-gcc W=1 KCFLAGS=-Werror modules
