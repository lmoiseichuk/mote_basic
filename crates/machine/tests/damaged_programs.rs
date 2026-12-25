//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The machine must survive every program, even one that makes no sense. These tests build programs
//! from random bytes, with a correct checksum, and run them.
//!
//! `cargo test` checks every addition for overflow and every index, and stops with an error. So if a
//! test gets through to its end, no program in it could make the machine stop.

use mote_machine::function::Function;
use mote_machine::instruction as code;
use mote_machine::interpreter::{Device, Machine};
use mote_machine::program::{checksum, Program, FIRST};

/// Random numbers without a library: the xorshift generator of George Marsaglia. The same seed gives
/// the same numbers, so a failure can be repeated.
struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// A number from 0 to `limit` - 1.
    fn below(&mut self, limit: u32) -> u32 {
        self.next() % limit
    }
}

/// A board that has some functions and lacks the others.
struct Board(Random);

impl Device for Board {
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        // Look at every argument as a text, too: it may point anywhere.
        let letters: usize = arguments.iter().map(|argument| program.text(*argument).len()).sum();
        if function % 2 == 0 {
            return None;
        }
        Some((self.0.next() as i32).wrapping_add(letters as i32))
    }
}

/// Put a header and a checksum around random instructions.
fn program(random: &mut Random, length: usize, only_known: bool) -> Vec<u8> {
    let (arrays, stubs) = (random.below(4) as u8, random.below(4) as u8);
    let mut bytes = vec![FIRST, 0, 0, random.below(20) as u8, stubs << 4 | arrays, random.below(40) as u8, 0];
    for _ in 0..arrays {
        // The ends of the arrays: some of them stand before their beginning, or far behind the memory.
        bytes.extend([random.below(60) as u8, 0]);
    }
    if arrays > 1 && random.below(8) == 0 {
        bytes[7] = random.next() as u8;
        bytes[8] = random.next() as u8;
    }
    for _ in 0..3 * stubs {
        bytes.push(random.next() as u8);
    }
    if random.below(2) == 0 {
        // Data values that begin somewhere in the program.
        bytes.extend([code::RESTORE, random.below(length as u32) as u8, 0]);
    }
    while bytes.len() < length {
        let mut byte = random.next() as u8;
        // Otherwise most programs would end after a few steps.
        if only_known && byte == code::END {
            byte = 1 + random.below(255) as u8;
        }
        bytes.push(byte);
    }
    let total = bytes.len() + 4;
    bytes[1..3].copy_from_slice(&(total as u16).to_le_bytes());
    bytes.extend(checksum(&bytes).to_le_bytes());
    bytes
}

#[test]
fn no_program_can_stop_the_machine() {
    let mut random = Random(2026);
    let mut ran = 0u64;
    for round in 0..30_000 {
        let length = 30 + random.below(1000) as usize;
        let bytes = program(&mut random, length, round % 2 == 0);
        let opened = match Program::open(&bytes) {
            Ok(opened) => opened,
            Err(fault) => panic!("round {round}: {fault:?}"),
        };
        // Sometimes there is hardly more memory than the program asks for.
        let mut cells = vec![0; opened.cells() + opened.stack() + random.below(30) as usize];
        let mut board = Board(Random(random.next() | 1));
        let mut machine = match Machine::new(opened, &mut cells) {
            Ok(machine) => machine,
            Err(too_large) => panic!("round {round}: {too_large:?}"),
        };
        for _ in 0..500 {
            if !machine.step(&mut board) {
                // The end stays the end.
                assert!(!machine.step(&mut board));
                break;
            }
            ran += 1;
        }
    }
    assert!(ran > 1_000_000, "only {ran} steps: the programs end too early to show anything");
}

#[test]
fn a_program_that_needs_more_memory_is_refused_before_it_starts() {
    let mut random = Random(7);
    let mut bytes = program(&mut random, 40, true);
    // 28 cells for the stack, no arrays, and 100 cells for variables.
    bytes[3..7].copy_from_slice(&[28, 0, 100, 0]);
    let end = bytes.len() - 4;
    let sum = checksum(&bytes[..end]);
    bytes[end..].copy_from_slice(&sum.to_le_bytes());
    let opened = Program::open(&bytes).expect("the program is complete");
    let mut cells = vec![0; 128];
    assert!(Machine::new(opened, &mut cells[..127]).is_err());
    assert!(Machine::new(opened, &mut cells).is_ok());
}
