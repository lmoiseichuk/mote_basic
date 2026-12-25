//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `print` for the workbench: the letters stay in the RAM, and the probe reads them there.
//!
//! It needs no pin and no wire except the probe's own, which matters most on a chip with 8 pins. Only the newest
//! letters are kept, as many as the chip has room for. `ports/ch32/read_print.sh` shows them.

use crate::chip::LETTERS;
use core::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};
use mote_machine::function::Function;
use mote_machine::interpreter::Device;
use mote_machine::program::Program;
use mote_modules::print::{self, Output};

/// What the probe finds at the beginning of the RAM.
///
/// `repr(C)` keeps the fields in this order. An atomic is a value that somebody else may read at any
/// moment, here the probe, so the compiler really writes it every time.
#[repr(C)]
struct Printed {
    /// The letters "mote", so that the reader knows that this module is there.
    mark: AtomicU32,
    /// How many letters were printed since the start.
    count: AtomicU32,
    /// How many of them are kept.
    length: AtomicU32,
    /// The letters. After the last place comes the first one again.
    letters: [AtomicU8; LETTERS],
}

// The section `.print` is placed by firmware.x. `const { }` makes a new atomic for every place.
#[link_section = ".print"]
static PRINTED: Printed = Printed {
    mark: AtomicU32::new(0),
    count: AtomicU32::new(0),
    length: AtomicU32::new(0),
    letters: [const { AtomicU8::new(0) }; LETTERS],
};

pub struct Print;

impl Print {
    pub fn new() -> Print {
        PRINTED.count.store(0, Relaxed);
        PRINTED.length.store(LETTERS as u32, Relaxed);
        PRINTED.mark.store(u32::from_le_bytes(*b"mote"), Relaxed);
        Print
    }
}

impl Output for Print {
    fn write(&mut self, letters: &[u8]) {
        for letter in letters {
            let count = PRINTED.count.load(Relaxed);
            // `% LETTERS` keeps the place below the length, whatever the count is.
            PRINTED.letters[count as usize % LETTERS].store(*letter, Relaxed);
            PRINTED.count.store(count.wrapping_add(1), Relaxed);
        }
    }

    fn end_line(&mut self) {
        self.write(b"\n");
    }
}

impl Device for Print {
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        print::call(self, function, arguments, program)
    }
}
