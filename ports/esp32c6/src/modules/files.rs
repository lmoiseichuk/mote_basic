//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `files`: the flash behind the firmware holds boot, main and other files.
//!
//! What the files are and how they change stands in mote_modules. This is only how a page of the flash is written. Its
//! words are collected in the RAM first. Then the page is erased and written, which takes 20 to 30 milliseconds.

use crate::flash::{forget, Area};
use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use mote_modules::esp32::FILES_AT;
use mote_modules::files::Flash;

const PAGE_SIZE: usize = FlashStorage::ERASE_SIZE;

/// The page that is written now. The flash takes whole words of four bytes.
static mut PAGE: [u32; PAGE_SIZE / 4] = [0; PAGE_SIZE / 4];

pub struct OwnFlash {
    area: Area,
    storage: FlashStorage<'static>,
}

impl OwnFlash {
    pub fn new(area: Area) -> OwnFlash {
        // SAFETY: nobody else in this firmware writes to the flash.
        OwnFlash { area, storage: FlashStorage::new(unsafe { FLASH::steal() }) }
    }
}

impl Flash for OwnFlash {
    type Place = u64;

    fn page_size(&self) -> usize {
        PAGE_SIZE
    }

    fn bytes(&self) -> &[u8] {
        self.area.bytes()
    }

    fn write(&mut self, position: usize, word: u32) {
        // `&raw mut` gives only the address, and that is always allowed.
        let page = &raw mut PAGE;
        // SAFETY: only this function uses the page, and nothing calls it a second time before it is done.
        let page = unsafe { &mut *page };
        let place = position % PAGE_SIZE;
        page[place / 4] = word;
        if place != PAGE_SIZE - 4 {
            return;
        }
        let start = position - place;
        let in_flash = (FILES_AT + start) as u32;
        // SAFETY: these are the same bytes, and any bytes will do.
        let bytes = unsafe { core::slice::from_raw_parts(page.as_ptr().cast::<u8>(), PAGE_SIZE) };
        // If this fails, the files find a checksum that is wrong.
        let _ = self.storage.erase(in_flash, in_flash + PAGE_SIZE as u32);
        let _ = self.storage.write_nor(in_flash, bytes);
        forget(start, PAGE_SIZE);
    }
}
