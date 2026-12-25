#!/bin/bash
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
#
# Translate all examples and benchmarks, and keep the results in the folder `bytecode` beside them: the file for a
# sensor (.mote), and its listing (.txt). After a change of the translator, `git diff --stat` shows
# which programs have changed, and `git diff` in which lines.
#
#   tools/write_bytecode.sh
#
# `cargo test` complains when the files are not those of the translator as it is now.
set -eu
cd "$(dirname "$0")/.."
cargo build --quiet --bin mote
mote=${CARGO_TARGET_DIR:-target}/debug/mote
for folder in benchmarks examples; do
  mkdir -p "$folder/bytecode"
  # A program that does not exist any more leaves nothing behind.
  rm -f "$folder"/bytecode/*.mote "$folder"/bytecode/*.txt
  for source in "$folder"/*.bas; do
    name=$folder/bytecode/$(basename "$source" .bas)
    "$mote" translate "$source" "$name.mote" --list "$name.txt"
  done
done
