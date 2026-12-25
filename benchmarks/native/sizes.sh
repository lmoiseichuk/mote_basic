#!/bin/bash
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
#
# How large a program is as BASIC, as bytecode, and as native code for each chip.
#
#   benchmarks/native/sizes.sh
#
# The native programs are the C files beside this script, built with GCC for small code. The compiler brings a
# function for multiplying to the CH32V003, which has no instruction for it, and that function is counted.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

native() { # program, instruction set, calling convention
  riscv64-unknown-elf-gcc -Os -march="$2" -mabi="$3" -ffreestanding -nostdlib -ffunction-sections \
    -Wl,--gc-sections,--relax,--no-warn-rwx-segments -T benchmarks/native/native.x \
    "benchmarks/native/$1.c" -lgcc -o "$work/$1"
  riscv64-unknown-elf-size -A "$work/$1" | awk '$1 == ".text" { print $2 }'
}

cargo build --quiet --bin mote
printf '%-14s %6s %6s %9s %9s %9s %14s\n' "" lines text bytecode ch32v003 ch32v002 ch32x035,c6
for source in benchmarks/{fib,list_build,method_call,binary_trees}.bas examples/{plant,pump}.bas; do
  name=$(basename "$source" .bas)
  # Without comments and empty lines. An instruction such as '$stub: is not a comment.
  sed -E "s/[[:space:]]*'([^\$].*)?\$//; /^[[:space:]]*\$/d" "$source" >"$work/$name.bas"
  "${CARGO_TARGET_DIR:-target}/debug/mote" translate "$source" "$work/$name.mote" >/dev/null
  printf '%-14s %6d %6d %9d %9d %9d %14d\n' "$name" "$(wc -l <"$work/$name.bas")" "$(wc -c <"$work/$name.bas")" \
    "$(wc -c <"$work/$name.mote")" "$(native "$name" rv32ec ilp32e)" "$(native "$name" rv32ec_zmmul ilp32e)" \
    "$(native "$name" rv32imc ilp32)"
done
