#!/bin/bash
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
#
# How many bytes of flash the core takes, and how many more it is with each module.
#
#   ports/ch32/sizes.sh
set -eu
shopt -s nullglob # without any module the loop below has no round
cd "$(dirname "$0")"
target=${CARGO_TARGET_DIR:-target}/riscv32e-unknown-none-elf

# Build with these modules and give the bytes of flash. `size` calls code and fixed values "text", and "data" is
# what the start-up code copies from the flash into the RAM.
bytes() { # modules, profile
  cargo build --quiet --profile "${2:-release}" --features "$1"
  size "$target/${2:-release}/mote_ch32" | awk 'END { print $1 + $2 }'
}

core=$(bytes "")
printf '%-14s %5d\n' core "$core"
all=""
for file in src/modules/*.rs; do
  # The feature has the name of the file.
  module=$(basename "$file" .rs)
  printf '%-14s %+5d\n' "$module" $(($(bytes "$module") - core))
  # A firmware has one of the two forms of `print`.
  [ "$module" = print_memory ] || all=$all,$module
done
printf '%-14s %5d   without print_memory\n' "all" "$(bytes "$all")"
printf '%-14s %5d\n' "all, fast" "$(bytes "$all,fast" fast)"
