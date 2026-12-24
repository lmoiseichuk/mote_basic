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
wlink --chip CH32V00X "$@" dump --out "$memory" 0x20000000 520 >/dev/null 2>&1 || { echo "the probe does not reach the chip" >&2; exit 1; }

if [ "$(head -c 4 "$memory")" != mote ]; then
  echo "this firmware has no module print_memory" >&2
  exit 1
fi
# The number of letters printed so far, then 512 places for letters. Once they are full, the oldest letter
# stands where the next one would go.
count=$(od -An -tu4 -j4 -N4 "$memory" | tr -d ' ')
if [ "$count" -le 512 ]; then
  tail -c 512 "$memory" | head -c "$count"
else
  tail -c "$((512 - count % 512))" "$memory"
  tail -c 512 "$memory" | head -c "$((count % 512))"
fi
