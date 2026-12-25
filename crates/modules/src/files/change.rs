//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! A new program made of the old one and a **change**: only what is different goes over the radio.
//!
//! ```text
//! 0   1 byte   c1: the upper half says that this is a change, the lower half is the version of this format
//! 1   2        the length of the new program
//!              and then again and again, up to the end:
//!     number   pass over so many bytes of the old program
//!     number   copy so many of the next ones
//!     number   so many new bytes follow
//!              the new bytes
//! ```
//!
//! A number up to 127 takes one byte. A larger one takes two, the upper half first and with 128 added to it.
//!
//! The first three bytes of the new program are its own mark and that length. So they are not in the change, and
//! copying begins behind them. The program ends with its checksum: if the change does not fit the old program, or
//! was damaged on the way, the new program is not good and the old one stays.

use super::{Files, Flash, Place, NONE};
use crate::programs::Name;
use mote_machine::program::FIRST;

/// The first byte of every change.
pub const CHANGE: u8 = 0xc1;
/// What a change and a program begin with: the first byte, and two for the length of the program.
const HEAD: usize = 3;

impl<F: Flash> Files<F> {
    /// `file.update("main", "change")`: the second file is a whole program or a change, and the first one becomes the
    /// new program. Gives false if there is nothing, or nothing good. The second file is used up in both cases.
    pub fn update(&mut self, name: Name, change: Name) -> bool {
        let old = self.find(name);
        let change = self.find(change);
        // A program that runs has to end first. Then boot can do this, so the second file stays.
        if !change.exists() || self.is_running(old) {
            return false;
        }
        // A whole program is complete already, and only its name is wrong.
        let mut new = change.place;
        let start = change.first_page() * self.page_size();
        let beginning = self.word(start);
        if beginning as u8 == CHANGE {
            let length = usize::from((beginning >> 8) as u16);
            // The new program keeps the room of the old one, so that the next one finds the same room again.
            let pages = old.pages().max(length.div_ceil(self.page_size()));
            let first_page = self.room(pages);
            new = Place::new(first_page, pages, length);
            if first_page != 0 {
                self.apply(
                    old.first_page() * self.page_size(),
                    start,
                    change.length(),
                    first_page * self.page_size(),
                    length,
                );
            }
        }
        // If there was no room, the first page is 0, and no program begins there.
        let good = self.is_program(new.first_page()) && self.finish(name, new, change.entry);
        if !good {
            // Otherwise boot would try it again and again.
            self.change(change.entry, NONE, 0, Place::new(0, 0, 0));
        }
        good
    }

    /// Make the new program out of the old one and the change. `old`, `change` and `to` are the places where the three
    /// begin.
    fn apply(&mut self, mut old: usize, mut change: usize, change_length: usize, to: usize, length: usize) {
        let end_of_change = change + change_length;
        old += HEAD;
        change += 1;
        // The first byte is the same in every program. The other two of its head are the next ones in the change.
        let mut word = u32::from(FIRST) << 24;
        let (mut copied, mut new) = (0, HEAD - 1);
        let mut position = to + 1;
        // The flash takes only whole words, so there may be some bytes more than the program has.
        while position % 4 != 0 || position < to + length {
            while copied + new == 0 && change < end_of_change {
                old += self.count(&mut change);
                copied = self.count(&mut change);
                new = self.count(&mut change);
            }
            let from = if copied > 0 {
                copied -= 1;
                &mut old
            } else {
                new = new.saturating_sub(1);
                &mut change
            };
            word = word >> 8 | u32::from(self.byte(*from)) << 24;
            *from += 1;
            position += 1;
            if position % 4 == 0 {
                self.flash.write(position - 4, word);
            }
        }
        self.fill(position);
    }

    /// One byte. Behind the end of the flash there are only zeros.
    fn byte(&self, position: usize) -> u8 {
        self.flash.bytes().get(position).copied().unwrap_or(0)
    }

    /// How many bytes come next: one byte up to 127, or two.
    fn count(&self, position: &mut usize) -> usize {
        // Four bytes at once. A change always goes on behind a number, at least with the new checksum.
        let bytes = self.word(*position) as usize;
        if bytes & 128 != 0 {
            *position += 2;
            (bytes & 127) << 8 | bytes >> 8 & 0xff
        } else {
            *position += 1;
            bytes & 127
        }
    }
}
