//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The BASIC program. It has its own part of the flash, so that it can be written without the firmware.

use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use mote_machine::program::{Fault, Program};

/// The partition `program` in partitions.csv.
const PLACE: u32 = 0x9000;
const LENGTH: usize = 0x1_0000;

/// This chip has so much RAM that the whole program fits into it. It is copied there once, at the start.
static mut COPY: [u8; LENGTH] = [0; LENGTH];

/// Look for a program and check that it arrived without damage.
pub fn find() -> Result<Program<'static>, Fault> {
    let copy = &raw mut COPY;
    // SAFETY: as with the numbers in main.rs. This function runs once, and nobody else uses the copy.
    let copy = unsafe { &mut *copy };
    // SAFETY: nobody else in this firmware uses the flash.
    let mut flash = FlashStorage::new(unsafe { FLASH::steal() });
    // If the flash cannot be read, the copy is not a program, and the check below finds that.
    let _ = flash.read(PLACE, copy);
    Program::open(copy)
}
