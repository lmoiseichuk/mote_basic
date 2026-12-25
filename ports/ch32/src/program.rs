//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The BASIC programs in the flash, and which of them is next.
//!
//! They are written there separately, so the firmware stays as it is when a program changes. Without the module `files`
//! there is one program, right behind the firmware. With it there are boot, main and others.

use crate::chip;
use mote_machine::function::Function;
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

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

#[cfg(feature = "files")]
type Files = mote_modules::files::Files<crate::modules::files::OwnFlash>;

/// The programs are also a device, because a program can ask for another one, and change the files.
pub struct Programs {
    #[cfg(feature = "files")]
    files: Files,
    /// Whether the program that ran last was not started by another one.
    was_first: bool,
}

impl Programs {
    pub fn new() -> Programs {
        Programs {
            #[cfg(feature = "files")]
            files: Files::new(crate::modules::files::OwnFlash, chip::NUMBERS),
            was_first: false,
        }
    }

    /// The program that has to run now. `None` means that there is nothing more to do: the first program is not there,
    /// or it has ended without starting another one.
    pub fn next(&mut self) -> Option<Program<'static>> {
        #[cfg(feature = "files")]
        let (is_first, position) = (!self.files.is_next(), self.files.start());
        #[cfg(not(feature = "files"))]
        let (is_first, position) = (true, 0);
        if is_first && self.was_first {
            return None;
        }
        self.was_first = is_first;
        // It stays where it is: the interpreter reads it from the flash.
        Program::open(flash().get(position..)?).ok()
    }
}

impl Device for Programs {
    #[cfg(feature = "files")]
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        self.files.call(function, arguments, program)
    }

    #[cfg(not(feature = "files"))]
    fn call(&mut self, _: Function, _: &[i32], _: &Program) -> Option<i32> {
        None
    }
}
