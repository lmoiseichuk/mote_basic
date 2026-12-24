//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Where the BASIC program lies in the flash.
//!
//! It is written there separately, so the firmware stays as it is when the program changes. Later the
//! files will be here, and with them more than one program.

use mote_machine::program::{Fault, Program};

/// The flash begins at 0x0800_0000. The firmware has the first 8 KB of its 16, and firmware.x takes care that
/// it does not grow beyond them.
const PLACE: usize = 0x0800_2000;
const LENGTH: usize = 0x2000;

/// The program, if there is a good one. It stays where it is: the interpreter reads it from the flash.
pub fn find() -> Result<Program<'static>, Fault> {
    // SAFETY: these addresses are flash on this chip. They can always be read, and nothing writes them
    // while the firmware runs.
    let bytes = unsafe { core::slice::from_raw_parts(PLACE as *const u8, LENGTH) };
    Program::open(bytes)
}
