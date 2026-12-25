//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The BASIC programs, and which of them is next. They have their own part of the flash, so that they can be written
//! without the firmware.
//!
//! Without the module `files` there is one program, at the beginning of that part. With it there are boot, main and
//! others.

use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use mote_machine::program::Program;
use mote_modules::programs::Programs;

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

/// Who knows where the programs lie: the list of the files, or nobody, because there is only one.
#[cfg(feature = "files")]
type Store = mote_modules::files::Files<crate::modules::files::Partition>;
#[cfg(not(feature = "files"))]
type Store = mote_modules::programs::OnlyMain;

/// This has to run once, at the start.
pub fn all() -> Programs<Store> {
    // SAFETY: nobody else in this firmware uses the flash.
    let mut flash = FlashStorage::new(unsafe { FLASH::steal() });
    // SAFETY: nobody else has the copy yet.
    let bytes = unsafe { core::slice::from_raw_parts_mut(copy(), LENGTH) };
    // If the flash cannot be read, there is no program in the copy, and `at` finds that.
    let _ = flash.read(PLACE, bytes);
    #[cfg(feature = "files")]
    let store = Store::new(crate::modules::files::Partition { flash }, crate::NUMBERS);
    #[cfg(not(feature = "files"))]
    let store = mote_modules::programs::OnlyMain;
    Programs::new(store)
}

/// The program that begins here, if it is a good one.
pub fn at(position: usize) -> Option<Program<'static>> {
    // SAFETY: nobody writes into the copy while the program runs: the module `files` leaves alone what runs.
    let bytes: &[u8] = unsafe { core::slice::from_raw_parts(copy(), LENGTH) };
    Program::open(bytes.get(position..)?).ok()
}
