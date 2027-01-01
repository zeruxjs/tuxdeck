#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
build="$PWD/target/nitro-lighting"
mkdir -p "$build"
cp packaging/kernel/an515-56/{reference.h,lighting/Kbuild,lighting/tuxdeck_lighting.c,lighting/snapshot.h} "$build/"
make -C "/lib/modules/$(uname -r)/build" M="$build" CC=x86_64-linux-gnu-gcc W=1 KCFLAGS=-Werror modules
