#!/bin/bash
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
#
# Build the command `mote` for a 64-bit Linux PC, and put it into tools/linux64. The source is crates/emulator with the
# other crates. `cargo test` complains when it has changed and this was not run.
#
#   tools/build_linux64.sh
set -eu
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu
# A panic tells the place in the source. These are the places without the folders of this PC.
library=$(rustc --print sysroot)/lib/rustlib/src/rust
export RUSTFLAGS="--remap-path-prefix=$library=rust --remap-path-prefix=$PWD=mote_basic"
cargo build --quiet --release --bin mote --target "$target"
mkdir -p tools/linux64
cp "${CARGO_TARGET_DIR:-target}/$target/release/mote" tools/linux64/mote
ls -l tools/linux64/mote
if strings tools/linux64/mote | grep -F "$HOME"; then
  echo "these are folders of this PC, and they do not belong into the file"
  exit 1
fi
