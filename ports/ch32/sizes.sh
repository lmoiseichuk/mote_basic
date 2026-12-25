#!/bin/bash
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
#
# How many bytes of flash the core takes on each chip, and how many more it is with each module.
#
#   ports/ch32/sizes.sh                  for all chips
#   ports/ch32/sizes.sh ch32v003         for this one
set -eu
shopt -s nullglob # without any module the loops below have no round
cd "$(dirname "$0")"
errors=$(mktemp)
trap 'rm "$errors"' EXIT

# Build with these modules and give the bytes of flash. `size` calls code and fixed values "text", and "data" is
# what the start-up code copies from the flash into the RAM.
bytes() { # chip, modules, profile
  local target
  target=$(sed -n 's/^target = "\(.*\)"$/\1/p' "chips/$1.toml")
  # Without this, a firmware that does not fit would get the size of the last one that did.
  rm -f "${CARGO_TARGET_DIR:-target}/$target/${3:-release}/mote_ch32"
  if ! cargo build --quiet --config "chips/$1.toml" --profile "${3:-release}" --features "$2" 2>"$errors"; then
    grep -qE "for a program|will not fit" "$errors" || cat "$errors" >&2
    echo "too large"
    return
  fi
  size "${CARGO_TARGET_DIR:-target}/$target/${3:-release}/mote_ch32" | awk 'END { print $1 + $2 }'
}

# One line of the table: a name, and one number for each chip.
line() { # name, numbers
  printf '%-14s' "$1"
  shift
  printf ' %9s' "$@"
  printf '\n'
}

chips=("$@")
if [ ${#chips[@]} = 0 ]; then
  for file in chips/*.toml; do chips+=("$(basename "$file" .toml)"); done
fi
line "" "${chips[@]}"

core=()
for chip in "${chips[@]}"; do core+=("$(bytes "$chip" "")"); done
line core "${core[@]}"

all=""
for file in src/modules/*.rs; do
  # The feature has the name of the file.
  module=$(basename "$file" .rs)
  more=()
  for number in "${!chips[@]}"; do
    more+=("$(printf '%+d' $(($(bytes "${chips[$number]}" "$module") - core[number])))")
  done
  line "$module" "${more[@]}"
  # A firmware has one of the two forms of `print`.
  [ "$module" = print_memory ] || all=$all,$module
done

# All modules, but not print_memory.
small=() fast=()
for chip in "${chips[@]}"; do
  small+=("$(bytes "$chip" "$all")")
  fast+=("$(bytes "$chip" "$all,fast" fast)")
done
line all "${small[@]}"
line "all, fast" "${fast[@]}"
