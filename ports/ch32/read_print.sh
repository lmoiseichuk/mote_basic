#!/bin/bash
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
#
# Show what the program on the chip has printed, if its firmware has the module print_memory.
#
#   ports/ch32/read_print.sh             read it with the probe
#   ports/ch32/read_print.sh -d 1        options for wlink go in front: here the second probe
set -eu
memory=$(mktemp)
trap 'rm -f "$memory"' EXIT
options=("$@")

# Fetch the first bytes of the RAM.
fetch() { # how many
  # Without any option, some versions of bash take the empty list for a mistake. This form is always right.
  wlink ${options[@]+"${options[@]}"} dump --out "$memory" 0x20000000 "$1" >/dev/null 2>&1 ||
    { echo "the probe does not reach the chip" >&2; exit 1; }
}

# Give one of the numbers in front of the letters.
number() { # its place
  od -An -tu4 -j"$1" -N4 "$memory" | tr -d ' '
}

fetch 12
if [ "$(head -c 4 "$memory")" != mote ]; then
  echo "this firmware has no module print_memory" >&2
  exit 1
fi
length=$(number 8)
fetch $((12 + length))
# The number of letters printed so far, and the places for the newest ones. Once all places are full, the
# oldest letter stands where the next one would go.
count=$(number 4)
if [ "$count" -le "$length" ]; then
  tail -c "$length" "$memory" | head -c "$count"
else
  tail -c "$((length - count % length))" "$memory"
  tail -c "$length" "$memory" | head -c "$((count % length))"
fi
