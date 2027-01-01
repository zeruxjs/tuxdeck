#!/usr/bin/env bash
# Compile only. The review object cannot be loaded with insmod.
set -euo pipefail
cd "$(dirname "$0")/.."
build="$PWD/target/nitro-guard"
mkdir -p "$build"
cp packaging/kernel/an515-56/guard/{Kbuild,fan_guard.c,fan_guard.h,fan_wmi.c,fan_wmi.h} "$build/"
make -C "/lib/modules/$(uname -r)/build" M="$build" CC=x86_64-linux-gnu-gcc W=1 KCFLAGS=-Werror fan_guard.o fan_wmi.o
