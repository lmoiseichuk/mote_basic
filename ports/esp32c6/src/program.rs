//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The BASIC programs, and which of them is next. They have their own part of the flash, so that they can be written
//! without the firmware.
//!
//! Without the module `files` there is one program, at the beginning of that part. With it there are boot, main and
//! others.

use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use mote_machine::function::Function;
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

/// The partition `program` in partitions.csv.
pub const PLACE: u32 = 0x9000;
pub const LENGTH: usize = 0x1_0000;

/// This chip has so much RAM that the whole partition fits into it. It is copied there once, at the start. Words of four
/// bytes, because that is how the flash is written.
static mut COPY: [u32; LENGTH / 4] = [0; LENGTH / 4];

/// Where that copy begins.
pub fn copy() -> *mut u8 {
    // `&raw mut` gives only the address, and that is always allowed.
    (&raw mut COPY).cast()
}

#[cfg(feature = "files")]
type Files = mote_modules::files::Files<crate::modules::files::Partition>;

/// The programs are also a device, because a program can ask for another one, and change the files.
pub struct Programs {
    #[cfg(feature = "files")]
    files: Files,
    /// Whether the program that ran last was not started by another one.
    was_first: bool,
}

impl Programs {
    pub fn new() -> Programs {
        // SAFETY: nobody else in this firmware uses the flash.
        let mut flash = FlashStorage::new(unsafe { FLASH::steal() });
        // SAFETY: this function runs once, at the start, and nobody else has the copy yet.
        let bytes = unsafe { core::slice::from_raw_parts_mut(copy(), LENGTH) };
        // If the flash cannot be read, there is no program in the copy, and `next` finds that.
        let _ = flash.read(PLACE, bytes);
        Programs {
            #[cfg(feature = "files")]
            files: Files::new(crate::modules::files::Partition { flash }, crate::NUMBERS),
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
        // SAFETY: this is inside of the copy, and nobody writes there while the program runs: the module `files` leaves
        // alone what runs.
        let bytes = unsafe { core::slice::from_raw_parts(copy().add(position), LENGTH - position) };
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
