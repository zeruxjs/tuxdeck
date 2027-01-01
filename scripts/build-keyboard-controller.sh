#!/usr/bin/env bash
# Alternate build of the same driver. Never load alongside the sensor package.
set -euo pipefail
cd "$(dirname "$0")/.."
flags="-Werror -DTD_LIGHTING"
case ${1:-recovery} in
    recovery) build="$PWD/target/nitro-controller" ;;
    rgb) build="$PWD/target/nitro-rgb"; flags+=" -DTD_RGB" ;;
    *) exit 2 ;;
esac
mkdir -p "$build"
cp packaging/kernel/an515-56/{Kbuild,tuxdeck_nitro.c,reference.h,lighting/snapshot.h,lighting/controller.h} "$build/"
make -C "/lib/modules/$(uname -r)/build" M="$build" CC=x86_64-linux-gnu-gcc W=1 KCFLAGS="$flags" modules
