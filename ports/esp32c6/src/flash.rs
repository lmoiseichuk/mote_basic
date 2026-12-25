//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The flash behind the firmware: the BASIC programs and files, to read like any other memory.
//!
//! The processor sees the flash through a table with 256 blocks of 64 KB. The boot loader fills it in for the firmware
//! only. This adds all other blocks, so that the byte N of the flash is at the address `FLASH + N`. A small and fast
//! memory, the cache, keeps what was read last.

use esp_hal::peripherals::SPI0;
use mote_modules::esp32::{length_of_files, FILES_AT};

/// Here the flash begins for the processor.
const FLASH: usize = 0x4200_0000;
/// The size of one block in the table.
const BLOCK: usize = 0x1_0000;

/// The part of the flash that belongs to the files.
#[derive(Clone, Copy)]
pub struct Area {
    length: usize,
}

impl Area {
    /// Fill in the table. This has to run once, at the start.
    pub fn new() -> Area {
        // The size of the flash stands in its very first block. Where the files begin, that one is to be seen for a moment.
        let first = FILES_AT / BLOCK;
        show(first, 0);
        forget(0, BLOCK);
        // SAFETY: this block is in the table now, and nobody writes to the flash.
        let length = length_of_files(unsafe { core::slice::from_raw_parts((FLASH + FILES_AT) as *const u8, 4) });
        for block in first..(FILES_AT + length) / BLOCK {
            show(block, block);
        }
        forget(0, BLOCK);
        Area { length }
    }

    pub fn bytes(self) -> &'static [u8] {
        // SAFETY: all of this is in the table. It only changes while the module `files` writes a page, and the files never
        // write where a program runs or where somebody still reads.
        unsafe { core::slice::from_raw_parts((FLASH + FILES_AT) as *const u8, self.length) }
    }
}

/// Let a block of the processor's addresses show this block of the flash.
fn show(place: usize, block: usize) {
    let spi0 = SPI0::regs();
    // SAFETY: any number is allowed here. The blocks of the firmware come before those of the files, so they stay.
    spi0.mmu_item_index().write(|w| unsafe { w.bits(place as u32) });
    spi0.mmu_item_content().write(|w| unsafe { w.paddr().bits(block as u16) }.valid().set_bit());
}

/// The flash has changed in this part of the files: the cache has to read it again.
pub fn forget(position: usize, length: usize) {
    // This function is in the chip from the factory. esp-hal tells the linker where.
    unsafe extern "C" {
        fn Cache_Invalidate_Addr(address: u32, length: u32);
    }
    // SAFETY: a part of the cache that is forgotten is read again, whatever it was.
    unsafe { Cache_Invalidate_Addr((FLASH + FILES_AT + position) as u32, length as u32) };
}
