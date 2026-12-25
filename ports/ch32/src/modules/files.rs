//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `files`: the chip's own flash behind the firmware holds boot, main and other files.
//!
//! What the files are and how they change stands in mote_modules. This is only how a page of the flash is erased and
//! written. All of these chips do it alike: the page is erased, then its words go into a buffer of the chip one by one,
//! and at last the whole buffer is written. Each of the two steps takes 2 to 3 milliseconds. The processor stands still
//! meanwhile, because it runs from the same flash.

use crate::chip;
use crate::clock;
use crate::program::PLACE;
use ch32_metapac::flash::regs::{Addr, Ctlr, Keyr, Modekeyr};
use ch32_metapac::FLASH;
use mote_modules::files::Flash;

/// The bits of the control register. They are the same on all of these chips, but ch32-metapac has different names
/// for them.
const START: u32 = 1 << 6;
const LOCK: u32 = 1 << 7;
const LOCK_PAGES: u32 = 1 << 15;
const WRITE_PAGE: u32 = 1 << 16;
const ERASE_PAGE: u32 = 1 << 17;
const LOAD_BUFFER: u32 = 1 << 18;
const CLEAR_BUFFER: u32 = 1 << 19;

pub struct OwnFlash;

impl Flash for OwnFlash {
    fn page_size(&self) -> usize {
        chip::PAGE_SIZE
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: these addresses are flash on the chip and can always be read. Only `write` changes them, and it cannot
        // be called while somebody still has this slice.
        unsafe { core::slice::from_raw_parts(PLACE as *const u8, chip::PROGRAM_LENGTH) }
    }

    fn write(&mut self, position: usize, word: u32) {
        let address = PLACE + position;
        let place = position % chip::PAGE_SIZE;
        if place == 0 {
            open();
            // The order is the manufacturer's: the kind of work, the page, and the start.
            FLASH.ctlr().write_value(Ctlr(ERASE_PAGE));
            start_page(address, ERASE_PAGE);
            FLASH.ctlr().write_value(Ctlr(WRITE_PAGE));
            control(WRITE_PAGE | CLEAR_BUFFER);
        }
        // SAFETY: while WRITE_PAGE is set, a word that is written to the flash waits there for the buffer. The address
        // is behind the firmware, because the files know their pages.
        unsafe { (address as *mut u32).write_volatile(word) };
        control(WRITE_PAGE | LOAD_BUFFER);
        if place == chip::PAGE_SIZE - 4 {
            start_page(address - place, WRITE_PAGE);
            // Nothing can be written by mistake from here on.
            FLASH.ctlr().write_value(Ctlr(LOCK | LOCK_PAGES));
        }
    }
}

/// Erase or write the page that begins at this address.
fn start_page(address: usize, work: u32) {
    FLASH.addr().write_value(Addr(address as u32));
    control(work | START);
}

/// The two locks of the flash, one for everything and one for whole pages. Both open with the same two keys.
fn open() {
    FLASH.keyr().write_value(Keyr(0x4567_0123));
    FLASH.keyr().write_value(Keyr(0xcdef_89ab));
    FLASH.modekeyr().write_value(Modekeyr(0x4567_0123));
    FLASH.modekeyr().write_value(Modekeyr(0xcdef_89ab));
}

/// Tell the flash what to do, and wait until it is done.
fn control(bits: u32) {
    FLASH.ctlr().write_value(Ctlr(bits));
    clock::wait_for(|| !FLASH.statr().read().bsy());
    // SAFETY: this is no instruction at all. It tells the compiler that memory may have changed, so that it reads the
    // flash again and does not go on with what it knew.
    unsafe { core::arch::asm!("") };
}
