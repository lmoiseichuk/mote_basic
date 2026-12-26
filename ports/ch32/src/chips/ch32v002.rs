//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The CH32V002: 16 KB of flash and 4 KB of RAM.
//!
//! Every chip has a file like this one, with the same names in it. It says what the chip has, and where. All
//! other files use these names and do not know which chip it is.

mod ch32v002_v006;
mod ch32v00x;
#[allow(unused_imports)] // the core alone needs nothing of it
pub use ch32v002_v006::*;
pub use ch32v00x::*;

use ch32_metapac::RCC;

/// The memory for the program's numbers: its variables, arrays and calculations. Four bytes each.
pub const NUMBERS: usize = 704;

/// All of the flash in bytes. What the firmware leaves of it belongs to the programs.
pub const FLASH_LENGTH: usize = 0x4000;

/// How many bytes of the flash are erased and written at once.
pub const PAGE_SIZE: usize = 256;

/// How many of the last letters the module print_memory keeps.
#[cfg(feature = "print_memory")]
pub const LETTERS: usize = 512;

/// Make every pin an analogue input. In this state a pin takes no current, whatever is connected to it, while
/// an input that nothing holds high or low can take a lot. A module then sets the pins that it needs.
pub fn park_pins() {
    RCC.pb2pcenr().modify(|w| {
        w.set_iopaen(true);
        w.set_iopcen(true);
        w.set_iopden(true);
    });
    park_ports();
}
