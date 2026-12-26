#!/bin/bash
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
#
# How large a program is as BASIC, as bytecode, and as native code for each chip.
#
#   benchmarks/native/sizes.sh           print the table of benchmarks/README.md
#   benchmarks/native/sizes.sh --page    write it into the page
#   benchmarks/native/sizes.sh --check   build the native versions for the PC, and see that they print the same
#
# The native programs are the C files beside this script, built with GCC for small code. Functions that they call are
# not counted, neither those of the hardware nor the compiler's own for multiplying and dividing: see native.x.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
# The names that go over the radio, for device.h: `1 moisture` becomes `NAME(1, "moisture")`.
sed -nE 's/^([0-9]+) +(.*)$/NAME(\1, "\2")/p' examples/names.txt >"$work/names.h"
programs=(benchmarks/{fib,list_build,method_call,binary_trees}.bas)
for source in examples/*.bas; do
  # plant_with_numbers.bas is plant.bas once more.
  if [ -f "benchmarks/native/$(basename "$source" .bas).c" ]; then programs+=("$source"); fi
done

if [ "${1:-}" = --check ]; then
  failed=0
  for source in "${programs[@]}"; do
    name=$(basename "$source" .bas)
    gcc -O2 -Wall -fwrapv -fno-builtin -I "$work" "benchmarks/native/$name.c" benchmarks/native/device_pc.c -o "$work/$name"
    "$work/$name" >"$work/whole"
    # The same short form as in tools/compare_with_freebasic.sh.
    head -n 100 "$work/whole" >"$work/output"
    lines=$(wc -l <"$work/whole")
    if [ "$lines" -gt 100 ]; then
      echo "and so on: $lines lines, checksum $(cksum <"$work/whole" | cut -d ' ' -f 1)" >>"$work/output"
    fi
    if cmp -s "$work/output" "tests/expected/$name.txt"; then
      echo "$name: the same"
    else
      echo "$name: different"
      failed=1
    fi
  done
  exit $failed
fi

native() { # program, instruction set, calling convention
  riscv64-unknown-elf-gcc -Os -march="$2" -mabi="$3" -ffreestanding -nostdlib -ffunction-sections \
    -Wl,--gc-sections,--relax,--no-warn-rwx-segments -T benchmarks/native/native.x -I "$work" \
    "benchmarks/native/$1.c" -o "$work/$1"
  riscv64-unknown-elf-size -A "$work/$1" | awk '$1 == ".text" { print $2 }'
}

cargo build --quiet --bin mote
all=(0 0 0 0 0 0)
row() { # name, numbers: one line of the table, with a comma in 1,000
  local name=$1 cells
  shift
  printf -v cells " %d |" "$@"
  echo "| $name |$cells" | sed -E 's/([0-9])([0-9]{3}) /\1,\2 /g'
}
{
  echo "| in bytes | lines | as text | bytecode | native, CH32V003 | CH32V002, CH32V006 | CH32X035, ESP32-C6 |"
  echo "|---|---|---|---|---|---|---|"
  for source in "${programs[@]}"; do
    name=$(basename "$source" .bas)
    # Without comments and empty lines. An instruction such as '$stub: is not a comment.
    sed -E "s/[[:space:]]*'([^\$].*)?\$//; /^[[:space:]]*\$/d" "$source" >"$work/$name.bas"
    "${CARGO_TARGET_DIR:-target}/debug/mote" translate "$source" "$work/$name.mote" >/dev/null
    sizes=("$(wc -l <"$work/$name.bas")" "$(wc -c <"$work/$name.bas")" "$(wc -c <"$work/$name.mote")"
      "$(native "$name" rv32ec ilp32e)" "$(native "$name" rv32ec_zmmul ilp32e)" "$(native "$name" rv32imc ilp32)")
    row "\`$name\`" "${sizes[@]}"
    for index in "${!sizes[@]}"; do all[index]=$((all[index] + sizes[index])); done
  done
  row all "${all[@]}"
  times() { awk -v native="$1" -v bytecode="${all[2]}" 'BEGIN { printf "%.2f", native / bytecode }'; }
  echo "| times the bytecode | | | | $(times "${all[3]}") | $(times "${all[4]}") | $(times "${all[5]}") |"
} >"$work/table"

if [ "${1:-}" = --page ]; then
  # Everything of the page except the lines of the old table, and in their place the new one.
  awk -v table="$work/table" '
    /^\| in bytes / { while ((getline line <table) > 0) print line; old = 1 }
    !/^\|/ { old = 0 }
    !old' benchmarks/README.md >"$work/page"
  cat "$work/page" >benchmarks/README.md
else
  cat "$work/table"
fi
