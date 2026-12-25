#!/bin/bash
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
#
# FreeBASIC is the reference for the language. This script runs all examples, tests and benchmarks with it and
# compares what they print with the files in tests/expected, which `cargo test` holds the emulator to.
#
#   tools/compare_with_freebasic.sh           compare
#   tools/compare_with_freebasic.sh --write   write the expected files anew
#
# FBC is the compiler, `fbc` if it is not set. WORK is a folder for what it produces.
set -u
cd "$(dirname "$0")/.." || exit 1
compiler=${FBC:-fbc}
work=${WORK:-$(mktemp -d)}
mode=${1:-}
failed=0
programs=(benchmarks/*.bas examples/*.bas tests/*.bas)

# A program and what belongs to it, compiled and run in a folder of its own.
run() {
  local name=$1 folder=$work/$1
  mkdir -p "$folder"
  cp "${programs[@]}" freebasic/* "$folder" && cd "$folder" || exit 1
  if ! "$compiler" -lang qb -include mote.bi "$name.bas" mote_pc.bas -x program >compiler.log 2>&1; then
    echo "$name: FreeBASIC does not accept it"; cat compiler.log
    return 1
  fi
  timeout 20 ./program </dev/null | tr -d '\r' >whole
  # Of a long output, only the first 100 lines are kept, and the checksum of the whole.
  local lines
  lines=$(wc -l <whole)
  head -n 100 whole >output
  if [ "$lines" -gt 100 ]; then
    echo "and so on: $lines lines, checksum $(cksum <whole | cut -d ' ' -f 1)" >>output
  fi
}

for file in "${programs[@]}"; do
  run "$(basename "$file" .bas)" &
done
wait

mkdir -p tests/expected
for file in "${programs[@]}"; do
  name=$(basename "$file" .bas)
  if [ ! -f "$work/$name/output" ]; then
    failed=1
  elif [ "$mode" = --write ]; then
    cp "$work/$name/output" "tests/expected/$name.txt"
  elif cmp -s "$work/$name/output" "tests/expected/$name.txt"; then
    echo "$name: the same"
  else
    echo "$name: different"; diff "$work/$name/output" "tests/expected/$name.txt" | head; failed=1
  fi
done
exit $failed
