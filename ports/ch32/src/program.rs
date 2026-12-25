//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The BASIC programs in the flash, and which of them is next.
//!
//! They are written there separately, so the firmware stays as it is when a program changes. Without the module `files`
//! there is one program, right behind the firmware. With it there are boot, main and others.

use crate::chip;
use mote_machine::program::Program;
use mote_modules::programs::Programs;

// The linker finds out where the programs begin, but only these files know the chip. This gives it the two numbers it
// needs. Nothing of it is in the flash.
core::arch::global_asm!(
    ".globl page_size, flash_length",
    ".set page_size, {page_size}",
    ".set flash_length, {flash_length}",
    page_size = const chip::PAGE_SIZE,
    flash_length = const chip::FLASH_LENGTH,
);

// And this is its answer, from firmware.x. These are no variables: only their addresses say something.
extern "C" {
    static files_begin: u8;
    static files_length: u8;
}

/// All that the firmware leaves of the flash: the programs, or all files.
pub fn flash() -> &'static [u8] {
    // SAFETY: these addresses are flash on the chip and can always be read. Only the module `files` writes there, and it
    // leaves alone what is still needed.
    unsafe { core::slice::from_raw_parts(&raw const files_begin, &raw const files_length as usize) }
}

/// Who knows where the programs lie: the list of the files, or nobody, because there is only one.
#[cfg(feature = "files")]
type Store = mote_modules::files::Files<crate::modules::files::OwnFlash>;
#[cfg(not(feature = "files"))]
type Store = mote_modules::programs::OnlyMain;

pub fn all() -> Programs<Store> {
    #[cfg(feature = "files")]
    let store = Store::new(crate::modules::files::OwnFlash, chip::NUMBERS);
    #[cfg(not(feature = "files"))]
    let store = mote_modules::programs::OnlyMain;
    Programs::new(store)
}

/// The program that begins here, if it is a good one. It stays where it is: the interpreter reads it from the flash.
pub fn at(position: usize) -> Option<Program<'static>> {
    Program::open(flash().get(position..)?).ok()
}
