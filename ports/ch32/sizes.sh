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

# Build with these modules and give the bytes of flash, up to the place where the firmware ends. A few bytes between its
# parts stay unused, and they count too, because `mote image` puts the files behind this place. A part that goes into the
# flash has a length in the file (column 5), and column 4 is its address there.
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
  local type place virtual address length rest end=0
  while read -r type place virtual address length rest; do
    if [ "$type" = LOAD ] && ((length > 0 && address + length > end)); then end=$((address + length)); fi
  done < <(readelf --segments --wide "${CARGO_TARGET_DIR:-target}/$target/${3:-release}/mote_ch32")
  echo "$end"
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
