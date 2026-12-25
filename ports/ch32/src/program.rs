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

/// The flash begins at 0x0800_0000. The firmware has the first 8 KB on every chip, and firmware.x takes care
/// that it does not grow beyond them.
pub const PLACE: usize = 0x0800_2000;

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
        // SAFETY: these addresses are flash on the chip. They can always be read, and nobody writes them while the
        // program runs: the module `files` leaves alone what runs.
        let bytes =
            unsafe { core::slice::from_raw_parts((PLACE + position) as *const u8, chip::PROGRAM_LENGTH - position) };
        // It stays where it is: the interpreter reads it from the flash.
        Program::open(bytes).ok()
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
