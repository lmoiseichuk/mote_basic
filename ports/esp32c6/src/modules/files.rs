//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The module `files`: the partition `program` holds boot, main and other files.
//!
//! What the files are and how they change stands in mote_modules. This is only the flash. This chip has so much RAM that
//! the whole partition is copied there at the start. So everything is read from the RAM, also the programs that run, and
//! a page that changes is written into both.

use crate::program::{self, LENGTH, PLACE};
use esp_storage::FlashStorage;
use mote_modules::files::Flash;

pub struct Partition {
    pub flash: FlashStorage<'static>,
}

impl Flash for Partition {
    fn page_size(&self) -> usize {
        FlashStorage::ERASE_SIZE
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: only `write` changes the copy, and it cannot be called while somebody still has this slice.
        unsafe { core::slice::from_raw_parts(program::copy(), LENGTH) }
    }

    fn write(&mut self, position: usize, word: u32) {
        // SAFETY: the files know their pages, so this is inside of the copy. A program that runs is not there: the files
        // never write where one lies.
        unsafe { program::copy().add(position).cast::<u32>().write(word) };
        let page = position / self.page_size() * self.page_size();
        if position == page + self.page_size() - 4 {
            // SAFETY: as above.
            let bytes = unsafe { core::slice::from_raw_parts(program::copy().add(page), self.page_size()) };
            let place = PLACE + page as u32;
            // If this fails, the next start finds the old files, or a checksum that is wrong.
            let _ = self.flash.erase(place, place + self.page_size() as u32);
            let _ = self.flash.write_nor(place, bytes);
        }
    }
}
