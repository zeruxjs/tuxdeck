#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/linux"
for header in mutex workqueue jiffies; do
    touch "$work/linux/$header.h"
done
echo '#include <asm-generic/errno.h>' > "$work/linux/errno.h"
cc -std=c11 -Wall -Wextra -Werror -I"$work" tests/integration/fan-guard.c -o "$work/check"
"$work/check"
